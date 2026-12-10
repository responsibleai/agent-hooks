// Copyright (c) Microsoft. All rights reserved.

using System.Runtime.CompilerServices;
using System.Text.Json.Nodes;
using Xunit;

namespace ResponsibleAI.AgentHooks;

/// <summary>The draft CTK vectors against the in-tree reference harness.</summary>
[Trait("Category", "draft")]
public sealed class ConformanceTests
{
    private static string VectorsDirectory([CallerFilePath] string source = "") =>
        Path.GetFullPath(Path.Combine(Path.GetDirectoryName(source)!, "../../../../conformance/draft/vectors"));

    /// <summary>The reference harness buffers caller-bound output and does not declare incremental_output (§12.1).</summary>
    private static readonly HashSet<string> CapabilitySkips = ["AH-CTK-110", "AH-CTK-111", "AH-CTK-112", "AH-CTK-113"];

    /// <summary>Known failures, an entry that starts passing fails the test.</summary>
    private static readonly Dictionary<string, string> Stale = new()
    {
    };

    private static readonly Dictionary<string, JsonObject> All =
        Runner.LoadVectors(VectorsDirectory()).ToDictionary(v => (string)v["id"]!, StringComparer.Ordinal);

    public static TheoryData<string> Vectors() => new(All.Keys);

    [Fact]
    public async Task DeniedModelCallCannotBeDispatchedAndDiscarded()
    {
        var result = await Runner.RunVectorAsync(new DenyingHost(dispatchAnyway: true), All["AH-CTK-162"]);
        Assert.Equal("model_invocation_count == 1, want 0", Assert.Single(result.Failures));
    }

    [Fact]
    public async Task DeniedModelCallCanEndTheTurnOrLetItContinue()
    {
        foreach (var host in new IHarness[] { new ReferenceHarness(), new DenyingHost(dispatchAnyway: false) })
        {
            var result = await Runner.RunVectorAsync(host, All["AH-CTK-162"]);
            Assert.True(result.Passed, string.Join("\n", result.Failures));
        }
    }

    [Fact]
    public async Task AllowedModelCallConsumesOneResponse()
    {
        var vector = All["AH-CTK-162"].DeepClone().AsObject();
        vector["interceptor_script"] = new JsonArray();
        vector["expect"] = new JsonObject
        {
            ["interceptions"] = new JsonArray(new JsonObject { ["interception_point"] = "post_model_call" }),
            ["sequence_strict"] = false,
            ["model_invocation_count"] = 1,
            ["final_output"] = "hello",
            ["run_outcome"] = "completed",
        };
        var host = new ReferenceHarness();
        var result = await Runner.RunVectorAsync(host, vector);
        Assert.True(result.Passed, string.Join("\n", result.Failures));
        vector["expect"]!["model_invocation_count"] = 0;
        result = await Runner.RunVectorAsync(host, vector);
        Assert.Equal("model_invocation_count == 1, want 0", Assert.Single(result.Failures));
        vector["expect"]!["model_invocation_count"] = 1;
        vector["expect"]!["run_outcome"] = "blocked";
        result = await Runner.RunVectorAsync(host, vector);
        Assert.Equal("run_outcome == \"completed\", want \"blocked\"", Assert.Single(result.Failures));
    }

    private sealed class DenyingHost(bool dispatchAnyway) : IHarness
    {
        public string Name => "deny-test";
        public HostSurface Surface => new ReferenceHarness().Surface;
        public bool ReportsModelInvocationCount => true;

        public async Task<RunRecord> RunAsync(Scenario scenario, HookEmitter emitter, CancellationToken cancellationToken)
        {
            var model = new ScriptedModel(scenario.ModelScript);
            var pre = await Emit("pre_model_call", new()
            {
                ["model"] = new JsonObject { ["id"] = "mock" },
                ["messages"] = new JsonArray(scenario.Input.DeepClone()),
            });
            Assert.False(pre.Proceeds);
            JsonNode? final = null;
            if (dispatchAnyway)
            {
                _ = model.Invoke();
            }
            else
            {
                var output = await Emit("output", new()
                {
                    ["output"] = new JsonObject { ["content"] = "Model call denied." },
                });
                Assert.True(output.Proceeds);
                final = output.Request["output"]!["content"];
            }
            await Emit("agent_shutdown", new()
            {
                ["summary"] = new JsonObject { ["reason"] = dispatchAnyway ? "error" : "completed" },
            });
            return new(dispatchAnyway ? RunOutcome.Blocked : RunOutcome.Completed, final, [])
            { ModelInvocationCount = model.InvocationCount };

            Task<EmitResult> Emit(string point, JsonObject request)
            {
                request["spec"] = HookEmitter.SpecVersion;
                request["timestamp"] = "2026-01-01T00:00:00Z";
                request["interception_point"] = point;
                return emitter.EmitAsync(request, cancellationToken);
            }
        }
    }

    [Theory]
    [MemberData(nameof(Vectors))]
    public async Task ReferenceHarnessPassesVector(string id)
    {
        var vector = All[id];
        var result = await Runner.RunVectorAsync(new ReferenceHarness(), vector);

        Assert.Equal(CapabilitySkips.Contains(id), result.Skipped);
        if (result.Skipped) return;
        if (Stale.TryGetValue(id, out var reason))
        {
            Assert.False(result.Passed, $"{id} now passes; remove it from the stale list ({reason})");
            return;
        }
        Assert.True(result.Passed, $"[{id}] {result.Title}\n{string.Join("\n", result.Failures.Select(f => $"  - {f}"))}");
    }

    [Theory]
    [InlineData("""{"spec":"{SPEC}","bindings":[]}""", "accepted")]
    [InlineData("""{"spec":"{SPEC}","bindings":[{"id":"a","kind":"example.missing"}]}""", "err:declaration_error:kind_unknown")]
    [InlineData("""{"spec":"{SPEC}","bindings":[],"id":"INVALID"}""", "err:declaration_error:invalid_field")]
    public void RepresentableWireDeclarationsRequireTheTypedPath(string text, string raw)
    {
        var document = ParseDeclaration(text);
        // Writing the editor hint replaces the lone surrogate with U+FFFD; typed deserialization rejects it.
        document["$schema"] = "\uD800";

        var (equivalent, detail) = Runner.ProvePaths(document, new HostRegistry());

        Assert.False(equivalent);
        Assert.Contains($"json: {raw}", detail);
        Assert.Contains($"file: {raw}", detail);
        Assert.Contains("typed: deserialization failed (JsonException)", detail);
    }

    [Theory]
    [InlineData("""{"bindings":[]}""")]
    [InlineData("""{"spec":null,"bindings":[]}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":[],"extra":null}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":[],"configuration":{"mode":"invalid"}}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":{}}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":[{"id":"a","kind":"x.k","at":["future_point"]}]}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":[],"configuration":{"timeouts":{"interceptor_ms":"invalid"}}}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":[],"surface":{"interception_points":["agent_startup","input","output","agent_shutdown"],"capabilities":["future_capability"],"profiles":{"sequential/first_deny":{}},"buffered_output":true}}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":[],"surface":{"interception_points":["agent_startup","input","output","agent_shutdown"],"capabilities":[],"profiles":{"sequential/first_deny":{"on_approval":["stop","future_value"]}},"buffered_output":true}}""")]
    [InlineData("""{"spec":"{SPEC}","bindings":[],"surface":{"interception_points":["agent_startup","input","output","agent_shutdown"],"capabilities":[],"profiles":{"future/profile":{}},"buffered_output":true}}""")]
    public void MatchingRawRefusalsCanProveUnrepresentableShapes(string text)
    {
        var document = ParseDeclaration(text);
        var (equivalent, detail) = Runner.ProvePaths(document, new HostRegistry());
        Assert.True(equivalent, $"{text}: {detail}");
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void ReportsBothRawPathsWhenTypedDeserializationFails(bool refuseJson)
    {
        var document = ParseDeclaration("""{"spec":"{SPEC}","bindings":[{"id":"a","kind":"example.probe","config":{"secret":"must-not-appear"}}]}""");
        document["$schema"] = "\uD800";
        int loads = 0;
        var registry = new HostRegistry().AddKind("example.probe", _ =>
            ++loads == (refuseJson ? 1 : 2) ? throw new InvalidOperationException() : new UnusedInterceptor());

        var (equivalent, detail) = Runner.ProvePaths(document, registry);

        Assert.False(equivalent);
        Assert.Contains(refuseJson ? "json: err:declaration_error:binding_rejected" : "json: accepted", detail);
        Assert.Contains(refuseJson ? "file: accepted" : "file: err:declaration_error:binding_rejected", detail);
        Assert.Contains("typed: deserialization failed (JsonException)", detail);
        Assert.DoesNotContain("must-not-appear", detail);
    }

    private sealed class UnusedInterceptor : IHookInterceptor
    {
        public Task<HookOutcome> InterceptAsync(HookCall call, CancellationToken cancellationToken) =>
            throw new InvalidOperationException("Proving construction paths must not run the interceptor.");
    }

    private static JsonObject ParseDeclaration(string template) =>
        JsonNode.Parse(template.Replace("{SPEC}", HookEmitter.SpecVersion, StringComparison.Ordinal))!.AsObject();

    [Fact]
    public void SerializerFaultIsNotAStructuralRefusal()
    {
        var document = ParseDeclaration("""{"bindings":[]}""");
        var reads = 0;
        IEnumerable<int> Values()
        {
            // Writing the raw JSON succeeds; walking the original object for typed conversion faults.
            if (++reads > 1) throw new NotSupportedException();
            yield return 1;
        }
        document["extensions"] = new JsonObject { ["example.values"] = JsonValue.Create(Values()) };

        var (equivalent, detail) = Runner.ProvePaths(document, new HostRegistry());

        Assert.False(equivalent);
        Assert.Contains("json: err:declaration_error:spec_unsupported", detail);
        Assert.Contains("file: err:declaration_error:spec_unsupported", detail);
        Assert.Contains("typed: deserialization failed (NotSupportedException)", detail);
    }

    [Theory]
    [InlineData("tool_call.args.amount")]
    [InlineData("tool_call.args.parts[1]")]
    public async Task ApprovalMasksOnlyTheSelectedValue(string path)
    {
        var vector = All["AH-CTK-099"].DeepClone().AsObject();
        var args = vector["scenario"]!["model_script"]![0]!["respond"]!["tool_calls"]![0]!["args"]!;
        args["parts"] = new JsonArray(4, 6);
        vector["expect"]!["tool_invocations"]![0]!["args"] = args.DeepClone();
        vector["expect"]!["identities_equal"] = true;
        vector["redact_for_approval"] = new JsonArray(path);
        var presented = args.DeepClone();
        if (path.EndsWith("amount", StringComparison.Ordinal)) presented["amount"] = "[redacted]";
        else presented["parts"]![1] = "[redacted]";
        vector["approval_script"]![0]!["match"] = new JsonObject { ["tool_call.args"] = presented };

        var result = await Runner.RunVectorAsync(new ReferenceHarness(), vector);
        Assert.True(result.Passed, string.Join("\n", result.Failures));
    }

    [Theory]
    [InlineData("target.amount")]
    [InlineData("tool_call.args..amount")]
    [InlineData("tool_call.args.missing")]
    public async Task UnresolvedRedactionRejectsBeforeApproval(string path)
    {
        var vector = All["AH-CTK-099"].DeepClone().AsObject();
        vector["redact_for_approval"] = new JsonArray(path);
        vector["approval_script"]![0]!.AsObject().Remove("match");
        vector["expect"] = All["AH-CTK-073"]["expect"]!.DeepClone();
        vector["expect"]!["records"]![0]!["assert"]!["verdict.reason"] = "host_error:approval_resolver_failed";

        var result = await Runner.RunVectorAsync(new ReferenceHarness(), vector);
        Assert.True(result.Passed, string.Join("\n", result.Failures));
    }
}
