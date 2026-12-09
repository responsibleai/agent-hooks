// Copyright (c) Microsoft. All rights reserved.


namespace ResponsibleAI.AgentHooks;

public sealed partial class HookEmitterBuilder
{
    /// <summary>
    /// Registers a hook object at each generated per-point interface it implements (for example,
    /// <see cref="IPreToolCallHook" /> or <see cref="IInterceptor" />), in specification order.
    /// </summary>
    /// <param name="hook">An object implementing one or more generated per-point hook interfaces.</param>
    /// <param name="options">Optional per-binding settings applied to every point registered from <paramref name="hook" />.</param>
    /// <returns>This builder instance for fluent chaining.</returns>
    /// <exception cref="ArgumentNullException"><paramref name="hook" /> is <see langword="null" />.</exception>
    /// <exception cref="ArgumentException">
    /// <paramref name="hook" /> implements no per-point hook interface, or <see cref="BindingOptions.Name" /> is
    /// empty or exceeds 128 UTF-8 bytes.
    /// </exception>
    /// <exception cref="ArgumentOutOfRangeException"><see cref="BindingOptions.Timeout" /> is neither positive nor <see cref="Timeout.InfiniteTimeSpan" />.</exception>
    /// <remarks>
    /// One typed binding is added per implemented interface in specification order:
    /// <see cref="InterceptionPoint.AgentStartup" />, <see cref="InterceptionPoint.Input" />,
    /// <see cref="InterceptionPoint.PreModelCall" />, <see cref="InterceptionPoint.PostModelCall" />,
    /// <see cref="InterceptionPoint.PreToolCall" />, <see cref="InterceptionPoint.PostToolCall" />,
    /// <see cref="InterceptionPoint.Output" />, and <see cref="InterceptionPoint.AgentShutdown" />.
    /// </remarks>
    public HookEmitterBuilder AddHook(object hook, BindingOptions? options = null)
    {
        ArgumentNullException.ThrowIfNull(hook);
        if (hook is not (IAgentStartupHook or IInputHook or IPreModelCallHook or IPostModelCallHook
            or IPreToolCallHook or IPostToolCallHook or IOutputHook or IAgentShutdownHook))
            throw new ArgumentException("The hook must implement at least one per-point hook interface.", nameof(hook));

        if (hook is IAgentStartupHook startup) OnAgentStartup(startup.OnAgentStartupAsync, options);
        if (hook is IInputHook input) OnInput(input.OnInputAsync, options);
        if (hook is IPreModelCallHook preModel) OnPreModelCall(preModel.OnPreModelCallAsync, options);
        if (hook is IPostModelCallHook postModel) OnPostModelCall(postModel.OnPostModelCallAsync, options);
        if (hook is IPreToolCallHook preTool) OnPreToolCall(preTool.OnPreToolCallAsync, options);
        if (hook is IPostToolCallHook postTool) OnPostToolCall(postTool.OnPostToolCallAsync, options);
        if (hook is IOutputHook output) OnOutput(output.OnOutputAsync, options);
        if (hook is IAgentShutdownHook shutdown) OnAgentShutdown(shutdown.OnAgentShutdownAsync, options);
        return this;
    }

    internal static IReadOnlyList<InterceptionPoint> ImplementedPoints(object hook)
    {
        var points = new List<InterceptionPoint>(8);
        if (hook is IAgentStartupHook) points.Add(InterceptionPoint.AgentStartup);
        if (hook is IInputHook) points.Add(InterceptionPoint.Input);
        if (hook is IPreModelCallHook) points.Add(InterceptionPoint.PreModelCall);
        if (hook is IPostModelCallHook) points.Add(InterceptionPoint.PostModelCall);
        if (hook is IPreToolCallHook) points.Add(InterceptionPoint.PreToolCall);
        if (hook is IPostToolCallHook) points.Add(InterceptionPoint.PostToolCall);
        if (hook is IOutputHook) points.Add(InterceptionPoint.Output);
        if (hook is IAgentShutdownHook) points.Add(InterceptionPoint.AgentShutdown);
        return points;
    }

    internal static IHookInterceptor WrapTypedHook(object hook) => new TypedHookInterceptor(hook);

    private sealed class TypedHookInterceptor(object hook) : IHookInterceptor
    {
        public async Task<HookOutcome> InterceptAsync(HookCall call, CancellationToken cancellationToken) => call.Point switch
        {
            InterceptionPoint.AgentStartup when hook is IAgentStartupHook h =>
                HookSerializer.Serialize(await h.OnAgentStartupAsync(HookSerializer.Deserialize<AgentStartupRequest>(call.Request), cancellationToken)),
            InterceptionPoint.Input when hook is IInputHook h =>
                HookSerializer.Serialize(await h.OnInputAsync(HookSerializer.Deserialize<AgentInputRequest>(call.Request), cancellationToken)),
            InterceptionPoint.PreModelCall when hook is IPreModelCallHook h =>
                HookSerializer.Serialize(await h.OnPreModelCallAsync(HookSerializer.Deserialize<PreModelCallRequest>(call.Request), cancellationToken)),
            InterceptionPoint.PostModelCall when hook is IPostModelCallHook h =>
                HookSerializer.Serialize(await h.OnPostModelCallAsync(HookSerializer.Deserialize<PostModelCallRequest>(call.Request), cancellationToken)),
            InterceptionPoint.PreToolCall when hook is IPreToolCallHook h =>
                HookSerializer.Serialize(await h.OnPreToolCallAsync(HookSerializer.Deserialize<PreToolCallRequest>(call.Request), cancellationToken)),
            InterceptionPoint.PostToolCall when hook is IPostToolCallHook h =>
                HookSerializer.Serialize(await h.OnPostToolCallAsync(HookSerializer.Deserialize<PostToolCallRequest>(call.Request), cancellationToken)),
            InterceptionPoint.Output when hook is IOutputHook h =>
                HookSerializer.Serialize(await h.OnOutputAsync(HookSerializer.Deserialize<AgentOutputRequest>(call.Request), cancellationToken)),
            InterceptionPoint.AgentShutdown when hook is IAgentShutdownHook h =>
                HookSerializer.Serialize(await h.OnAgentShutdownAsync(HookSerializer.Deserialize<AgentShutdownRequest>(call.Request), cancellationToken)),
            _ => throw new InvalidOperationException($"Hook does not implement an interface for {call.Point}."),
        };
    }
}
