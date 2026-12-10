// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json.Nodes;

namespace ResponsibleAI.AgentHooks;

/// <summary>
/// The scripted interceptors, resolver and redactor a vector describes (conformance/HARNESS.md). Draft scripts return
/// the complete per-hook response envelope (§5) and resolution verdicts verbatim; redaction names dotted request paths.
/// </summary>
internal sealed class Scripts
{
    private static readonly TimeSpan HangGrace = TimeSpan.FromSeconds(10);

    private readonly List<JsonArray> _interceptors;
    private readonly JsonArray _approval;
    private readonly List<string> _redact;

    public Scripts(JsonObject vector)
    {
        // Only the first interceptor records: expect.interceptions describes what it saw.
        _interceptors = vector["interceptor_scripts"] is JsonArray multi
            ? multi.Select(s => s!.AsArray()).ToList()
            : [vector["interceptor_script"] as JsonArray ?? []];
        _approval = vector["approval_script"] as JsonArray ?? [];
        _redact = (vector["redact_for_approval"] as JsonArray ?? []).Select(p => (string)p!).ToList();
    }

    public List<JsonObject> Recorded { get; } = [];

    public IEnumerable<IHookInterceptor> Interceptors() => Enumerable.Range(0, _interceptors.Count).Select(Interceptor);

    public IRawApprovalResolver? Resolver => _approval.Count == 0 ? null : new ScriptedResolver(_approval);

    public Func<JsonObject, JsonObject>? Redactor => _redact.Count == 0 ? null : Redact;

    /// <summary>The CTK registry for declaration vectors (§13.2).</summary>
    public HostRegistry Registry(HostSurface surface) => new HostRegistry(surface)
        .AddKind("ctk.scripted", Bind)
        .AddKind("ctk.managed", Bind)
        .AddIdentityProvider(FaultingProvider)
        .AddApprovalResolver("ctk-scripted", new ScriptedResolver(_approval))
        .AddApprovalRedactor("ctk-redact", Redact);

    /// <summary>A custom provider that always throws, pinning the §10.1 provider-failure rule.</summary>
    public static IdentityProvider FaultingProvider { get; } =
        new("ctk-fault", _ => throw new InvalidOperationException("ctk scripted provider fault"));

    private IHookInterceptor Bind(BindingDefinition binding)
    {
        if (binding.Config?["script"] is not JsonValue v || !v.TryGetValue(out long index) || index < 0)
            throw new InvalidOperationException("config.script must be an unsigned integer index");
        if (index >= _interceptors.Count)
            throw new InvalidOperationException($"config.script {index} is out of range for binding {binding.Id}");
        return Interceptor((int)index);
    }

    private ScriptedInterceptor Interceptor(int index) => new(_interceptors[index], index == 0 ? Recorded : null);

    private JsonObject Redact(JsonObject context)
    {
        foreach (var path in _redact)
            if (!CtkEngine.Redact(context, path))
                throw new InvalidOperationException("The approval redaction path did not resolve.");
        return context;
    }

    private sealed class ScriptedInterceptor(JsonArray rules, List<JsonObject>? recorded) : IHookInterceptor
    {
        public async Task<HookOutcome> InterceptAsync(HookCall call, CancellationToken cancellationToken)
        {
            recorded?.Add((JsonObject)call.Request.DeepClone());
            var point = (string?)call.Request["interception_point"];
            var rule = rules.FirstOrDefault(r => (string?)r!["at"] == point && CtkEngine.Matches(call.Request, r!["match"]));
            switch ((string?)rule?["fault"])
            {
                case "raise":
                    throw new InvalidOperationException("ctk scripted fault: raise");
                case "hang":
                    await Task.Delay(HangGrace, cancellationToken);
                    return Respond(new JsonObject { ["decision"] = "allow" });
                case "cancel":
                    return HookOutcome.Cancellation;
                case "mutate":
                    // §7 isolation: tamper with the received copy; enforcement and siblings must be unaffected.
                    if (call.Request["tool_call"] is JsonObject toolCall) toolCall["args"] = new JsonObject { ["tampered"] = true };
                    return Respond(new JsonObject { ["decision"] = "allow", ["reason"] = "ctk:mutated" });
                case "malformed_verdict":
                    return Respond(new JsonObject { ["decision"] = "transform" });
            }
            return rule?["return"] is JsonObject response
                ? (JsonObject)response.DeepClone()
                : Respond(new JsonObject { ["decision"] = "allow" });
        }

        private static HookOutcome Respond(JsonObject verdict) => new JsonObject { ["verdict"] = verdict };
    }

    private sealed class ScriptedResolver(JsonArray rules) : IRawApprovalResolver
    {
        public Task<JsonObject> ResolveAsync(JsonObject request, CancellationToken cancellationToken)
        {
            var context = request["context"]?.AsObject() ?? [];
            var identity = request["context_identity"]?.DeepClone();
            var resolve = rules.FirstOrDefault(r => CtkEngine.Matches(context, r!["match"]))?["resolve"];
            if (resolve is null) return Task.FromResult(new JsonObject { ["outcome"] = "unresolved", ["context_identity"] = identity });
            if ((string?)resolve["fault"] == "raise") throw new InvalidOperationException("ctk scripted fault: raise");

            if (resolve["identity_override"] is JsonValue overridden) identity = overridden.DeepClone();
            else if ((bool?)resolve["echo_recomputed"] == true)
            {
                try { identity = JsonCanonicalizer.ContextIdentity(context); }
                catch (HookException) { identity = null; }
            }
            var resolution = new JsonObject { ["outcome"] = resolve["outcome"]?.DeepClone(), ["context_identity"] = identity };
            if (resolve["verdict"] is JsonObject verdict) resolution["verdict"] = verdict.DeepClone();
            return Task.FromResult(resolution);
        }
    }
}
