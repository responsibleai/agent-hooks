// Copyright (c) Microsoft. All rights reserved.

using System.Text.Json;
using System.Text.Json.Nodes;
using Xunit;

namespace ResponsibleAI.AgentHooks;

[Trait("Category", "contract")]
public sealed class HookAuthorTests
{
    [Theory]
    [InlineData("agent-startup", InterceptionPoint.AgentStartup)]
    [InlineData("input", InterceptionPoint.Input)]
    [InlineData("pre-model-call", InterceptionPoint.PreModelCall)]
    [InlineData("post-model-call", InterceptionPoint.PostModelCall)]
    [InlineData("pre-tool-call", InterceptionPoint.PreToolCall)]
    [InlineData("post-tool-call", InterceptionPoint.PostToolCall)]
    [InlineData("output", InterceptionPoint.Output)]
    [InlineData("agent-shutdown", InterceptionPoint.AgentShutdown)]
    public async Task AddHookDispatchesOnlyTheMatchingInterface(string example, InterceptionPoint point)
    {
        var hook = new PolicyHook();
        var emitter = HookEmitter.CreateBuilder()
            .AddHook(hook, new BindingOptions { Name = "policy" })
            .Build();

        var result = await emitter.EmitAsync(Request(example));

        Assert.False(result.Proceeds);
        Assert.Equal("policy_blocked", result.Verdict.Reason);
        Assert.Equal("policy_blocked", result.Verdict.Raw.GetProperty("reason").GetString());
        Assert.Equal(point, Assert.Single(hook.Calls));
        var slot = Assert.Single(result.Record.Verdicts!);
        Assert.Equal("policy", slot.Name);
    }

    [Theory]
    [InlineData("agent-startup", null)]
    [InlineData("input", "input")]
    [InlineData("pre-model-call", "messages")]
    [InlineData("post-model-call", "response")]
    [InlineData("pre-tool-call", "args")]
    [InlineData("post-tool-call", "value")]
    [InlineData("output", "output")]
    [InlineData("agent-shutdown", null)]
    public async Task DelegatesEnforceWholeTargetTransforms(string example, string? target)
    {
        var content = JsonSerializer.SerializeToElement("redacted");
        var input = new AgentInput { Content = content, Role = AgentInputRole.User };
        ModelMessage[] messages = [new() { Content = content, Role = "user" }];
        var response = new ModelResponse { Content = content, ToolCalls = [], FinishReason = "stop" };
        var args = new JsonObject { ["query"] = "redacted" };
        var output = new AgentOutput { Content = content };
        var builder = HookEmitter.CreateBuilder();
        var named = new BindingOptions { Name = "rewrite" };
        switch (example)
        {
            case "agent-startup":
                builder.OnAgentStartup((_, _) => Task.FromResult(AgentStartupHookResponse.Allow()), named);
                break;
            case "input":
                builder.OnInput((_, _) => Task.FromResult(InputHookResponse.TransformInput(input)), named);
                break;
            case "pre-model-call":
                builder.OnPreModelCall((_, _) => Task.FromResult(PreModelHookResponse.TransformMessages(messages)), named);
                break;
            case "post-model-call":
                builder.OnPostModelCall((_, _) => Task.FromResult(PostModelHookResponse.TransformResponse(response)), named);
                break;
            case "pre-tool-call":
                builder.OnPreToolCall((_, _) => Task.FromResult(PreToolHookResponse.TransformArgs(args)), named);
                break;
            case "post-tool-call":
                builder.OnPostToolCall((_, _) => Task.FromResult(PostToolHookResponse.TransformValue(content)), named);
                break;
            case "output":
                builder.OnOutput((_, _) => Task.FromResult(OutputHookResponse.TransformOutput(output)), named);
                break;
            case "agent-shutdown":
                builder.OnAgentShutdown((_, _) => Task.FromResult(AgentShutdownHookResponse.Allow()), named);
                break;
        }

        var request = Request(example);
        var original = request.DeepClone();
        var result = await builder.Build().EmitAsync(request);

        Assert.True(result.Proceeds);
        Assert.True(JsonNode.DeepEquals(original, request));
        Assert.Equal("rewrite", Assert.Single(result.Record.Verdicts!).Name);
        Assert.Equal(target is null ? VerdictDecision.Allow : VerdictDecision.Transform, result.Record.Verdict.Decision);
        Assert.Null(HookSerializer.Serialize(result.Record)["verdict"]!["transform"]);
        if (target is not null)
        {
            var actual = target switch
            {
                "args" => result.Request["tool_call"]!["args"],
                "value" => result.Request["tool_result"]!["value"],
                _ => result.Request[target],
            };
            var expected = target switch
            {
                "input" => JsonSerializer.SerializeToNode(input),
                "messages" => JsonSerializer.SerializeToNode(messages),
                "response" => JsonSerializer.SerializeToNode(response),
                "args" => JsonSerializer.SerializeToNode(args),
                "output" => JsonSerializer.SerializeToNode(output),
                _ => JsonSerializer.SerializeToNode(content),
            };
            Assert.True(JsonNode.DeepEquals(expected, actual), actual?.ToJsonString());
            Assert.NotEqual(result.Record.InputIdentity, result.Record.EnforcedIdentity);
        }
    }

    [Fact]
    public async Task ToolOnlyHookDoesNotBindOtherPointsAndKeepsFailureOptions()
    {
        var notices = new List<ControlFailureNotice>();
        var emitter = HookEmitter.CreateBuilder()
            .AddHook(new FailingToolHook(), new BindingOptions
            {
                Name = "tool-policy",
                OnError = OnError.Continue,
                Timeout = TimeSpan.FromMilliseconds(20),
            })
            .OnControlFailure(notices.Add)
            .Build();

        var pre = await emitter.EmitAsync(Request("pre-tool-call"));
        var post = await emitter.EmitAsync(Request("post-tool-call"));
        var input = await emitter.EmitAsync(Request("input"));

        Assert.True(pre.Proceeds);
        Assert.True(post.Proceeds);
        Assert.Equal([HostErrors.InterceptorTimeout, HostErrors.InterceptorFailed], notices.Select(n => n.Reason));
        Assert.All(notices, notice => Assert.Equal("tool-policy", notice.Binding));
        Assert.False(input.Proceeds);
        Assert.Equal(HostErrors.NoInterceptor, input.Verdict.Reason);
    }

    [Fact]
    public async Task UnknownInputRoleReachesTypedHookWhoseDenyIsHonoredUnderContinue()
    {
        AgentInputRole? seen = null;
        var notices = new List<ControlFailureNotice>();
        var emitter = HookEmitter.CreateBuilder()
            .OnInput((request, _) =>
            {
                seen = request.Input.Role;
                return Task.FromResult(InputHookResponse.Deny("policy_blocked"));
            }, new BindingOptions { Name = "guard", OnError = OnError.Continue })
            .OnControlFailure(notices.Add)
            .Build();
        var request = Request("input");
        request["input"]!["role"] = "tool_relay";

        var result = await emitter.EmitAsync(request);

        Assert.Equal("tool_relay", seen?.Value);
        Assert.False(seen?.IsKnown);
        Assert.False(result.Proceeds);
        Assert.Equal("policy_blocked", result.Verdict.Reason);
        Assert.Empty(notices);
        Assert.Null(Assert.Single(result.Record.Verdicts!).SubstitutedFor);
    }

    [Fact]
    public async Task UnknownSummaryReasonReachesTypedShutdownHookAndRoundTrips()
    {
        JsonObject? reserialized = null;
        var emitter = HookEmitter.CreateBuilder()
            .OnAgentShutdown((request, _) =>
            {
                reserialized = HookSerializer.Serialize(request);
                return Task.FromResult(AgentShutdownHookResponse.Allow());
            })
            .Build();
        var request = Request("agent-shutdown");
        request["summary"]!["reason"] = "budget_exhausted";

        var result = await emitter.EmitAsync(request);

        Assert.True(result.Proceeds);
        Assert.Equal("budget_exhausted", reserialized?["summary"]?["reason"]?.GetValue<string>());
        var summary = HookSerializer.Deserialize<AgentShutdownSummary>(reserialized!["summary"]);
        Assert.Equal(new SummaryReason("budget_exhausted"), summary.Reason);
        Assert.NotEqual(SummaryReason.Completed, summary.Reason);
        Assert.Throws<JsonException>(() => HookSerializer.Deserialize<AgentShutdownSummary>(JsonNode.Parse("""{"reason":7}""")));
    }

    [Fact]
    public async Task DelegateReceivesACancellableToken()
    {
        CancellationToken seen = default;
        var notices = new List<ControlFailureNotice>();
        var options = new BindingOptions { Name = "guard", OnError = OnError.Continue, Timeout = TimeSpan.FromMilliseconds(20) };
        var emitter = HookEmitter.CreateBuilder()
            .OnPreToolCall(async (_, ct) =>
            {
                seen = ct;
                await Task.Delay(Timeout.Infinite, ct);
                return PreToolHookResponse.Allow();
            }, options)
            .OnControlFailure(notices.Add)
            .Build();

        var result = await emitter.EmitAsync(HookEmitterTests.PreToolCall());

        Assert.True(result.Proceeds);
        Assert.True(seen.IsCancellationRequested);
        Assert.Equal(("guard", HostErrors.InterceptorTimeout), (Assert.Single(notices).Binding, notices[0].Reason));
    }

    [Fact]
    public async Task TransformValuePreservesJsonNullAfterTheSourceDocumentIsDisposed()
    {
        PostToolHookResponse response;
        using (var document = JsonDocument.Parse("null"))
            response = PostToolHookResponse.TransformValue(document.RootElement);
        var emitter = HookEmitter.CreateBuilder()
            .OnPostToolCall((_, _) => Task.FromResult(response))
            .Build();
        var request = HookSerializer.Deserialize<PostToolCallRequest>(Request("post-tool-call"));

        var result = await emitter.EmitAsync(request);

        Assert.True(result.Proceeds);
        Assert.Equal(JsonValueKind.Null, result.Request.ToolResult.Value.ValueKind);
        Assert.Equal(VerdictDecision.Transform, result.Record.Verdict.Decision);
        Assert.Equal(JsonValueKind.Object, request.ToolResult.Value.ValueKind);
    }

    [Fact]
    public async Task InvalidRegistrationThrowsWithoutChangingTheBuilder()
    {
        var builder = HookEmitter.CreateBuilder();
        Assert.Throws<ArgumentNullException>(() => builder.AddHook(null!));
        Assert.Throws<ArgumentException>(() => builder.AddHook(new object()));
        Assert.Throws<ArgumentException>(() => builder.AddHook(new PolicyHook(), new BindingOptions { Name = "" }));
        Assert.Throws<ArgumentOutOfRangeException>(() => builder.AddHook(new PolicyHook(), new BindingOptions { Timeout = TimeSpan.Zero }));
        Assert.Throws<ArgumentNullException>(() => builder.OnPreToolCall(null!));
        Assert.Throws<ArgumentNullException>(() => PreToolHookResponse.Deny(null!));

        var result = await builder.Build().EmitAsync(HookEmitterTests.PreToolCall());
        Assert.Equal(HostErrors.NoInterceptor, result.Verdict.Reason);
    }

    [Fact]
    public async Task FactoryDenyStillUsesTheRuntimeVerdictGate()
    {
        var response = PreToolHookResponse.Deny("policy_blocked");
        response.Extensions = new ExtensionData { ["acme"] = JsonSerializer.SerializeToElement(new string('x', 65536)) };
        var emitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((_, _) => Task.FromResult(response))
            .Build();

        var result = await emitter.EmitAsync(HookEmitterTests.PreToolCall());

        Assert.False(result.Proceeds);
        Assert.Equal(HostErrors.VerdictInvalid, result.Verdict.Reason);
    }

    [Fact]
    public async Task GeneratedEscalateAndApprovalRequestHelpersWorkWithTypedResolver()
    {
        var approvalMeta = new JsonObject { ["scope"] = "egress" };
        var escalated = PreToolHookResponse.Escalate("needs_review", "Check recipient", approvalMeta);
        var deny = Assert.IsType<DenyVerdict>(escalated.Verdict);
        Assert.Equal("needs_review", deny.Reason);
        Assert.Equal("Check recipient", deny.Message);
        Assert.Same(approvalMeta, deny.Approval);

        var defaultApproval = Assert.IsType<DenyVerdict>(InputHookResponse.Escalate("needs_review").Verdict);
        Assert.NotNull(defaultApproval.Approval);
        Assert.Empty(defaultApproval.Approval);
        Assert.Null(typeof(AgentShutdownHookResponse).GetMethod("Escalate"));

        var approvedEmitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((_, _) => Task.FromResult(escalated))
            .WithApprovalResolver(new DecisionResolver(r => r.Approve("ok", "approved by operator")))
            .Build();
        var approved = await approvedEmitter.EmitAsync(HookEmitterTests.PreToolCall());
        Assert.True(approved.Proceeds);
        Assert.Equal(VerdictDecision.Allow, approved.Verdict.Decision);
        Assert.Equal("ok", approved.Verdict.Reason);
        Assert.Equal("approved by operator", approved.Verdict.Message);
        Assert.False(approved.Verdict.IsLiftable);

        var rejectedEmitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((_, _) => Task.FromResult(escalated))
            .WithApprovalResolver(new DecisionResolver(r => r.Reject("denied_by_operator", "Too risky")))
            .Build();
        var rejected = await rejectedEmitter.EmitAsync(HookEmitterTests.PreToolCall());
        Assert.False(rejected.Proceeds);
        Assert.Equal("denied_by_operator", rejected.Verdict.Reason);
        Assert.Equal("Too risky", rejected.Verdict.Message);

        var unresolvedEmitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((_, _) => Task.FromResult(escalated))
            .WithApprovalResolver(new DecisionResolver(r => r.Unresolved()))
            .Build();
        var unresolved = await unresolvedEmitter.EmitAsync(HookEmitterTests.PreToolCall());
        Assert.False(unresolved.Proceeds);
        Assert.Equal(HostErrors.ApprovalUnresolved, unresolved.Verdict.Reason);

        var noResolverEmitter = HookEmitter.CreateBuilder()
            .OnPreToolCall((_, _) => Task.FromResult(escalated))
            .Build();
        var liftable = await noResolverEmitter.EmitAsync(HookEmitterTests.PreToolCall());
        Assert.False(liftable.Proceeds);
        Assert.True(liftable.Verdict.IsLiftable);
    }

    private sealed class DecisionResolver(Func<ApprovalRequest, IApprovalResolution> decide) : IApprovalResolver
    {
        public Task<IApprovalResolution> ResolveAsync(ApprovalRequest request, CancellationToken cancellationToken) =>
            Task.FromResult(decide(request));
    }

    private static JsonObject Request(string example) =>
        JsonNode.Parse(File.ReadAllText(HookEmitterTests.Example($"AgentContext/{example}.json")))!.AsObject();

    private sealed class FailingToolHook : IPreToolCallHook, IPostToolCallHook
    {
        public async Task<PreToolHookResponse> OnPreToolCallAsync(PreToolCallRequest request, CancellationToken cancellationToken)
        {
            await Task.Delay(Timeout.Infinite, cancellationToken);
            return PreToolHookResponse.Allow();
        }

        public Task<PostToolHookResponse> OnPostToolCallAsync(PostToolCallRequest request, CancellationToken cancellationToken) =>
            throw new InvalidOperationException("policy unavailable");
    }

    private sealed class PolicyHook : IInterceptor
    {
        public List<InterceptionPoint> Calls { get; } = [];

        private Task<T> Denied<T>(InterceptionPoint point, T response)
        {
            Calls.Add(point);
            return Task.FromResult(response);
        }

        public Task<AgentStartupHookResponse> OnAgentStartupAsync(AgentStartupRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.AgentStartup, AgentStartupHookResponse.Deny("policy_blocked"));
        public Task<InputHookResponse> OnInputAsync(AgentInputRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.Input, InputHookResponse.Deny("policy_blocked"));
        public Task<PreModelHookResponse> OnPreModelCallAsync(PreModelCallRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.PreModelCall, PreModelHookResponse.Deny("policy_blocked"));
        public Task<PostModelHookResponse> OnPostModelCallAsync(PostModelCallRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.PostModelCall, PostModelHookResponse.Deny("policy_blocked"));
        public Task<PreToolHookResponse> OnPreToolCallAsync(PreToolCallRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.PreToolCall, PreToolHookResponse.Deny("policy_blocked"));
        public Task<PostToolHookResponse> OnPostToolCallAsync(PostToolCallRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.PostToolCall, PostToolHookResponse.Deny("policy_blocked"));
        public Task<OutputHookResponse> OnOutputAsync(AgentOutputRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.Output, OutputHookResponse.Deny("policy_blocked"));
        public Task<AgentShutdownHookResponse> OnAgentShutdownAsync(AgentShutdownRequest request, CancellationToken cancellationToken) =>
            Denied(InterceptionPoint.AgentShutdown, AgentShutdownHookResponse.Deny("policy_blocked"));
    }
}
