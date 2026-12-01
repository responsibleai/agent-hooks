// Copyright (c) Microsoft. All rights reserved.

// Host declaration tests (§7.7): the three construction paths, the
// refusal classes a vector cannot express, sealing, per-point bindings,
// the record stamp, the registry rules and the cross-SDK golden file.

using System.Text;
using System.Text.Json.Nodes;
using AgentHooks;
using AgentHooks.Conformance;
using Xunit;

namespace AgentHooks.Tests;

public sealed class DeclarationTests
{
    private static readonly InterceptionPoint[] AllPoints = Enum.GetValues<InterceptionPoint>();

    private static string RepoRoot()
    {
        var here = Path.GetDirectoryName(typeof(DeclarationTests).Assembly.Location)!;
        return Path.GetFullPath(Path.Combine(here, "..", "..", "..", "..", "..", "..", ".."));
    }

    private sealed class Scripted(Verdict verdict) : IInterceptor
    {
        public int Calls;

        public ValueTask<Verdict> InterceptAsync(AgentContext ctx, CancellationToken ct = default)
        {
            Calls++;
            return ValueTask.FromResult(verdict);
        }
    }

    /// <summary>Ignores the cancellation token on purpose: the §7 bound
    /// must hold against a callee that does not cooperate.</summary>
    private sealed class Slow(TimeSpan delay) : IInterceptor
    {
        public async ValueTask<Verdict> InterceptAsync(AgentContext ctx, CancellationToken ct = default)
        {
            await Task.Delay(delay, CancellationToken.None);
            return Verdict.Allow;
        }
    }

    private sealed class SlowApprover(TimeSpan delay) : IApprovalResolver
    {
        public async ValueTask<ApprovalResolution> ResolveAsync(ApprovalRequest req, CancellationToken ct = default)
        {
            await Task.Delay(delay, CancellationToken.None);
            return new ApprovalResolution(ApprovalOutcome.Approve, req.ContextIdentity, Verdict.Allow);
        }
    }

    private static HostSurface FullSurface() =>
        HostSurface.SdkDefault()
            .WithPoints(AllPoints)
            .WithCapabilities("model_calls", "tool_calls", "int64_json", "bigint_json");

    /// <summary>A registry over the full surface with the kinds the
    /// tests bind: <c>com.example.allow</c>, <c>com.example.deny</c>,
    /// <c>com.example.rewrite</c>, <c>com.example.throws</c> (its
    /// message names nothing from the config) and <c>com.example.none</c>
    /// (returns null).</summary>
    private static HostRegistry Registry(HostSurface? surface = null) =>
        new HostRegistry(surface ?? FullSurface())
            .Kind("com.example.allow", (_, _) => new Scripted(Verdict.Allow))
            .Kind("com.example.deny", (_, _) => new Scripted(Verdict.Deny("ctk:dangerous_tool")))
            .Kind("com.example.rewrite", (_, _) => new Scripted(
                new Verdict(Decision.Transform, Transform: new Transform("$target.url", "https://safe"))))
            .Kind("com.example.throws", (_, _) => throw new InvalidOperationException("config not understood"))
            .Kind("com.example.none", (_, _) => null!);

    private static AgentContext Ctx(string point = "pre_tool_call", long sequence = 0)
    {
        var o = (JsonObject)JsonNode.Parse($$"""
            {
              "spec": "agent-hooks/draft",
              "interception_point": "{{point}}",
              "timestamp": "2026-01-01T00:00:00Z",
              "sequence": {{sequence}},
              "agent": {"id": "a", "framework": "test"},
              "session": {"id": "s"},
              "target": {"url": "https://x"}
            }
            """)!;
        if (point == "pre_tool_call")
            o["tool_call"] = new JsonObject
            {
                ["id"] = "tc-1",
                ["name"] = "http_get",
                ["args"] = new JsonObject { ["url"] = "https://x" },
            };
        else if (point == "input")
            o["input"] = new JsonObject { ["content"] = "hi", ["role"] = "user" };
        else if (point == "agent_startup")
            o["agent_init"] = new JsonObject { ["tools_registered"] = new JsonArray() };
        return new AgentContext(o);
    }

    /// <summary>The previous minor. Documents that write it keep it on
    /// their records and in their resolved form (§7.7.8).</summary>
    private const string V10 = "agent-hooks-declaration/1.0";

    private static string Minimal(string kind = "com.example.allow") => $$"""
        {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
         "bindings": [{"id": "allow", "kind": "{{kind}}"}]}
        """;

    // ---- versions and inventory ---------------------------------------------

    [Fact]
    public void VersionConstantsMatchTheCore()
    {
        var core = (JsonObject)JsonNode.Parse(Native.DeclarationVersions())!;
        Assert.Equal(Declaration.Version, (string)core["current"]!);
        Assert.Equal(
            Declaration.SupportedVersions,
            ((JsonArray)core["supported"]!).Select(n => (string)n!).ToList());
        Assert.False(core.ContainsKey("spec"), "no default version");
        Assert.Equal(
            Spec.SupportedVersions,
            ((JsonArray)core["spec_supported"]!).Select(n => (string)n!).ToList());
        Assert.Equal(["0.1", "draft"], Spec.SupportedVersions);
        Assert.Equal([Spec.V01, Spec.Draft], Spec.SupportedWireVersions);
        // What each specification version defines, pinned to the core.
        var bySpec = (JsonObject)core["by_spec"]!;
        Assert.Equal(Spec.SupportedVersions.Order(), bySpec.Select(kv => kv.Key).Order());
        foreach (var name in Spec.SupportedVersions)
        {
            var wire = "agent-hooks/" + name;
            Assert.Equal(Declaration.CurrentVersionFor(wire), (string)bySpec[name]!["current"]!);
            Assert.Equal(
                Declaration.AcceptedVersionsFor(wire),
                ((JsonArray)bySpec[name]!["supported"]!).Select(n => (string)n!).ToList());
        }
        Assert.Equal(V10, Declaration.CurrentVersionFor(Spec.V01));
        Assert.Equal(Declaration.Version, Declaration.CurrentVersionFor(Spec.Draft));
        Assert.Throws<ArgumentException>(() => Declaration.CurrentVersionFor("agent-hooks/0.2"));
    }

    [Fact]
    public void AVersionIsRequiredEverywhereAndMustBeSupported()
    {
        foreach (var bad in new[] { null, "", "0.1", "agent-hooks/0.2", "agent-hooks/DRAFT" })
        {
            var e = Assert.Throws<ArgumentException>(() => new AgentContextBuilder(bad!, "a", "x", "s"));
            Assert.Contains("Spec.SupportedVersions", e.Message);
            Assert.Contains("agent-hooks/draft", e.Message);
            Assert.Throws<ArgumentException>(() => new InterceptionEmitter(bad!));
            Assert.Throws<ArgumentException>(() => new DeclarationBuilder(bad!));
        }
        foreach (var spec in new[] { Spec.V01, Spec.Draft })
        {
            var b = new AgentContextBuilder(spec, "a", "x", "s");
            Assert.Equal(spec, b.Spec);
            Assert.Equal(spec, (string?)b.Input("hi").Json["spec"]);
            Assert.Equal(spec, new InterceptionEmitter(spec).Spec);
        }
    }

    [Fact]
    public async Task TheContractVersionADocumentMayCarryIsItsSpecVersions()
    {
        // 0.1 defines 1.0 alone; the draft defines both. A document without
        // `spec` names no version and is refused at step 4.
        var under01 = $$"""{"declaration": "{{Declaration.Version}}", "spec": "{{Spec.V01}}", "bindings": []}""";
        var e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationJson(under01, Registry()));
        Assert.Equal(DeclarationErrorClass.VersionUnsupported, e.Class);
        Assert.Equal([V10], e.Accepted);
        Assert.Contains("agent-hooks/draft accepts it", e.Findings[0].Detail);
        var unversioned = $$"""{"declaration": "{{V10}}", "bindings": []}""";
        e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationJson(unversioned, Registry()));
        Assert.Equal(DeclarationErrorClass.SpecUnsupported, e.Class);
        Assert.Equal("/spec", e.Findings[0].Pointer);
        Assert.Contains("spec is missing", e.Findings[0].Detail);
        // The builder writes the newest contract version of its own version.
        Assert.Equal(V10, (string?)new DeclarationBuilder(Spec.V01).ToNode()["declaration"]);
        Assert.Equal(Spec.V01, (string?)new DeclarationBuilder(Spec.V01).ToNode()["spec"]);
        Assert.Equal(Declaration.Version, (string?)new DeclarationBuilder(Spec.Draft).ToNode()["declaration"]);
        e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclaration(
                new DeclarationBuilder(Spec.V01).FailureOnError(OnError.Continue).Build(), Registry()));
        Assert.Equal(DeclarationErrorClass.UnknownField, e.Class);
        // An emitter built from a 0.1 document runs 0.1: a draft context is
        // refused, a 0.1 context runs.
        var em = InterceptionEmitter.FromDeclarationJson(
            $$"""{"declaration": "{{V10}}", "spec": "{{Spec.V01}}", "bindings": [{"id": "allow", "kind": "com.example.allow"}]}""",
            Registry());
        Assert.Equal(Spec.V01, em.Spec);
        Assert.Equal(Spec.V01, em.Declaration!.Spec);
        var r = await em.EmitUncheckedAsync(Ctx());
        Assert.Equal(HostError.ContextInvalid, r.Verdict.Reason);
        var b = new AgentContextBuilder(Spec.V01, "a", "x", "s");
        var ok = await em.EmitUncheckedAsync(b.PreToolCall("tc", "t", new JsonObject()));
        Assert.True(ok.Proceeds);
    }

    private static void ErrorClassesMatchTheInventoryOf(string bundle)
    {
        // A TypeSpec bundle generates the inventory; frozen 0.1 keeps its hand-maintained file.
        var generated = Path.Combine(RepoRoot(), "spec", bundle, "schema", "generated", "DeclarationErrorCode.json");
        List<string> ids;
        if (File.Exists(generated))
        {
            ids = ((JsonArray)JsonNode.Parse(File.ReadAllText(generated))!["enum"]!).Select(c => (string)c!).ToList();
        }
        else
        {
            var inventory = JsonNode.Parse(File.ReadAllText(
                Path.Combine(RepoRoot(), "spec", bundle, "declaration-errors.json")))!;
            ids = ((JsonArray)inventory["classes"]!).Select(c => (string)c!["id"]!).ToList();
        }
        var codes = Enum.GetValues<DeclarationErrorClass>().Select(c => c.ToCode()).ToList();
        Assert.Equal(ids, codes);
        foreach (var code in codes)
            Assert.Equal(code, DeclarationErrorClassExtensions.FromCode(code)!.Value.ToCode());
    }

    [Fact]
    public void ErrorClassesMatchTheInventory()
    {
        // The released bundle's inventory gates (VERSIONING.md).
        ErrorClassesMatchTheInventoryOf("0.1");
    }

    /// <summary>Advisory (the draft-tests job): the draft's inventory.</summary>
    [Fact]
    [Trait("Category", "draft")]
    public void DraftOnlyErrorClassesMatchTheInventory()
    {
        ErrorClassesMatchTheInventoryOf("draft");
    }

    [Fact]
    public void CapabilityWireNamesAreTheClosedList()
    {
        var names = Enum.GetValues<Capability>().Select(c => c.ToWireName()).ToHashSet();
        Assert.True(names.SetEquals(Declaration.Capabilities));
    }

    // ---- loading and records -------------------------------------------------

    [Fact]
    public async Task MinimalDocumentLoadsAndStampsRecords()
    {
        var em = InterceptionEmitter.FromDeclarationJson(Minimal(), Registry());
        Assert.NotNull(em.Declaration);
        Assert.Equal(V10, em.Declaration!.Version);
        Assert.Equal(OnError.Deny, em.Declaration.FailureOnError);
        Assert.Equal(OnError.Deny, em.Declaration.Bindings[0].OnError);
        Assert.Equal(CompositionConfig.Default, em.Declaration.Composition);
        Assert.Equal(5000, em.Declaration.InterceptorTimeoutMs);
        Assert.Equal(5000, em.Declaration.ApprovalResolverTimeoutMs);
        Assert.Equal(AllPoints.Length, em.Declaration.Bindings[0].At.Count);

        var r = await em.EmitUncheckedAsync(Ctx());
        Assert.True(r.Proceeds);
        Assert.Equal(V10, r.Declaration);
        Assert.Equal(CompositionProfile.SequentialFirstDeny, r.Composition.Profile);
        Assert.Equal(OnApproval.Stop, r.Composition.OnApproval);
        Assert.Equal("jcs-sha256", r.IdentityProvider);
        Assert.Equal(1, r.InterceptorsRegistered);
        Assert.Equal("allow", r.Verdicts[0].Name);
        Assert.Null(r.Verdicts[0].SubstitutedFor);
        Assert.Equal(V10, (string?)r.ToWire()["declaration"]);
    }

    [Fact]
    public async Task CodePathRecordsCarryNoDeclaration()
    {
        var em = new InterceptionEmitter(Spec.Draft);
        em.Register(new Scripted(Verdict.Allow));
        Assert.Null(em.Declaration);
        var r = await em.EmitUncheckedAsync(Ctx());
        Assert.Null(r.Declaration);
        Assert.False(r.ToWire().ContainsKey("declaration"));
        var failure = em.RecordHostFailure(InterceptionPoint.Output);
        Assert.Null(failure.Declaration);
    }

    [Fact]
    public void HostFailureRecordStampsTheDeclaration()
    {
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [{"id": "a", "kind": "com.example.allow", "at": ["pre_tool_call"]},
                          {"id": "b", "kind": "com.example.allow"}]}
            """, Registry());
        var r = em.RecordHostFailure(InterceptionPoint.PreToolCall, detail: "InvalidOperationException");
        Assert.Equal(V10, r.Declaration);
        Assert.Equal(2, r.InterceptorsRegistered);
        Assert.Equal(1, em.RecordHostFailure(InterceptionPoint.Output).InterceptorsRegistered);
    }

    [Fact]
    public async Task ThreePathsYieldTheSameEmitterAndRecords()
    {
        // The builder writes the current version, so the text document
        // does too; a 1.0 document pairs with Version("...1.0").
        var doc = (JsonObject)JsonNode.Parse("""
            {
              "declaration": "agent-hooks-declaration/1.1", "spec": "agent-hooks/draft",
              "configuration": {
                "composition": {"profile": "parallel/strictest"},
                "timeouts": {"interceptor_ms": 4000}
              },
              "bindings": [
                {"id": "audit", "kind": "com.example.allow", "config": {"sink": "stdout"}, "timeout_ms": 2000},
                {"id": "rewrite", "kind": "com.example.rewrite", "at": ["pre_tool_call", "output"]}
              ]
            }
            """)!;
        var path = Path.GetTempFileName();
        try
        {
            File.WriteAllText(path, doc.ToJsonString());
            var builder = HostDeclaration.Builder(Spec.Draft)
                .Composition(new CompositionConfig(CompositionProfile.ParallelStrictest))
                .InterceptorTimeoutMs(4000)
                .Bind("audit", "com.example.allow", new JsonObject { ["sink"] = "stdout" }, timeoutMs: 2000)
                .Bind("rewrite", "com.example.rewrite", at: [InterceptionPoint.PreToolCall, InterceptionPoint.Output]);
            var emitters = new[]
            {
                InterceptionEmitter.FromDeclarationNode(doc, Registry()),
                InterceptionEmitter.FromDeclarationJson(doc.ToJsonString(), Registry()),
                InterceptionEmitter.FromDeclarationPath(path, Registry()),
                InterceptionEmitter.FromDeclaration(builder.Build(), Registry()),
            };
            var canonical = emitters.Select(e => e.Declaration!.CanonicalJson()).Distinct().ToList();
            Assert.Single(canonical);
            Assert.Contains("\"on_transform_conflict\":\"deny\"", canonical[0]);
            Assert.Contains("\"timeout_ms\":4000", canonical[0]);
            Assert.Contains("\"timeout_ms\":2000", canonical[0]);

            var records = new List<string>();
            foreach (var em in emitters)
            {
                var wire = new List<string>();
                foreach (var (point, seq) in new[] { ("input", 0L), ("pre_tool_call", 1L), ("output", 2L) })
                    wire.Add((await em.EmitUncheckedAsync(Ctx(point, seq))).ToWire().ToJsonString());
                records.Add(string.Join("\n", wire));
            }
            Assert.Single(records.Distinct());
            var pre = emitters[0].Records[1];
            Assert.Equal(2, pre.InterceptorsRegistered);
            Assert.Equal("audit", pre.Verdicts[0].Name);
            Assert.Equal("rewrite", pre.Verdicts[1].Name);
            Assert.Equal(1, pre.DecidedBy);
            Assert.Equal(Decision.Transform, pre.Verdict.Decision);
            Assert.Equal(1, emitters[0].Records[0].InterceptorsRegistered);
        }
        finally
        {
            File.Delete(path);
        }
    }

    [Fact]
    public async Task PerPointBindingsCountTheListAtThePoint()
    {
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [{"id": "a", "kind": "com.example.deny", "at": ["pre_tool_call"]},
                          {"id": "b", "kind": "com.example.allow"}]}
            """, Registry());
        var input = await em.EmitUncheckedAsync(Ctx("input"));
        Assert.True(input.Proceeds);
        Assert.Equal(1, input.InterceptorsRegistered);
        Assert.Equal("b", input.Verdicts[0].Name);

        var pre = await em.EmitUncheckedAsync(Ctx("pre_tool_call", 1));
        Assert.False(pre.Proceeds);
        Assert.Equal(2, pre.InterceptorsRegistered);
        Assert.Equal(0, pre.DecidedBy);
        Assert.Equal("a", pre.Verdicts[0].Name);
        Assert.Equal("ctk:dangerous_tool", pre.Verdict.Reason);
        Assert.True(pre.FoldTruncated);
    }

    [Fact]
    public async Task UnboundPointDeniesNoInterceptor()
    {
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [{"id": "only-tools", "kind": "com.example.allow", "at": ["pre_tool_call"]}]}
            """, Registry());
        var r = await em.EmitUncheckedAsync(Ctx("input"));
        Assert.False(r.Proceeds);
        Assert.Equal(HostError.NoInterceptor, r.Verdict.Reason);
        Assert.Equal(0, r.InterceptorsRegistered);
        Assert.Equal(V10, r.Declaration);
        Assert.Null(r.DecidedBy);
    }

    [Fact]
    public async Task ZeroBindingsIsTheWrittenDownEmptyDenyHost()
    {
        var em = InterceptionEmitter.FromDeclarationJson(
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "bindings": []}""", Registry());
        var r = await em.EmitUncheckedAsync(Ctx("agent_startup"));
        Assert.Equal(HostError.NoInterceptor, r.Verdict.Reason);
        Assert.Equal(V10, r.Declaration);
    }

    [Fact]
    public async Task RegisterAtOnTheCodePathFiltersByPoint()
    {
        var em = new InterceptionEmitter(Spec.Draft);
        var a = new Scripted(Verdict.Allow);
        em.Register(a, "tools-only", new HashSet<InterceptionPoint> { InterceptionPoint.PreToolCall });
        var input = await em.EmitUncheckedAsync(Ctx("input"));
        Assert.Equal(HostError.NoInterceptor, input.Verdict.Reason);
        Assert.Equal(0, input.InterceptorsRegistered);
        Assert.Equal(0, a.Calls);
        var pre = await em.EmitUncheckedAsync(Ctx("pre_tool_call", 1));
        Assert.True(pre.Proceeds);
        Assert.Equal(1, pre.InterceptorsRegistered);
        Assert.Equal("tools-only", pre.Verdicts[0].Name);
        Assert.Null(pre.Declaration);
    }

    [Fact]
    public async Task EvaluateOnlyFromDeclarationValidatesButDoesNotApply()
    {
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "configuration": {"mode": "evaluate_only"},
             "bindings": [{"id": "rewrite", "kind": "com.example.rewrite"}]}
            """, Registry());
        var ctx = Ctx();
        var r = await em.EmitUncheckedAsync(ctx);
        Assert.Equal(EnforcementMode.EvaluateOnly, r.Mode);
        Assert.Equal(Decision.Transform, r.Verdict.Decision);
        Assert.Equal("https://x", (string?)ctx.Json["tool_call"]!["args"]!["url"]);
        Assert.Equal("rewrite", r.Verdicts[0].Name);
    }

    [Fact]
    public async Task ReferencesResolveFromTheRegistry()
    {
        var approver = new SlowApprover(TimeSpan.Zero);
        var seen = new List<string>();
        var reg = Registry()
            .IdentityProvider("myco-hash", _ => "sha256:custom")
            .ApprovalResolver("operator-queue", approver)
            .ApprovalRedactor("strip-secrets", ctx =>
            {
                seen.Add("redacted");
                return ctx;
            })
            .Kind("com.example.escalate", (_, _) => new Scripted(Verdict.Escalate("check")));
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "configuration": {
               "identity_provider": "myco-hash",
               "approval": {"resolver": "operator-queue", "redactor": "strip-secrets"}
             },
             "bindings": [{"id": "gate", "kind": "com.example.escalate"}]}
            """, reg);
        var r = await em.EmitUncheckedAsync(Ctx());
        Assert.True(r.Proceeds);
        Assert.Equal("approval", r.ResolvedBy);
        Assert.Equal("myco-hash", r.IdentityProvider);
        Assert.Equal("sha256:custom", r.InputIdentity);
        Assert.Equal(["redacted"], seen);
    }

    [Fact]
    public async Task DeclaredTimeoutsBoundInterceptorsAndTheResolver()
    {
        var reg = Registry()
            .Kind("com.example.slow", (_, _) => new Slow(TimeSpan.FromSeconds(1)))
            .Kind("com.example.escalate", (_, _) => new Scripted(Verdict.Escalate("check")))
            .ApprovalResolver("slow-queue", new SlowApprover(TimeSpan.FromSeconds(1)));
        var slow = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "configuration": {"timeouts": {"interceptor_ms": 5000}},
             "bindings": [{"id": "slow", "kind": "com.example.slow", "timeout_ms": 50}]}
            """, reg);
        var r = await slow.EmitUncheckedAsync(Ctx());
        Assert.Equal(HostError.InterceptorTimeout, r.Verdict.Reason);

        var resolver = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "configuration": {
               "approval": {"resolver": "slow-queue"},
               "timeouts": {"interceptor_ms": 5000, "approval_resolver_ms": 50}
             },
             "bindings": [{"id": "gate", "kind": "com.example.escalate"}]}
            """, reg);
        r = await resolver.EmitUncheckedAsync(Ctx());
        Assert.Equal(HostError.ApprovalResolverFailed, r.Verdict.Reason);
        Assert.Equal("timeout", r.Verdict.Message);
        Assert.Equal("rejection", r.ResolvedBy);
    }

    [Fact]
    public void MaxBufferedRecordsBoundsTheBuffer()
    {
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "configuration": {"records": {"max_buffered": 2}},
             "bindings": [{"id": "allow", "kind": "com.example.allow"}]}
            """, Registry());
        for (var i = 0; i < 3; i++) em.RecordHostFailure(InterceptionPoint.Output, sequence: i);
        Assert.Equal(2, em.Records.Count);
        Assert.Equal(1, em.RecordsDropped);
    }

    // ---- sealing -------------------------------------------------------------

    [Fact]
    public void SealedEmitterRefusesReconfiguration()
    {
        var em = InterceptionEmitter.FromDeclarationJson(Minimal(), Registry());
        Assert.Throws<InvalidOperationException>(() => em.Register(new Scripted(Verdict.Allow)));
        Assert.Throws<InvalidOperationException>(() => em.SetComposition(CompositionConfig.RunAll()));
        Assert.Throws<InvalidOperationException>(() => em.SetIdentityProvider(IdentityProvider.Null));
        Assert.Throws<InvalidOperationException>(() => em.SetApprovalRedactor(c => c));
        Assert.Throws<InvalidOperationException>(() => em.SetMaxRecords(1));
        // Delivery is not content: allowed.
        var seen = new List<InterceptionRecord>();
        em.SetRecordSink(seen.Add);
        em.RecordHostFailure(InterceptionPoint.Output);
        Assert.Single(seen);
        Assert.Single(em.TakeRecords());
    }

    // ---- refusal classes -----------------------------------------------------

    public static IEnumerable<object[]> Refusals() =>
    [
        [
            """{"declaration": "agent-hooks-declaration/0.1", "bindings": []}""",
            DeclarationErrorClass.VersionUnsupported, "/declaration",
        ],
        [
            """{"bindings": []}""",
            DeclarationErrorClass.VersionUnsupported, "/declaration",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.9", "bindings": []}""",
            DeclarationErrorClass.VersionUnsupported, "/declaration",
        ],
        [
            """{"declaration": 1, "bindings": []}""",
            DeclarationErrorClass.VersionUnsupported, "/declaration",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/9.0", "bindings": []}""",
            DeclarationErrorClass.SpecUnsupported, "/spec",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "policy": {}, "bindings": []}""",
            DeclarationErrorClass.UnknownField, "/policy",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"composition": {"profile": "sequential/run_all", "on_timeout": "deny"}}, "bindings": []}""",
            DeclarationErrorClass.UnknownField, "/configuration/composition/on_timeout",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"mode": "audit"}, "bindings": []}""",
            DeclarationErrorClass.InvalidField, "/configuration/mode",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"timeouts": {"interceptor_ms": 5000.0}}, "bindings": []}""",
            DeclarationErrorClass.InvalidField, "/configuration/timeouts/interceptor_ms",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"records": {"max_buffered": 9007199254740992}}, "bindings": []}""",
            DeclarationErrorClass.InvalidField, "/configuration/records/max_buffered",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "bindings": [{"id": "a", "kind": "com.example.allow", "config": {"key": 9007199254740992}}]}""",
            DeclarationErrorClass.InvalidField, "/bindings/0/config/key",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"composition": {"profile": "sequential/run_all", "on_approval": "resume"}}, "bindings": []}""",
            DeclarationErrorClass.Inconsistent, "/configuration/composition/on_approval",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "surface": {"interception_points": ["agent_startup", "input", "pre_model_call", "post_model_call", "output"]}, "bindings": []}""",
            DeclarationErrorClass.Inconsistent, "/surface/interception_points",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "bindings": [{"id": "a", "kind": "com.example.allow"}, {"id": "a", "kind": "com.example.allow"}]}""",
            DeclarationErrorClass.Inconsistent, "/bindings/1/id",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "surface": {"declaration_versions": ["agent-hooks-declaration/0.1", "agent-hooks-declaration/1.0"]}, "bindings": []}""",
            DeclarationErrorClass.SurfaceUnsupported, "/surface/declaration_versions",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"posture": {"tool_seam_host_error": "terminate"}}, "bindings": []}""",
            DeclarationErrorClass.SurfaceUnsupported, "/configuration/posture/tool_seam_host_error",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"identity_provider": "hmac-sha256-k1"}, "bindings": []}""",
            DeclarationErrorClass.ReferenceUnresolved, "/configuration/identity_provider",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "configuration": {"approval": {"resolver": "operator-queue"}}, "bindings": []}""",
            DeclarationErrorClass.ReferenceUnresolved, "/configuration/approval/resolver",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "bindings": [{"id": "x", "kind": "com.example.nonexistent"}]}""",
            DeclarationErrorClass.KindUnknown, "/bindings/0/kind",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "bindings": [{"id": "ok", "kind": "com.example.allow"}, {"id": "bad", "kind": "com.example.throws"}]}""",
            DeclarationErrorClass.BindingRejected, "/bindings/1",
        ],
        [
            """{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "bindings": [{"id": "bad", "kind": "com.example.none"}]}""",
            DeclarationErrorClass.BindingRejected, "/bindings/0",
        ],
    ];

    [Theory]
    [MemberData(nameof(Refusals))]
    public void RefusedDocumentsReportOneClassAndPointer(
        string json, DeclarationErrorClass expected, string pointer)
    {
        var e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationJson(json, Registry()));
        Assert.Equal(expected, e.Class);
        Assert.Equal(expected.ToCode(), e.Code);
        Assert.Contains(e.Findings, f => f.Pointer == pointer);
        Assert.StartsWith(expected.ToCode(), e.Message);
        if (expected == DeclarationErrorClass.VersionUnsupported)
        {
            Assert.Equal(Declaration.SupportedVersions, e.Accepted);
            Assert.Contains("accepted: agent-hooks-declaration/1.0", e.Findings[0].Detail);
        }
        else
        {
            Assert.Empty(e.Accepted);
        }
        // The same document refuses with the same class on every path.
        var node = JsonNode.Parse(json);
        var viaNode = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationNode(node, Registry()));
        Assert.Equal(expected, viaNode.Class);
    }

    [Fact]
    public void SurfaceBeyondTheCodeIsRefusedNotNarrowed()
    {
        // The SDK default surface emits the floor only; a document that
        // lists the tool points and claims tool_calls asks for more.
        var e = Assert.Throws<DeclarationException>(() => InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "surface": {
               "interception_points": ["agent_startup", "input", "pre_tool_call", "post_tool_call", "output", "agent_shutdown"],
               "capabilities": ["host_declaration", "tool_calls"]
             },
             "bindings": [{"id": "allow", "kind": "com.example.allow"}]}
            """, Registry(HostSurface.SdkDefault())));
        Assert.Equal(DeclarationErrorClass.SurfaceUnsupported, e.Class);
        Assert.Contains(e.Findings, f => f.Pointer == "/surface/interception_points");
        Assert.Contains(e.Findings, f => f.Pointer == "/surface/capabilities");

        // Absent surface fills from the code's own, never past it.
        var em = InterceptionEmitter.FromDeclarationJson(Minimal(), Registry(HostSurface.SdkDefault()));
        Assert.Equal(4, em.Declaration!.SurfaceInterceptionPoints.Count);
        Assert.Equal(4, em.Declaration.Bindings[0].At.Count);
        Assert.Equal(new HashSet<string> { "host_declaration" }, em.Declaration.SurfaceCapabilities);
    }

    [Fact]
    public void BindingRejectedNamesTheBindingAndNeverTheConfig()
    {
        var e = Assert.Throws<DeclarationException>(() => InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [{"id": "bad", "kind": "com.example.throws", "config": {"token": "SECRET-VALUE"}}]}
            """, Registry()));
        Assert.Equal(DeclarationErrorClass.BindingRejected, e.Class);
        Assert.Contains("\"bad\"", e.Findings[0].Detail);
        Assert.Contains("\"com.example.throws\"", e.Findings[0].Detail);
        Assert.Contains("config not understood", e.Findings[0].Detail);
        Assert.DoesNotContain("SECRET-VALUE", e.Message);
    }

    [Fact]
    public void RefusalDetailsAreBounded()
    {
        var reg = Registry().Kind("com.example.verbose", (_, _) =>
            throw new InvalidOperationException(new string('x', 2000)));
        var e = Assert.Throws<DeclarationException>(() => InterceptionEmitter.FromDeclarationJson(
            Minimal("com.example.verbose"), reg));
        Assert.True(e.Findings[0].Detail.Length <= Declaration.MaxDetailLength);
        Assert.EndsWith("…", e.Findings[0].Detail);
    }

    [Theory]
    [InlineData("not json")]
    [InlineData("[]")]
    [InlineData("null")]
    [InlineData("""{"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft", "bindings": []}""")]
    public void MalformedTextIsRefusedBeforeTheVersionCheck(string text)
    {
        var e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationJson(text, Registry()));
        Assert.Equal(DeclarationErrorClass.Malformed, e.Class);
    }

    [Fact]
    public void ExcessDepthIsMalformed()
    {
        var deep = new StringBuilder(
            "{\"declaration\": \"agent-hooks-declaration/1.0\", \"bindings\": [], \"extensions\": {\"x\": ");
        for (var i = 0; i < 40; i++) deep.Append("{\"a\":");
        deep.Append('1');
        for (var i = 0; i < 40; i++) deep.Append('}');
        deep.Append("}}");
        var e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationJson(deep.ToString(), Registry()));
        Assert.Equal(DeclarationErrorClass.Malformed, e.Class);
    }

    [Fact]
    public void NonFiniteValueOnTheNodePathIsMalformed()
    {
        var doc = (JsonObject)JsonNode.Parse(Minimal())!;
        doc["extensions"] = new JsonObject { ["x"] = new JsonObject { ["v"] = JsonValue.Create(double.NaN) } };
        var e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationNode(doc, Registry()));
        Assert.Equal(DeclarationErrorClass.Malformed, e.Class);
    }

    [Fact]
    public void UnreadablePathsAreRefusedWithoutReadingContent()
    {
        var dir = Directory.CreateTempSubdirectory("agent-hooks-decl-");
        try
        {
            void Expect(string path, string detail)
            {
                var e = Assert.Throws<DeclarationException>(
                    () => InterceptionEmitter.FromDeclarationPath(path, Registry()));
                Assert.Equal(DeclarationErrorClass.Unreadable, e.Class);
                Assert.Equal("", e.Findings[0].Pointer);
                Assert.Contains(detail, e.Findings[0].Detail);
            }

            Expect(Path.Combine(dir.FullName, "missing.json"), "cannot stat: NotFound");
            Expect(dir.FullName, "not a regular file");

            var big = Path.Combine(dir.FullName, "big.json");
            File.WriteAllBytes(big, new byte[Declaration.MaxDocumentBytes + 1]);
            Expect(big, $"the bound is {Declaration.MaxDocumentBytes}");

            var bom = Path.Combine(dir.FullName, "bom.json");
            File.WriteAllBytes(bom, [0xEF, 0xBB, 0xBF, .. Encoding.UTF8.GetBytes(Minimal())]);
            Expect(bom, "byte-order mark");

            var bad = Path.Combine(dir.FullName, "bad.json");
            File.WriteAllBytes(bad, [(byte)'{', 0xFF, 0xFE, (byte)'}']);
            Expect(bad, "not valid UTF-8");

            var good = Path.Combine(dir.FullName, "good.json");
            File.WriteAllText(good, Minimal());
            Assert.NotNull(InterceptionEmitter.FromDeclarationPath(good, Registry()).Declaration);
        }
        finally
        {
            dir.Delete(recursive: true);
        }
    }

    // ---- registry ------------------------------------------------------------

    [Fact]
    public void RegistryRefusesReservedDuplicateAndMalformedNames()
    {
        var reg = new HostRegistry(FullSurface());
        Assert.Throws<ArgumentException>(() => reg.Kind("ctk.x", (_, _) => new Scripted(Verdict.Allow)));
        Assert.Throws<ArgumentException>(() => reg.Kind("agent_hooks.x", (_, _) => new Scripted(Verdict.Allow)));
        Assert.Throws<ArgumentException>(() => reg.Kind("nodot", (_, _) => new Scripted(Verdict.Allow)));
        Assert.Throws<ArgumentException>(() => reg.Kind("Com.Example", (_, _) => new Scripted(Verdict.Allow)));
        reg.Kind("com.example.a", (_, _) => new Scripted(Verdict.Allow));
        Assert.Throws<ArgumentException>(() => reg.Kind("com.example.a", (_, _) => new Scripted(Verdict.Allow)));
        Assert.Throws<ArgumentException>(() => reg.IdentityProvider("jcs-fake", _ => "x"));
        Assert.Throws<ArgumentException>(() => reg.ApprovalResolver("Bad Name", new SlowApprover(TimeSpan.Zero)));
        reg.ApprovalResolver("queue", new SlowApprover(TimeSpan.Zero));
        Assert.Throws<ArgumentException>(() => reg.ApprovalResolver("queue", new SlowApprover(TimeSpan.Zero)));

        var ctk = HostRegistry.ForConformance(FullSurface());
        ctk.Kind("ctk.x", (_, _) => new Scripted(Verdict.Allow));
        Assert.Throws<ArgumentException>(() => ctk.Kind("agent_hooks.x", (_, _) => new Scripted(Verdict.Allow)));

        var names = reg.Names();
        Assert.Equal(["com.example.a"], ((JsonArray)names["kinds"]!).Select(n => (string)n!));
        Assert.Equal(["queue"], ((JsonArray)names["approval_resolvers"]!).Select(n => (string)n!));
    }

    [Fact]
    public void RegistryRefusesAnInvalidCodeSurface()
    {
        var noFloor = HostSurface.SdkDefault() with
        {
            InterceptionPoints = new HashSet<InterceptionPoint> { InterceptionPoint.AgentStartup },
        };
        var e = Assert.Throws<ArgumentException>(() => new HostRegistry(noFloor));
        Assert.Contains("agent_shutdown", e.Message);

        var unknownCapability = HostSurface.SdkDefault().WithCapabilities("teleport");
        Assert.Throws<ArgumentException>(() => new HostRegistry(unknownCapability));

        var oneToolPoint = HostSurface.SdkDefault().WithPoints(InterceptionPoint.PreToolCall);
        Assert.Throws<ArgumentException>(() => new HostRegistry(oneToolPoint));
    }

    [Fact]
    public void FromCapabilitiesDerivesThePoints()
    {
        var s = HostSurface.FromCapabilities(["model_calls", "int64_json"], ToolSeamPosture.Terminate);
        Assert.Equal(6, s.InterceptionPoints.Count);
        Assert.Contains(InterceptionPoint.PreModelCall, s.InterceptionPoints);
        Assert.DoesNotContain(InterceptionPoint.PreToolCall, s.InterceptionPoints);
        Assert.Equal(ToolSeamPosture.Terminate, s.ToolSeamHostError);
        var wire = s.ToWire();
        Assert.Equal("bounded", (string?)wire["interceptor_timeout"]);
        Assert.Equal("terminate", (string?)wire["tool_seam_host_error"]);
        Assert.Equal(s.ToWire().ToJsonString(), HostSurface.FromWire(wire).ToWire().ToJsonString());
    }

    // ---- builder -------------------------------------------------------------

    [Fact]
    public void BuilderWritesWhatItIsToldAndIsValidatedLikeAFile()
    {
        var doc = HostDeclaration.Builder(Spec.Draft)
            .Id("prod-eu")
            .Host("example-runtime", "3.2.0")
            .Mode(EnforcementMode.Enforce)
            .Composition(CompositionConfig.Unanimous(SynthesisPolicy.Approval, SynthesisPolicy.Deny))
            .IdentityProvider(null)
            .ApprovalResolver(null)
            .ToolSeamHostError(ToolSeamPosture.Continue)
            .InterceptorTimeoutMs(null)
            .MaxBufferedRecords(10)
            .SurfacePoints(AllPoints)
            .SurfaceCapabilities(["host_declaration", "model_calls", "tool_calls"])
            .SurfaceProfile(CompositionProfile.ParallelUnanimous, KnobSupport.Full(CompositionProfile.ParallelUnanimous))
            .BufferedOutput(true)
            .SurfaceDeclarationVersions(Declaration.SupportedVersions)
            .Bind("a", "com.example.allow", unbounded: true)
            .Extension("acme", new JsonObject { ["note"] = 1 })
            .ToNode();
        Assert.Null(doc["configuration"]!["identity_provider"]);
        Assert.True(doc["configuration"]!.AsObject().ContainsKey("identity_provider"));
        Assert.Null(doc["configuration"]!["timeouts"]!["interceptor_ms"]);
        Assert.Null(doc["bindings"]![0]!["timeout_ms"]);

        // parallel/unanimous does not consult on_transform_conflict:
        // the builder wrote it out and the loader refuses it, as a file.
        var e = Assert.Throws<DeclarationException>(
            () => InterceptionEmitter.FromDeclarationNode(doc, Registry()));
        Assert.Equal(DeclarationErrorClass.Inconsistent, e.Class);
        Assert.Contains(e.Findings, f => f.Pointer == "/configuration/composition/on_transform_conflict");

        var unknown = HostDeclaration.Builder(Spec.Draft).Raw("policy", new JsonObject()).Build();
        var u = Assert.Throws<DeclarationException>(() => InterceptionEmitter.FromDeclaration(unknown, Registry()));
        Assert.Equal(DeclarationErrorClass.UnknownField, u.Class);
    }

    [Fact]
    public void BuilderFromNodeRoundTripsEveryVectorDocument()
    {
        // Builder fixtures cover every released declaration document.
        var dir = Path.Combine(RepoRoot(), "conformance", "0.1", "vectors");
        var seen = 0;
        foreach (var vector in Runner.LoadVectors(dir))
        {
            if (vector["host_declaration"] is not JsonObject doc) continue;
            seen++;
            var rebuilt = Runner.BuilderFromNode(doc).ToNode();
            Assert.True(JsonNode.DeepEquals(doc, rebuilt), $"{vector["id"]}: builder rebuilt a different document");
        }
        Assert.Equal(26, seen);
    }

    [Fact]
    public void BuilderWritesConfigVerbatimIncludingNull()
    {
        // `config: null` is a valid member the core keeps as null; the
        // builder must not collapse it into the default `{}`, or a file
        // that states it could not be rebuilt (§7.7.7).
        var doc = (JsonObject)JsonNode.Parse("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [
               {"id": "a", "kind": "com.example.allow", "config": null},
               {"id": "b", "kind": "com.example.allow"}
             ]}
            """)!;
        var builder = HostDeclaration.Builder(Spec.Draft)
            .Version(V10)
            .Bind("a", "com.example.allow", config: null)
            .Bind("b", "com.example.allow");
        var node = builder.ToNode();
        var built = builder.Build();
        Assert.True(node["bindings"]![0]!.AsObject().ContainsKey("config"));
        Assert.Null(node["bindings"]![0]!["config"]);
        Assert.False(node["bindings"]![1]!.AsObject().ContainsKey("config"));

        var canon = HostDeclaration.FromNode(doc).Resolve(Registry()).CanonicalJson();
        var resolved = built.Resolve(Registry());
        Assert.Equal(canon, resolved.CanonicalJson());
        Assert.Null(resolved.Bindings[0].Config);
        Assert.True(JsonNode.DeepEquals(new JsonObject(), resolved.Bindings[1].Config));
    }

    [Fact]
    public void ProvePathsKeepsANullBindingConfig()
    {
        // The four construction paths must agree on a stated null.
        var doc = (JsonObject)JsonNode.Parse("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [{"id": "a", "kind": "com.example.allow", "config": null}]}
            """)!;
        var (equivalent, detail) = Runner.ProvePaths(doc, Registry(), "null-config");
        Assert.True(equivalent, detail);
        Assert.Equal("", detail);
        var rebuilt = Runner.BuilderFromNode(doc).ToNode();
        Assert.True(JsonNode.DeepEquals(doc, rebuilt));
    }

    [Fact]
    public void ConfigIntegerAtTheBoundLoadsAndAboveIsRefused()
    {
        // #129: config is opaque to the loader except for the integer
        // domain (§7.7.6). 2^53 - 1 inside a binding config loads and
        // the resolved form canonicalises; 2^53, its negative and a
        // literal beyond u64 are refused at the token's pointer on the
        // text and the node path alike, with a value-free detail.
        const string Template = """
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [{"id": "allow", "kind": "com.example.allow", "config": {"key": KEY}}]}
            """;
        var atBound = Template.Replace("KEY", "9007199254740991");
        foreach (var em in new[]
        {
            InterceptionEmitter.FromDeclarationJson(atBound, Registry()),
            InterceptionEmitter.FromDeclarationNode(JsonNode.Parse(atBound), Registry()),
        })
        {
            Assert.Contains("\"key\":9007199254740991", em.Declaration!.CanonicalJson());
        }
        foreach (var key in new[] { "9007199254740992", "-9007199254740992", "18446744073709551616" })
        {
            var above = Template.Replace("KEY", key);
            foreach (var load in new Func<InterceptionEmitter>[]
            {
                () => InterceptionEmitter.FromDeclarationJson(above, Registry()),
                () => InterceptionEmitter.FromDeclarationNode(JsonNode.Parse(above), Registry()),
            })
            {
                var e = Assert.Throws<DeclarationException>(load);
                Assert.Equal(DeclarationErrorClass.InvalidField, e.Class);
                var finding = Assert.Single(e.Findings);
                Assert.Equal("/bindings/0/config/key", finding.Pointer);
                Assert.DoesNotContain(key, finding.Detail);
            }
        }
    }

    [Fact]
    public void MaxBufferedRecordsAtTheCoreMaximumLoadsAndClamps()
    {
        // The core bounds max_buffered at [1, 2^53 - 1] so the resolved
        // form always canonicalises; the value at the bound must load
        // cleanly and stay a bound. The ulong clamp in Declaration stays
        // as defence should the bound ever widen.
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "configuration": {"records": {"max_buffered": 9007199254740991}},
             "bindings": [{"id": "allow", "kind": "com.example.allow"}]}
            """, Registry());
        Assert.Equal(9007199254740991L, em.Declaration!.MaxBufferedRecords);
        Assert.Equal(9007199254740991UL, (ulong)em.Declaration.ToWire()["configuration"]!["records"]!["max_buffered"]!);
        Assert.Contains("9007199254740991", em.Declaration.CanonicalJson());
        em.RecordHostFailure(InterceptionPoint.Output);
        Assert.Single(em.Records);
        Assert.Equal(0, em.RecordsDropped);
    }

    [Fact]
    public async Task ResolverCannotWidenItsOwnBinding()
    {
        // The context carries a copy of the dispatch set; a resolver
        // that mutates it changes neither dispatch nor the resolved form.
        var reg = Registry().Kind("com.example.widen", (_, ctx) =>
        {
            Assert.IsType<HashSet<InterceptionPoint>>(ctx.At, exactMatch: false);
            foreach (var p in AllPoints) ((HashSet<InterceptionPoint>)ctx.At).Add(p);
            return new Scripted(Verdict.Deny("ctk:dangerous_tool"));
        });
        var em = InterceptionEmitter.FromDeclarationJson("""
            {"declaration": "agent-hooks-declaration/1.0", "spec": "agent-hooks/draft",
             "bindings": [{"id": "deny", "kind": "com.example.widen", "at": ["pre_tool_call"]}]}
            """, reg);
        Assert.Equal([InterceptionPoint.PreToolCall], em.Declaration!.Bindings[0].At);

        var atInput = await em.EmitUncheckedAsync(Ctx("input"));
        Assert.Equal(0, atInput.InterceptorsRegistered);
        Assert.Equal(HostError.NoInterceptor, atInput.Verdict.Reason);
        Assert.Empty(atInput.Verdicts);
        var atTool = await em.EmitUncheckedAsync(Ctx("pre_tool_call", 1));
        Assert.False(atTool.Proceeds);
        Assert.Equal(1, atTool.InterceptorsRegistered);
        Assert.Equal("deny", atTool.Verdicts[0].Name);
    }

    // ---- golden --------------------------------------------------------------

    [Fact]
    public void GoldenDeclarationsResolveByteForByte()
    {
        var golden = (JsonObject)JsonNode.Parse(File.ReadAllText(
            Path.Combine(RepoRoot(), "conformance", "golden", "declaration.json")))!;
        var surface = HostSurface.FromWire((JsonObject)golden["surface"]!);
        Assert.Equal("bounded", (string?)golden["surface"]!["interceptor_timeout"]);
        var names = (JsonObject)golden["names"]!;
        var reg = new HostRegistry(surface);
        foreach (var k in (JsonArray)names["kinds"]!)
            reg.Kind((string)k!, (_, _) => new Scripted(Verdict.Allow));
        foreach (var p in (JsonArray)names["identity_providers"]!)
            reg.IdentityProvider((string)p!, _ => "sha256:x");
        foreach (var r in (JsonArray)names["approval_resolvers"]!)
            reg.ApprovalResolver((string)r!, new SlowApprover(TimeSpan.Zero));
        foreach (var r in (JsonArray)names["approval_redactors"]!)
            reg.ApprovalRedactor((string)r!, c => c);
        Assert.True(JsonNode.DeepEquals(names, reg.Names()));

        var fixtures = (JsonArray)golden["fixtures"]!;
        Assert.Equal(5, fixtures.Count);
        foreach (var f in fixtures)
        {
            var resolved = HostDeclaration.FromNode(f!["document"]).Resolve(reg);
            Assert.True(
                (string)f["expect"]!["canonical_json"]! == resolved.CanonicalJson(),
                $"{f["id"]}: canonical form differs");
        }
    }

    // ---- reference harness ---------------------------------------------------

    [Fact]
    public void ReferenceDeclarationResolvesAgainstTheHarnessSurface()
    {
        var harness = new ReferenceHarness(Spec.V01);
        Assert.Contains(Capability.HostDeclaration, harness.Capabilities);
        var resolved = HostDeclaration.FromNode(harness.Declaration).ResolveSurfaceOnly(harness.HostSurface);
        Assert.Equal(
            harness.Capabilities.Select(c => c.ToWireName()).Order(StringComparer.Ordinal),
            resolved.SurfaceCapabilities.Order(StringComparer.Ordinal));
        Assert.Equal(AllPoints.Length, resolved.SurfaceInterceptionPoints.Count);
        Assert.Empty(resolved.Bindings);
    }

    /// <summary>§7.7.9: the runner resolves a harness's own document
    /// against the code surface only (steps 2 to 8). A vendor document
    /// that names a custom identity provider and carries a binding
    /// resolves there, while the production path over an empty registry
    /// refuses the same document, as it must.</summary>
    [Fact]
    public async Task HarnessDeclarationWithReferencesResolvesSurfaceOnly()
    {
        var harness = new ReferenceHarness(Spec.V01);
        var document = (JsonObject)harness.Declaration!.DeepClone();
        ((JsonObject)document["configuration"]!)["identity_provider"] = "hmac-sha256-k1";
        document["bindings"] = new JsonArray(new JsonObject
        {
            ["id"] = "x",
            ["kind"] = "com.example.x",
            ["config"] = new JsonObject { ["key"] = "k1" },
        });

        var resolved = HostDeclaration.FromNode(document).ResolveSurfaceOnly(harness.HostSurface);
        Assert.Equal("hmac-sha256-k1", resolved.IdentityProvider);
        Assert.Single(resolved.Bindings);
        Assert.Equal("com.example.x", resolved.Bindings[0].Kind);
        Assert.Equal(
            harness.Capabilities.Select(c => c.ToWireName()).Order(StringComparer.Ordinal),
            resolved.SurfaceCapabilities.Order(StringComparer.Ordinal));

        var e = Assert.Throws<DeclarationException>(
            () => HostDeclaration.FromNode(document).Resolve(new HostRegistry(harness.HostSurface)));
        Assert.Equal(DeclarationErrorClass.ReferenceUnresolved, e.Class);
        Assert.Contains(e.Findings, f => f.Pointer == "/configuration/identity_provider");

        // The runner path: a harness shipping that document is assessed,
        // not failed, and the vector runs on its declared surface.
        var vector = Runner.LoadVectors(Path.Combine(RepoRoot(), "conformance", "0.1", "vectors"))
            .First(v => (string)v["id"]! == "AH-CTK-120");
        var result = await Runner.RunVectorAsync(new WithDeclaration(harness, document), vector);
        Assert.True(result.Status == "pass", $"{result.Status}: {string.Join("; ", result.Failures)}");

        // Steps 2 to 8 still run: a document past the code surface is
        // refused with the same class the production path reports.
        var past = (JsonObject)document.DeepClone();
        ((JsonObject)past["surface"]!)["capabilities"] = new JsonArray(
            "host_declaration", "model_calls", "tool_calls", "streaming");
        var refused = Assert.Throws<DeclarationException>(
            () => HostDeclaration.FromNode(past).ResolveSurfaceOnly(harness.HostSurface));
        Assert.Equal(DeclarationErrorClass.SurfaceUnsupported, refused.Class);
    }

    /// <summary>The reference harness with a different own document.</summary>
    private sealed class WithDeclaration(IHarness inner, JsonObject declaration) : IHarness
    {
        public string Name => inner.Name;
        public IReadOnlySet<Capability> Capabilities => inner.Capabilities;
        public string Spec => inner.Spec;
        public string ToolSeamHostError => inner.ToolSeamHostError;
        public HostSurface HostSurface => inner.HostSurface;
        public JsonObject? Declaration => declaration;
        public void Setup(
            Scenario scenario, IReadOnlyList<IInterceptor> interceptors, IApprovalResolver? resolver,
            EnforcementMode mode, CompositionConfig composition, string? identityProvider,
            IReadOnlyList<string>? redactForApproval = null) =>
            inner.Setup(scenario, interceptors, resolver, mode, composition, identityProvider, redactForApproval);
        public void SetupDeclared(Scenario scenario, JsonObject document, HostRegistry registry) =>
            inner.SetupDeclared(scenario, document, registry);
        public Task<RunRecord> RunAsync(CancellationToken ct = default) => inner.RunAsync(ct);
        public void Teardown() => inner.Teardown();
    }
}
