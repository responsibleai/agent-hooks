// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json;
using System.Text.Json.Nodes;
using Draft = AgentHooks.Contracts.Draft;
using static AgentHooks.Contracts.Draft.CapabilityExtensions;
using static AgentHooks.Contracts.Draft.OnErrorExtensions;
using static AgentHooks.Contracts.Draft.ToolSeamHostErrorExtensions;

namespace AgentHooks.Conformance;

public sealed record VectorResult(string Id, string Title, string Part, string Status, string Detail, IReadOnlyList<string> Failures)
{
    public bool Passed => Status == "pass";

    public bool Skipped => Status == "skip";
}

/// <summary>The CTK runner (conformance/RUNNER.md): builds the emitter a vector describes, drives a harness, asserts.</summary>
public static class Runner
{
    public static IEnumerable<JsonObject> LoadVectors(string directory)
    {
        var files = Directory.EnumerateFiles(directory, "AH-CTK-*.json").Order(StringComparer.Ordinal).ToList();
        // Zero vectors would read as a 100% pass (§13.2).
        if (files.Count == 0) throw new FileNotFoundException($"no AH-CTK-*.json vectors found in {directory}");
        return files.Select(f => JsonNode.Parse(File.ReadAllText(f))!.AsObject());
    }

    public static async Task<VectorResult> RunVectorAsync(IHarness harness, JsonObject vector, CancellationToken cancellationToken = default)
    {
        VectorResult Result(string status, string detail, IReadOnlyList<string> failures) =>
            new((string)vector["id"]!, (string)vector["title"]!, (string?)vector["part"] ?? "", status, detail, failures);

        var surface = harness.Surface;
        if (CtkEngine.SkipReason(vector, surface.Capabilities.Select(c => c.ToWire())) is { } skip)
            return Result("skip", skip, []);

        var scripts = new Scripts(vector);
        var records = new List<Draft.InterceptionRecord>();
        var messages = new List<string>();
        void Notify(ControlFailureNotice notice)
        {
            lock (messages) messages.Add(notice.Message);
        }
        void Sink(Draft.InterceptionRecord record)
        {
            lock (records) records.Add(record);
        }

        HookEmitter? emitter = null;
        JsonObject? load = null;
        if (vector["host_declaration"] is JsonObject document)
        {
            // §7.7.9: a declaration vector builds through the loader; every construction path must agree.
            var registry = scripts.Registry(surface).OnControlFailure(Notify).WithRecordSink(Sink);
            var (equivalent, pathDetail) = ProvePaths(document, registry);
            load = new JsonObject { ["outcome"] = "accepted", ["paths_equivalent"] = equivalent };
            try
            {
                emitter = HookEmitter.FromDeclaration(document.ToJsonString(), registry);
            }
            catch (DeclarationException e)
            {
                load["outcome"] = "refused";
                load["class"] = e.Code;
                pathDetail = $"{e.Message} {pathDetail}";
            }
            if (pathDetail.Length != 0) load["detail"] = pathDetail.Trim();
        }
        else
        {
            emitter = FromFields(vector, scripts, surface).OnControlFailure(Notify).WithRecordSink(Sink).Build();
        }

        RunRecord run;
        if (emitter is null) run = new(RunOutcome.Error, null, []);
        else
        {
            try { run = await harness.RunAsync(Scenario.FromWire(vector["scenario"]!.AsObject()), emitter, cancellationToken); }
            catch (Exception e) when (e is not OperationCanceledException || !cancellationToken.IsCancellationRequested)
            {
                return Result("fail", "", [$"harness.RunAsync raised: {e}"]);
            }
        }

        var wire = new JsonObject
        {
            ["outcome"] = run.Outcome.ToString().ToLowerInvariant(),
            ["final_output"] = run.FinalOutput?.DeepClone(),
            ["tool_invocations"] = new JsonArray(run.ToolInvocations.Select(t => (JsonNode)t.DeepClone()).ToArray()),
            ["records"] = new JsonArray(records.Select(r => (JsonNode)HookSerializer.Serialize(r)).ToArray()),
            ["postures"] = new JsonObject
            {
                ["tool_seam_host_error"] = surface.ToolSeamPosture.ToWire(),
                ["on_error"] = Draft.OnError.Deny.ToWire(),
            },
            ["host_messages"] = new JsonArray(messages.Select(m => (JsonNode)m).ToArray()),
            ["load"] = load,
        };
        var failures = CtkEngine.Assert(vector, scripts.Recorded, wire);
        return Result(failures.Count == 0 ? "pass" : "fail", "", failures);
    }

    /// <summary>A field-based vector: mode, composition, provider and scripts configure a builder directly.</summary>
    private static HookEmitterBuilder FromFields(JsonObject vector, Scripts scripts, HostSurface surface)
    {
        var builder = HookEmitter.CreateBuilder()
            .WithMode(WireEnum.Parse<Draft.Mode>((string?)vector["mode"], Draft.ModeExtensions.TryParseWire) ?? Draft.Mode.Enforce)
            .WithToolSeamPosture(surface.ToolSeamPosture);
        if (vector["composition"] is JsonObject c)
        {
            builder.WithComposition(
                WireEnum.Parse<Draft.CompositionProfile>((string?)c["profile"], Draft.CompositionProfileExtensions.TryParseWire) ?? Draft.CompositionProfile.SequentialFirstDeny,
                WireEnum.Parse<Draft.OnApproval>((string?)c["on_approval"], Draft.OnApprovalExtensions.TryParseWire) ?? Draft.OnApproval.Stop,
                WireEnum.Parse<Draft.ConflictResolution>((string?)c["on_transform_conflict"], Draft.ConflictResolutionExtensions.TryParseWire) ?? Draft.ConflictResolution.Deny,
                WireEnum.Parse<Draft.ConflictResolution>((string?)c["on_disagreement"], Draft.ConflictResolutionExtensions.TryParseWire) ?? Draft.ConflictResolution.Deny);
        }
        // §10.1: absent selects the default provider; an explicit null leaves records unbound.
        if (vector.TryGetPropertyValue("identity_provider", out var provider))
            builder.WithIdentityProvider((string?)provider switch
            {
                null => null,
                "ctk-fault" => Scripts.FaultingProvider,
                _ => IdentityProvider.JcsSha256,
            });
        foreach (var interceptor in scripts.Interceptors()) builder.Use(interceptor);
        if (scripts.Resolver is { } resolver) builder.WithApprovalResolver(resolver);
        if (scripts.Redactor is { } redactor) builder.WithApprovalRedactor(redactor);
        return builder;
    }

    /// <summary>
    /// §7.7.9: the JSON text, file and typed <see cref="Draft.HostDeclaration"/> paths must resolve to the same
    /// declaration or refuse with the same class. Only a shape the typed model cannot express can be raw-only.
    /// </summary>
    public static (bool Equivalent, string Detail) ProvePaths(JsonObject document, HostRegistry registry)
    {
        var text = document.ToJsonString();
        var file = Path.Combine(Path.GetTempPath(), $"ctk-declaration-{Guid.NewGuid():N}.json");
        var json = Outcome(() => HookEmitter.FromDeclaration(text, registry));
        var fromFile = Outcome(() =>
        {
            try
            {
                File.WriteAllText(file, text);
                return HookEmitter.FromDeclarationFile(file, registry);
            }
            finally { File.Delete(file); }
        });
        var outcomes = new List<(string Path, string Key)> { ("json", json), ("file", fromFile) };
        Draft.HostDeclaration? typed = null;
        try { typed = HookSerializer.Deserialize<Draft.HostDeclaration>(document); }
        catch (Exception e) when (e is JsonException or InvalidOperationException or NotSupportedException)
        {
            if (json != fromFile || e is not JsonException mismatch || !IsShapeRefusal(json, mismatch))
                outcomes.Add(("typed", $"deserialization failed ({e.GetType().Name})"));
        }
        if (typed is not null) outcomes.Add(("typed", Outcome(() => HookEmitter.FromDeclaration(typed, registry))));

        if (outcomes.All(o => o.Key == json)) return (true, "");
        // Compare the actual canonical forms, but never print binding config in a diagnostic (§7.7.6).
        var forms = outcomes.Select(o => o.Key).Where(k => k.StartsWith("ok:", StringComparison.Ordinal)).Distinct().ToList();
        string Describe(string key)
        {
            var index = forms.IndexOf(key);
            return index < 0 ? key : $"accepted (form {index + 1})";
        }
        return (false, string.Join("; ", outcomes.Select(o => $"{o.Path}: {Describe(o.Key)}")));

        bool IsShapeRefusal(string raw, JsonException mismatch)
        {
            if (mismatch.Path is null) return false;
            if (raw == "err:declaration_error:invalid_field")
            {
                // A failed alternative can report "type" for a representable value (e.g. an out-of-range
                // long in integer|null). Do not grant the exception on ambiguous or value-only findings.
                var keywords = Schemas.DetailedErrors(JsonNode.Parse(text), nameof(Draft.HostDeclaration)).Select(f => f.Keyword);
                var leaves = keywords.Where(k => k is not ("properties" or "items" or "anyOf" or "allOf" or "oneOf" or "$ref")).ToList();
                if (leaves.Count == 0 || !leaves.All(k => k is "enum" or "const" or "type" or "required")) return false;
            }
            // §4.5: the typed contract keeps enums closed, so it cannot represent a value this
            // version does not define; the raw paths either take its fail-safe value or refuse it.
            else if (raw.StartsWith("ok:", StringComparison.Ordinal) || raw == "err:declaration_error:surface_unsupported")
            {
                if (!IsUndefinedString(document, mismatch.Path)) return false;
            }
            // Apart from those, only a missing/unsupported spec qualifies.
            else if (raw != "err:declaration_error:spec_unsupported") return false;
            if (raw == "err:declaration_error:spec_unsupported" && mismatch.Path != (document.ContainsKey("spec") ? "$.spec" : "$"))
                return false;

            // Confirm the generated model rejects the actual wire text for the same data error, not
            // just that the SDK's conversion of the in-memory node threw on an invalid document.
            try { JsonSerializer.Deserialize<Draft.HostDeclaration>(text, HookSerializer.Options); }
            catch (JsonException wire) { return wire.Path == mismatch.Path && wire.Message == mismatch.Message; }
            return false;
        }

        // A JSON string at a System.Text.Json path such as $.surface.capabilities[0] or
        // $.profiles['sequential/first_deny'].on_approval[1]. Surface is read by a nested converter, so its
        // errors are relative to the surface object rather than the document root.
        static bool IsUndefinedString(JsonObject root, string path) =>
            IsStringAt(root, path) || (root["surface"] is JsonObject surface && IsStringAt(surface, path));

        static bool IsStringAt(JsonNode root, string path)
        {
            JsonNode? node = root;
            foreach (System.Text.RegularExpressions.Match m in System.Text.RegularExpressions.Regex.Matches(path, @"\.([^.\[]+)|\['([^']*)'\]|\[(\d+)\]"))
                node = m.Groups[1].Success ? (node as JsonObject)?[m.Groups[1].Value]
                    : m.Groups[2].Success ? (node as JsonObject)?[m.Groups[2].Value]
                    : (node as JsonArray) is { } a && int.Parse(m.Groups[3].Value, System.Globalization.CultureInfo.InvariantCulture) is var i && i < a.Count ? a[i] : null;
            return node is JsonValue v && v.TryGetValue(out string? _);
        }

        static string Outcome(Func<HookEmitter> build)
        {
            try { return "ok:" + JsonCanonicalizer.Canonicalize(build().ResolvedDeclaration!); }
            catch (DeclarationException e) { return "err:" + e.Code; }
        }
    }
}
