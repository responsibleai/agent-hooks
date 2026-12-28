// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json;
using System.Text.Json.Nodes;
using Xunit;
using static ResponsibleAI.AgentHooks.SubstitutedForExtensions;

namespace ResponsibleAI.AgentHooks;

public sealed class HookEmitterTests
{
    private static readonly BindingOptions Continue = new() { Name = "guard", OnError = OnError.Continue };

    [Theory]
    [InlineData(false)]
    [InlineData(true)]
    public async Task FirstDenyPreservesWinningEvidenceAndProjectsOnlyDefinedMembers(bool deny)
    {
        var records = new List<InterceptionRecord>();
        var builder = HookEmitter.CreateBuilder().WithRecordSink(records.Add);
        if (deny)
            builder.Use((_, _) => Task.FromResult<HookOutcome>(Response("allow")));
        var decision = deny ? "deny" : "allow";
        var emitter = builder.Use((_, _) => Task.FromResult<HookOutcome>(Response(decision))).Build();

        var result = await emitter.EmitAsync(PreToolCall());

        var record = Assert.Single(records);
        Assert.Equal(!deny, result.Proceeds);
        Assert.Equal(deny ? VerdictDecision.Deny : VerdictDecision.Allow, record.Verdict.Decision);
        Assert.Equal(deny ? 1 : (int?)null, record.DecidedBy.Value);
        Assert.Equal($"urn:fixture:{decision}", record.Verdict.Evidence?.Artefact);
        Assert.Equal("urn:fixture:proof", record.Verdict.Evidence!.VerificationPointers!["proof"]);
        Assert.Empty(record.Verdict.Evidence.AdditionalProperties);
        Assert.Equal(record.Verdict.Evidence.Artefact, result.Verdict.Evidence?.Artefact);
        Assert.Equal("raw-only", result.Verdict.Raw.GetProperty("evidence").GetProperty("future").GetString());

        static JsonObject Response(string decision) => new()
        {
            ["verdict"] = new JsonObject
            {
                ["decision"] = decision,
                ["reason"] = "fixture",
                ["evidence"] = new JsonObject
                {
                    ["artefact"] = $"urn:fixture:{decision}",
                    ["verification_pointers"] = new JsonObject { ["proof"] = "urn:fixture:proof" },
                    ["future"] = "raw-only",
                },
            },
        };
    }

    [Fact]
    public async Task SoleAllowProjectsEvidenceWithoutApproval()
    {
        var records = new List<InterceptionRecord>();
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(JsonNode.Parse(
                """{"verdict":{"decision":"allow","approval":{},"evidence":{"artefact":"urn:proof"}}}""")!.AsObject()))
            .WithRecordSink(records.Add)
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.True(result.Proceeds);
        var verdict = HookSerializer.Serialize(Assert.Single(records))["verdict"]!.AsObject();
        Assert.Equal("urn:proof", verdict["evidence"]?["artefact"]?.GetValue<string>());
        Assert.False(verdict.ContainsKey("approval"));
    }

    [Fact]
    public async Task TypedTransformIsEnforcedOnTheReturnedRequestAndProjectedOutOfTheRecord()
    {
        var records = new List<InterceptionRecord>();
        var emitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((request, _) => Task.FromResult(new PreToolHookResponse
            {
                Verdict = new PreToolTransformVerdict
                {
                    Transform = new PreToolHookTransform
                    {
                        Args = new JsonObject { ["query"] = "redacted" },
                    },
                },
            }))
            .WithRecordSink(records.Add)
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.True(result.Proceeds);
        Assert.Equal("redacted", result.Request.ToolCall.Args["query"]?.GetValue<string>());
        Assert.False(result.Request.ToolCall.Args.ContainsKey("collection"));
        Assert.Same(result.Record, Assert.Single(records));
        Assert.Equal(VerdictDecision.Transform, result.Record.Verdict.Decision);
        Assert.Null(HookSerializer.Serialize(result.Record)["verdict"]!["transform"]);
        Assert.Equal(0, result.Record.DecidedBy.Value);
        Assert.NotEqual(result.Record.InputIdentity, result.Record.EnforcedIdentity);
        Assert.Equal(JsonCanonicalizer.ContextIdentity(HookSerializer.Serialize(result.Request)), result.Record.EnforcedIdentity);
    }

    [Fact]
    public async Task UnboundPointsAndInvalidRequestsFailClosedBeforeDispatch()
    {
        var calls = 0;
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => { calls++; return Task.FromResult<HookOutcome>(Allow()); }, null, InterceptionPoint.Input)
            .Build();

        var unbound = await emitter.EmitAsync(PreToolCall());
        Assert.False(unbound.Proceeds);
        Assert.Equal(HostErrors.NoInterceptor, unbound.Verdict.Reason);

        var invalid = HookSerializer.Serialize(PreToolCall());
        invalid["interception_point"] = "input";
        var refused = await emitter.EmitAsync(invalid);
        Assert.False(refused.Proceeds);
        Assert.Equal(HostErrors.ContextInvalid, refused.Verdict.Reason);
        Assert.Null(refused.Record.InputIdentity);
        Assert.Equal(0, calls);
    }

    [Fact]
    public async Task TimeoutUnderContinueSubstitutesAnAllowAndNotifiesTheHost()
    {
        var notices = new List<ControlFailureNotice>();
        var emitter = HookEmitter.CreateBuilder()
            .Use(async (_, ct) => { await Task.Delay(Timeout.Infinite, ct); return Allow(); }, Continue with { Timeout = TimeSpan.FromMilliseconds(20) })
            .OnControlFailure(notices.Add)
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.True(result.Proceeds);
        var notice = Assert.Single(notices);
        Assert.Equal(("guard", HostErrors.InterceptorTimeout), (notice.Binding, notice.Reason));
        Assert.Equal("guard: host_error:interceptor_timeout; host continued", Assert.Single(result.Verdict.Warnings).Message);
        Assert.Equal(HostErrors.ControlFailedWarning, result.Verdict.Warnings[0].Reason);
        Assert.Equal(HostErrors.InterceptorTimeout, result.Record.Verdicts![0].SubstitutedFor!.Value.ToWire());
    }

    [Fact]
    public async Task HostCancellationIsNeverContinuedAndMalformedVerdictsAre()
    {
        using var cancelled = new CancellationTokenSource();
        cancelled.Cancel();
        var hang = HookEmitter.CreateBuilder()
            .Use(async (_, ct) => { await Task.Delay(Timeout.Infinite, ct); return Allow(); }, Continue)
            .OnControlFailure(_ => { })
            .Build();
        var result = await hang.EmitAsync(PreToolCall(), cancelled.Token);
        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.InterceptorFailed, result.Verdict.Reason);

        var malformed = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject { ["verdict"] = new JsonObject { ["decision"] = "transform" } }), Continue)
            .OnControlFailure(_ => { })
            .Build();
        var continued = await malformed.EmitAsync(PreToolCall());
        Assert.True(continued.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, continued.Record.Verdicts![0].SubstitutedFor!.Value.ToWire());
    }

    [Theory]
    [InlineData(true, true, "approval")]
    [InlineData(false, false, "rejection")]
    public async Task ApprovalLiftsALiftableDenyOnlyWithAnEchoedPermit(bool echo, bool proceeds, string expectedResolvedBy)
    {
        var resolvedBy = new ResolvedBy(expectedResolvedBy);
        ApprovalRequest? seen = null;
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject { ["decision"] = "deny", ["reason"] = "needs_review", ["approval"] = new JsonObject() },
            }))
            .WithApprovalRedactor(context => { context["tool_call"]!["args"] = new JsonObject(); return context; })
            .WithApprovalResolver((request, _) =>
            {
                seen = request;
                return Task.FromResult<IApprovalResolution>(new ApproveResolution
                {
                    ContextIdentity = echo ? request.ContextIdentity : "sha256:other",
                    Verdict = new AllowVerdict(),
                });
            })
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.Equal(proceeds, result.Proceeds);
        Assert.Equal(resolvedBy, result.Record.ResolvedBy);
        Assert.Empty(HookSerializer.Serialize(seen!)["context"]!["tool_call"]!["args"]!.AsObject());
        if (!echo) Assert.Equal(HostErrors.ApprovalIdentityMismatch, result.Verdict.Reason);
    }

    [Fact]
    public async Task ParallelStrictestRefusesConflictingTransforms()
    {
        static Func<HookCall, CancellationToken, Task<HookOutcome>> Rewrite(string query) => (_, _) =>
            Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject { ["decision"] = "transform", ["transform"] = new JsonObject { ["args"] = new JsonObject { ["query"] = query } } },
            });
        var emitter = HookEmitter.CreateBuilder()
            .WithComposition(CompositionProfile.ParallelStrictest)
            .Use(Rewrite("a"))
            .Use(Rewrite("b"))
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.TransformConflict, result.Verdict.Reason);
        Assert.Equal(2, result.Record.Verdicts!.Length);
    }

    [Fact]
    public async Task RecordsTruncateMessagesAndSinkFailuresAreSwallowed()
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject { ["decision"] = "deny", ["reason"] = "r", ["message"] = new string('é', 200) },
            }))
            .WithRecordSink(_ => throw new InvalidOperationException())
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.EndsWith("\u2026", result.Record.Verdict.Message!);
        Assert.Equal(126 + 1, result.Record.Verdict.Message!.Length);
        Assert.Equal(255, System.Text.Encoding.UTF8.GetByteCount(result.Record.Verdict.Message!));
        Assert.Equal(new string('é', 200), result.Verdict.Message);
    }

    [Fact]
    public async Task RecordsCarryOnlyDefinedVerdictMembers()
    {
        var records = new List<InterceptionRecord>();
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject
                {
                    ["decision"] = "deny",
                    ["reason"] = "r",
                    ["private_payload"] = "secret",
                    ["warnings"] = new JsonArray(new JsonObject { ["reason"] = "w", ["message"] = "m", ["private_payload"] = "secret" }),
                    ["evidence"] = new JsonObject { ["artefact"] = "sha256:00", ["private_payload"] = "secret" },
                },
            }))
            .WithRecordSink(records.Add)
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        var recorded = HookSerializer.Serialize(Assert.Single(records))["verdict"]!.ToJsonString();
        Assert.DoesNotContain("secret", recorded, StringComparison.Ordinal);
        Assert.Contains("sha256:00", recorded, StringComparison.Ordinal);
        Assert.Equal("w", Assert.Single(result.Record.Verdict.Warnings!).Reason);
    }

    [Fact]
    public async Task UnknownResponseMembersOutsideTheIJsonDomainInvalidateTheVerdict()
    {
        var records = new List<InterceptionRecord>();
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject
                {
                    ["decision"] = "allow",
                    ["warnings"] = new JsonArray(new JsonObject { ["reason"] = "w", ["future"] = 9007199254740992L }),
                },
            }))
            .WithRecordSink(records.Add)
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, result.Verdict.Reason);
        Assert.Equal(HostErrors.VerdictInvalid, Assert.Single(records).Verdict.Reason);
    }

    [Theory]
    [InlineData("""{ "decision": "allow", "transform": { "args": { "n": 9007199254740992 } } }""")]
    [InlineData("""{ "decision": "transform", "transform": { "args": {}, "future": 9007199254740992 } }""")]
    public async Task OnlyTheTransformReplacementIsDeferredFromTheEarlyIJsonCheck(string verdict)
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject { ["verdict"] = JsonNode.Parse(verdict) }))
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, result.Verdict.Reason);
    }

    [Fact]
    public async Task AnOutOfDomainTransformReplacementIsAContextFailureAtFinalize()
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = JsonNode.Parse("""{ "decision": "transform", "transform": { "args": { "n": 9007199254740992 } } }"""),
            }))
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.ContextInvalid, result.Verdict.Reason);
    }

    [Fact]
    public async Task WarningsDeduplicateOnReasonAndMessageOnly()
    {
        static HookOutcome Allow(string extra) => new JsonObject
        {
            ["verdict"] = new JsonObject
            {
                ["decision"] = "allow",
                ["warnings"] = new JsonArray(new JsonObject { ["reason"] = "w", ["message"] = "m", ["future"] = extra }),
            },
        };
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult(Allow("a")))
            .Use((_, _) => Task.FromResult(Allow("b")))
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.True(result.Proceeds);
        Assert.Equal("w", Assert.Single(result.Verdict.Warnings).Reason);
    }

    [Fact]
    public void HostFailuresAreRecordedWithoutIdentities()
    {
        var record = HookEmitter.CreateBuilder().Build()
            .RecordHostFailure(InterceptionPoint.Output, "adapter failed", timestamp: "2026-01-01T00:00:00Z");

        Assert.Equal((VerdictDecision.Deny, HostErrors.ContextInvalid), (record.Verdict.Decision, record.Verdict.Reason!));
        Assert.Equal(new DateTimeOffset(2026, 1, 1, 0, 0, 0, TimeSpan.Zero), record.Timestamp);
        Assert.Null(record.InputIdentity);
    }

    [Fact]
    public async Task TypedEmissionsTolerateIntegersOutsideTheCanonicalDomain()
    {
        var request = PreToolCall();
        request.Extensions = new ExtensionData { ["acme"] = JsonSerializer.SerializeToElement(9007199254740993L) };

        var result = await HookEmitter.CreateBuilder().Build().EmitAsync(request);

        Assert.False(result.Proceeds);
        Assert.Same(request, result.Request);
    }

    [Fact]
    public async Task TimeoutsCancelTheInterceptor()
    {
        CancellationToken seen = default;
        var emitter = HookEmitter.CreateBuilder()
            .Use(async (_, ct) =>
            {
                seen = ct;
                await Task.Delay(Timeout.Infinite, ct);
                return Allow();
            }, Continue with { Timeout = TimeSpan.FromMilliseconds(20) })
            .OnControlFailure(_ => { })
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.True(result.Proceeds);
        Assert.True(seen.IsCancellationRequested);
    }

    [Fact]
    public async Task CallerCancellationReturnsPromptlyFromAnUncooperativeInterceptor()
    {
        var never = new TaskCompletionSource<HookOutcome>();
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => never.Task, Continue with { Timeout = TimeSpan.FromMinutes(5) })
            .OnControlFailure(_ => { })
            .Build();
        using var caller = new CancellationTokenSource(TimeSpan.FromMilliseconds(50));

        var result = await emitter.EmitAsync(PreToolCall(), caller.Token).WaitAsync(TimeSpan.FromSeconds(5));

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.InterceptorFailed, result.Verdict.Reason);
    }

    [Theory]
    [InlineData("""{ "outcome": "maybe" }""", HostErrors.ApprovalIdentityMismatch)]
    [InlineData("""{ "context_identity": "sha256:other", "outcome": "approve", "verdict": { "decision": "allow" } }""", HostErrors.ApprovalIdentityMismatch)]
    [InlineData("""{ "context_identity": "$echo", "outcome": "maybe", "verdict": { "decision": "allow" } }""", HostErrors.ApprovalResolverFailed)]
    [InlineData("""{ "context_identity": "$echo", "outcome": "approve" }""", HostErrors.ApprovalResolverFailed)]
    [InlineData("""{ "context_identity": "$echo", "outcome": "unresolved", "verdict": { "decision": "allow" } }""", HostErrors.ApprovalResolverFailed)]
    [InlineData("""{ "context_identity": "$echo", "outcome": "unresolved" }""", HostErrors.ApprovalUnresolved)]
    [InlineData("""{ "context_identity": "$echo", "outcome": "approve", "verdict": { "decision": "allow", "evidence": "$big" } }""", HostErrors.VerdictInvalid)]
    public async Task ApprovalResolutionsAreValidatedInSpecOrder(string resolution, string reason)
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(LiftableDeny()))
            .WithApprovalResolver(new Resolver(request =>
            {
                var json = resolution
                    .Replace("\"$echo\"", request["context_identity"]!.ToJsonString())
                    .Replace("\"$big\"", new JsonObject { ["artefact"] = new string('x', 10240) }.ToJsonString());
                return JsonNode.Parse(json)!.AsObject();
            }))
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(reason, result.Verdict.Reason);
    }

    [Fact]
    public async Task AResolutionOutsideTheIJsonDomainDoesNotLiftTheDenyUnderContinue()
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(LiftableDeny()), Continue)
            .OnControlFailure(_ => { })
            .WithApprovalResolver(new Resolver(request => new JsonObject
            {
                ["context_identity"] = request["context_identity"]!.DeepClone(),
                ["outcome"] = "approve",
                ["verdict"] = new JsonObject { ["decision"] = "allow", ["future"] = 9007199254740992L },
            }))
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, result.Verdict.Reason);
        Assert.All(result.Record.Verdicts!, v => Assert.Null(v.SubstitutedFor));
    }

    [Fact]
    public async Task ARejectionKeepsTheResolverWarningsAlongsideThePool()
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject { ["decision"] = "allow", ["warnings"] = new JsonArray(new JsonObject { ["reason"] = "w0" }) },
            }))
            .Use((_, _) => Task.FromResult<HookOutcome>(LiftableDeny()))
            .WithApprovalResolver(new Resolver(request => new JsonObject
            {
                ["context_identity"] = request["context_identity"]!.DeepClone(),
                ["outcome"] = "reject",
                ["verdict"] = new JsonObject
                {
                    ["decision"] = "deny",
                    ["reason"] = "nope",
                    ["warnings"] = new JsonArray(new JsonObject { ["reason"] = "w1" }),
                },
            }))
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.Equal(ResolvedBy.Rejection, result.Record.ResolvedBy);
        Assert.Equal(["w0", "w1"], result.Verdict.Warnings.Select(w => w.Reason));
    }

    [Theory]
    [InlineData(1, 1)]
    [InlineData(2, 2)]
    public async Task IdentityProviderFailuresFailClosedWithoutARetry(int failingCall, int expectedCalls)
    {
        var calls = 0;
        var provider = new IdentityProvider("acme", request =>
            ++calls == failingCall ? throw new InvalidOperationException() : IdentityProvider.JcsSha256.Compute(request));
        var emitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((_, _) => Task.FromResult(new PreToolHookResponse
            {
                Verdict = new PreToolTransformVerdict
                {
                    Transform = new PreToolHookTransform { Args = new JsonObject() },
                },
            }))
            .WithIdentityProvider(provider)
            .Build();

        var result = await emitter.EmitAsync(PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.ContextInvalid, result.Verdict.Reason);
        Assert.Null(HookSerializer.Serialize(result.Record)["decided_by"]);
        Assert.Null(result.Record.EnforcedIdentity);
        Assert.Equal(expectedCalls, calls);
    }

    [Fact]
    public async Task LoneSurrogatesInRawRequestsResponsesAndResolutionsFailClosed()
    {
        var calls = 0;
        var rawRequest = HookSerializer.Serialize(PreToolCall());
        rawRequest["timestamp"] = "2026-01-01T00:00:00Z\uD800";
        rawRequest["trace"] = new JsonObject { ["trace_id"] = "t-\uD800", ["span_id"] = "s-\uD800" };
        var requestEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => { calls++; return Task.FromResult<HookOutcome>(Allow()); })
            .Build();

        var badRequest = await requestEmitter.EmitAsync(rawRequest);
        Assert.False(badRequest.Proceeds);
        Assert.Equal(HostErrors.ContextInvalid, badRequest.Verdict.Reason);
        Assert.Null(badRequest.Record.Timestamp);
        Assert.Null(badRequest.Record.Trace);
        Assert.Null(badRequest.Record.InputIdentity);
        Assert.Equal(0, calls);

        var badMessage = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject { ["decision"] = "deny", ["reason"] = "r", ["message"] = "bad-\uD800" },
            }))
            .Build();
        var deniedResponse = await badMessage.EmitAsync(PreToolCall());
        Assert.False(deniedResponse.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, deniedResponse.Verdict.Reason);

        var badWarningUnderContinue = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject
                {
                    ["decision"] = "allow",
                    ["warnings"] = new JsonArray(new JsonObject { ["reason"] = "w", ["message"] = "warn-\uD800" }),
                },
            }), Continue)
            .OnControlFailure(_ => { })
            .Build();
        var continuedResponse = await badWarningUnderContinue.EmitAsync(PreToolCall());
        Assert.True(continuedResponse.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, continuedResponse.Record.Verdicts![0].SubstitutedFor!.Value.ToWire());

        var badResolutionEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(LiftableDeny()))
            .WithApprovalResolver(new Resolver(request => new JsonObject
            {
                ["context_identity"] = request["context_identity"]!.DeepClone(),
                ["outcome"] = "approve",
                ["verdict"] = new JsonObject { ["decision"] = "allow", ["message"] = "ok-\uD800" },
            }))
            .Build();
        var badResolution = await badResolutionEmitter.EmitAsync(PreToolCall());
        Assert.False(badResolution.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, badResolution.Verdict.Reason);
    }

    [Fact]
    public async Task NullRedactorFailsClosedAndExplicitNullTransformValueIsPreserved()
    {
        var resolverCalled = false;
        var redactorEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(LiftableDeny()))
            .WithApprovalRedactor(_ => null!)
            .WithApprovalResolver(new Resolver(_ => { resolverCalled = true; return new JsonObject(); }))
            .Build();
        var redactorResult = await redactorEmitter.EmitAsync(PreToolCall());
        Assert.False(redactorResult.Proceeds);
        Assert.Equal(HostErrors.ApprovalResolverFailed, redactorResult.Verdict.Reason);
        Assert.False(resolverCalled);

        var postTool = JsonNode.Parse(File.ReadAllText(Example("AgentContext/post-tool-call.json")))!.AsObject();
        var transformEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(new JsonObject
            {
                ["verdict"] = new JsonObject
                {
                    ["decision"] = "transform",
                    ["transform"] = new JsonObject { ["value"] = null },
                },
            }))
            .Build();
        var transformResult = await transformEmitter.EmitAsync(postTool);
        Assert.True(transformResult.Proceeds);
        Assert.True(transformResult.Request["tool_result"]!.AsObject().ContainsKey("value"));
        Assert.Null(transformResult.Request["tool_result"]!["value"]);
    }

    [Fact]
    public async Task RawWireEnvelopePreservesRemovedAgentMetadataAndRejectsNonObjectTrace()
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(Allow()))
            .Build();

        var legacyAgent = HookSerializer.Serialize(PreToolCall());
        legacyAgent["agent"] = new JsonObject { ["version"] = 1 };
        var emitted = await emitter.EmitAsync(legacyAgent);
        Assert.True(emitted.Proceeds);
        Assert.Equal(1, emitted.Request["agent"]!["version"]!.GetValue<int>());

        var badTrace = HookSerializer.Serialize(PreToolCall());
        badTrace["trace"] = "not-an-object";
        var untraced = await emitter.EmitAsync(badTrace);
        Assert.False(untraced.Proceeds);
        Assert.Equal(HostErrors.ContextInvalid, untraced.Verdict.Reason);
        Assert.Null(untraced.Record.Trace);
    }

    [Fact]
    public async Task TypedDispatchPreservesRfc3339TimestampOutsideDateTimeOffsetOffsetRange()
    {
        var calls = 0;
        var expectedInstant = DateTimeOffset.Parse("2025-12-31T00:01:00Z");
        var emitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((request, _) =>
            {
                calls++;
                Assert.Equal(expectedInstant, request.Timestamp);
                return Task.FromResult(new PreToolHookResponse { Verdict = new AllowVerdict() });
            })
            .Build();
        var raw = HookSerializer.Serialize(PreToolCall());
        raw["timestamp"] = "2026-01-01T00:00:00+23:59";

        var result = await emitter.EmitAsync(raw);

        Assert.True(result.Proceeds);
        Assert.Equal(1, calls);
        Assert.Equal(expectedInstant, result.Record.Timestamp);
        Assert.Equal("2025-12-31T00:01:00Z", HookSerializer.Serialize(result.Record)["timestamp"]!.GetValue<string>());
    }

    [Fact]
    public async Task TypedDispatchPreservesRepresentableTimestampOffset()
    {
        var expectedTimestamp = DateTimeOffset.Parse("2026-01-01T00:00:00+05:30");
        var emitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((request, _) =>
            {
                Assert.Equal(expectedTimestamp, request.Timestamp);
                Assert.Equal(expectedTimestamp.Offset, request.Timestamp.Offset);
                return Task.FromResult(new PreToolHookResponse { Verdict = new AllowVerdict() });
            })
            .Build();
        var raw = HookSerializer.Serialize(PreToolCall());
        raw["timestamp"] = "2026-01-01T00:00:00+05:30";

        var result = await emitter.EmitAsync(raw);

        Assert.True(result.Proceeds);
        Assert.Equal("+05:30", result.Record.Timestamp!.Value.ToString("zzz"));
        Assert.Equal("2026-01-01T00:00:00+05:30", HookSerializer.Serialize(result.Record)["timestamp"]!.GetValue<string>());
    }

    [Fact]
    public async Task TypedDispatchRejectsTimestampOutsideRepresentableDateRange()
    {
        var calls = 0;
        var emitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((_, _) =>
            {
                calls++;
                return Task.FromResult(new PreToolHookResponse { Verdict = new AllowVerdict() });
            })
            .Build();
        var raw = HookSerializer.Serialize(PreToolCall());
        raw["timestamp"] = "0001-01-01T00:00:00+23:59";

        var result = await emitter.EmitAsync(raw);

        Assert.False(result.Proceeds);
        Assert.Equal(0, calls);
        Assert.Equal(HostErrors.ContextInvalid, result.Verdict.Reason);
        Assert.Null(result.Record.Timestamp);
        Assert.False(HookSerializer.Serialize(result.Record).ContainsKey("timestamp"));
    }

    [Theory]
    [InlineData("post-model-call-with-usage", "usage", "prompt_tokens", "9223372036854775808", true)]
    [InlineData("post-model-call-with-usage", "usage", "prompt_tokens", "9223372036854775808", false)]
    [InlineData("post-model-call-with-usage", "usage", "prompt_tokens", "1.0", true)]
    [InlineData("post-model-call-with-usage", "usage", "prompt_tokens", "1.0", false)]
    [InlineData("agent-shutdown", "summary", "tool_calls", "9223372036854775808", true)]
    [InlineData("agent-shutdown", "summary", "errors", "1.0", false)]
    public async Task RawWireIntegerOverflowOrFractionalCounterFailsClosedWithoutThrowing(
        string example, string container, string counter, string number, bool useDefaultIdentity)
    {
        var calls = 0;
        var records = new List<InterceptionRecord>();
        var builder = HookEmitter.CreateBuilder()
            .Use((_, _) => { calls++; return Task.FromResult<HookOutcome>(Allow()); })
            .WithRecordSink(records.Add);
        if (!useDefaultIdentity)
            builder.WithIdentityProvider(null);
        var emitter = builder.Build();

        var raw = JsonNode.Parse(File.ReadAllText(Example($"AgentContext/{example}.json")))!.AsObject();
        raw[container]![counter] = JsonNode.Parse(number);
        var result = await emitter.EmitAsync(raw);

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.ContextInvalid, result.Verdict.Reason);
        Assert.Equal(0, calls);
        var record = Assert.Single(records);
        Assert.Same(result.Record, record);
        Assert.Null(record.InputIdentity);
    }

    [Theory]
    [InlineData("post-model-call", "summary", "errors")]
    [InlineData("agent-shutdown", "usage", "prompt_tokens")]
    [InlineData("input", "summary", "tool_calls")]
    public async Task RawRequestsIgnoreCountersFromOtherPoints(string example, string container, string counter)
    {
        var calls = 0;
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => { calls++; return Task.FromResult<HookOutcome>(Allow()); })
            .Build();
        var raw = JsonNode.Parse(File.ReadAllText(Example($"AgentContext/{example}.json")))!.AsObject();
        raw[container] = new JsonObject { [counter] = new JsonArray("adapter-note") };

        var result = await emitter.EmitAsync(raw);

        Assert.True(result.Proceeds, result.Verdict.Message);
        Assert.Equal(1, calls);
        Assert.Equal(VerdictDecision.Allow, result.Verdict.Decision);
    }

    [Fact]
    public async Task HookOutcomeFromJsonStrictlyParsesAndSupportsContinueOnInvalidJson()
    {
        Assert.Throws<ArgumentNullException>(() => HookOutcome.FromJson(null!));

        var okEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult(HookOutcome.FromJson("""{"verdict":{"decision":"allow","result_labels":["checked"]}}""")))
            .Build();
        var ok = await okEmitter.EmitAsync(PreToolCall());
        Assert.True(ok.Proceeds);
        Assert.Equal(VerdictDecision.Allow, ok.Verdict.Decision);
        Assert.Equal(["checked"], ok.Verdict.ResultLabels);

        var denyEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult(HookOutcome.FromJson("""{"verdict":{"decision":"deny","reason":"http_denied","message":"Blocked remotely"}}""")))
            .Build();
        var denied = await denyEmitter.EmitAsync(PreToolCall());
        Assert.False(denied.Proceeds);
        Assert.Equal(VerdictDecision.Deny, denied.Verdict.Decision);
        Assert.Equal("http_denied", denied.Verdict.Reason);
        Assert.Equal("Blocked remotely", denied.Verdict.Message);

        var duplicateKey = """{"verdict":{"decision":"allow","decision":"deny"}}""";
        var strictEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult(HookOutcome.FromJson(duplicateKey)))
            .Build();
        var rejected = await strictEmitter.EmitAsync(PreToolCall());
        Assert.False(rejected.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, rejected.Verdict.Reason);

        var continueEmitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult(HookOutcome.FromJson(duplicateKey)), Continue)
            .OnControlFailure(_ => { })
            .Build();
        var continued = await continueEmitter.EmitAsync(PreToolCall());
        Assert.True(continued.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, continued.Record.Verdicts![0].SubstitutedFor!.Value.ToWire());

        var arrayRoot = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult(HookOutcome.FromJson("[1,2,3]")))
            .Build();
        var nonObject = await arrayRoot.EmitAsync(PreToolCall());
        Assert.False(nonObject.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, nonObject.Verdict.Reason);
    }

    [Fact]
    public async Task RequestProblemReportsActionablePayloadFreeSchemaDetails()
    {
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => Task.FromResult<HookOutcome>(Allow()))
            .Build();

        var postModel = new JsonObject
        {
            ["spec"] = HookEmitter.SpecVersion,
            ["interception_point"] = "post_model_call",
            ["timestamp"] = "2026-01-01T00:00:00Z",
            ["model"] = new JsonObject { ["id"] = "gpt-5" },
            ["response"] = new JsonObject { ["content"] = "hi" },
        };
        var missingFields = await emitter.EmitAsync(postModel);
        Assert.False(missingFields.Proceeds);
        Assert.Equal(HostErrors.ContextInvalid, missingFields.Verdict.Reason);
        Assert.Contains("$.response:", missingFields.Verdict.Message);
        Assert.Contains("tool_calls", missingFields.Verdict.Message);
        Assert.Contains("finish_reason", missingFields.Verdict.Message);

        var badFormatAndNumber = HookSerializer.Serialize(PreToolCall());
        badFormatAndNumber["timestamp"] = "secret-token-value";
        var badTimestamp = await emitter.EmitAsync(badFormatAndNumber);
        Assert.False(badTimestamp.Proceeds);
        Assert.Contains("$.timestamp:", badTimestamp.Verdict.Message);
        Assert.DoesNotContain("secret-token-value", badTimestamp.Verdict.Message);

        var negativeDuration = new JsonObject
        {
            ["spec"] = HookEmitter.SpecVersion,
            ["interception_point"] = "post_tool_call",
            ["timestamp"] = "2026-01-01T00:00:00Z",
            ["tool_call"] = new JsonObject { ["id"] = "tc", ["name"] = "t", ["args"] = new JsonObject() },
            ["tool_result"] = new JsonObject { ["value"] = null, ["is_error"] = false, ["duration_ms"] = -42 },
        };
        var badDuration = await emitter.EmitAsync(negativeDuration);
        Assert.False(badDuration.Proceeds);
        Assert.Contains("$.tool_result.duration_ms:", badDuration.Verdict.Message);
        Assert.DoesNotContain("-42", badDuration.Verdict.Message);

        var wrongType = HookSerializer.Serialize(PreToolCall());
        wrongType["tool_call"]!.AsObject()["id"] = new JsonArray("secret-token");
        var badId = await emitter.EmitAsync(wrongType);
        Assert.False(badId.Proceeds);
        Assert.Contains("$.tool_call", badId.Verdict.Message);
        Assert.DoesNotContain("secret-token", badId.Verdict.Message);

        var extraKey = HookSerializer.Serialize(PreToolCall());
        extraKey["tool_call"]!.AsObject()["ctk_unknown"] = "x";
        Assert.True((await emitter.EmitAsync(extraKey)).Proceeds);
    }

    [Theory]
    [InlineData("agent-startup", InterceptionPoint.AgentStartup)]
    [InlineData("input", InterceptionPoint.Input)]
    [InlineData("pre-model-call", InterceptionPoint.PreModelCall)]
    [InlineData("post-model-call", InterceptionPoint.PostModelCall)]
    [InlineData("pre-tool-call", InterceptionPoint.PreToolCall)]
    [InlineData("post-tool-call", InterceptionPoint.PostToolCall)]
    [InlineData("output", InterceptionPoint.Output)]
    [InlineData("agent-shutdown", InterceptionPoint.AgentShutdown)]
    public void HookCallTryGetTargetResolvesAllEightPoints(string example, InterceptionPoint point)
    {
        var request = JsonNode.Parse(File.ReadAllText(Example($"AgentContext/{example}.json")))!.AsObject();
        var call = new HookCall(point, request, TimeSpan.FromSeconds(5));

        Assert.True(call.TryGetTarget(out var target));
        Assert.NotNull(target);
    }

    [Fact]
    public void HookCallTryGetTargetDistinguishesExplicitNullFromMissing()
    {
        var withNull = new JsonObject { ["tool_result"] = new JsonObject { ["value"] = null } };
        var nullCall = new HookCall(InterceptionPoint.PostToolCall, withNull, TimeSpan.FromSeconds(5));
        Assert.True(nullCall.TryGetTarget(out var nullTarget));
        Assert.Null(nullTarget);

        var missing = new JsonObject { ["tool_result"] = new JsonObject() };
        var missingCall = new HookCall(InterceptionPoint.PostToolCall, missing, TimeSpan.FromSeconds(5));
        Assert.False(missingCall.TryGetTarget(out _));
    }

    [Fact]
    public async Task WrongSpecEditionFailsClosedBeforeDispatch()
    {
        Assert.Equal($"agent-hooks/{TestBundle.Name}", HookEmitter.SpecVersion);
        var calls = 0;
        var emitter = HookEmitter.CreateBuilder()
            .Use((_, _) => { calls++; return Task.FromResult<HookOutcome>(Allow()); })
            .Build();

        foreach (var wrongSpec in new[] { "agent-hooks/0.1", TestBundle.AlternateSpecVersion })
        {
            var raw = HookSerializer.Serialize(PreToolCall());
            raw["spec"] = wrongSpec;

            var result = await emitter.EmitAsync(raw);

            Assert.False(result.Proceeds);
            Assert.Equal(VerdictDecision.Deny, result.Verdict.Decision);
            Assert.Equal(HostErrors.ContextInvalid, result.Verdict.Reason);
            Assert.Contains("$.spec:", result.Verdict.Message);
            Assert.Null(result.Record.InputIdentity);
            Assert.Null(result.Record.EnforcedIdentity);
            Assert.Null(result.Record.DecidedBy.Value);
        }

        Assert.Equal(0, calls);
    }

    internal static PreToolCallRequest PreToolCall() =>
        HookSerializer.Deserialize<PreToolCallRequest>(JsonNode.Parse(File.ReadAllText(Example("AgentContext/pre-tool-call.json"))));

    internal static string Example(string path) =>
        Path.Combine(TestBundle.SpecExamplesDirectory(), path);

    private static JsonObject Allow() => new() { ["verdict"] = new JsonObject { ["decision"] = "allow" } };

    private static JsonObject LiftableDeny() => new()
    {
        ["verdict"] = new JsonObject { ["decision"] = "deny", ["reason"] = "needs_review", ["approval"] = new JsonObject() },
    };

    private sealed class Resolver(Func<JsonObject, JsonObject> resolve) : IRawApprovalResolver
    {
        public Task<JsonObject> ResolveAsync(JsonObject request, CancellationToken cancellationToken) => Task.FromResult(resolve(request));
    }
}
