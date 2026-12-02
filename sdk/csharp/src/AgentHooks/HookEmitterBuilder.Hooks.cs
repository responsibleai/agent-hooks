// Copyright (c) Microsoft. All rights reserved.

using Draft = AgentHooks.Contracts.Draft;

namespace AgentHooks;

public sealed partial class HookEmitterBuilder
{
    /// <summary>
    /// Registers a hook object at each generated per-point interface it implements (for example,
    /// <see cref="Draft.IPreToolCallHook" /> or <see cref="Draft.IInterceptor" />), in specification order.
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
    /// <see cref="Draft.InterceptionPoint.AgentStartup" />, <see cref="Draft.InterceptionPoint.Input" />,
    /// <see cref="Draft.InterceptionPoint.PreModelCall" />, <see cref="Draft.InterceptionPoint.PostModelCall" />,
    /// <see cref="Draft.InterceptionPoint.PreToolCall" />, <see cref="Draft.InterceptionPoint.PostToolCall" />,
    /// <see cref="Draft.InterceptionPoint.Output" />, and <see cref="Draft.InterceptionPoint.AgentShutdown" />.
    /// </remarks>
    public HookEmitterBuilder AddHook(Draft.IHook hook, BindingOptions? options = null)
    {
        ArgumentNullException.ThrowIfNull(hook);
        if (hook is not (Draft.IAgentStartupHook or Draft.IInputHook or Draft.IPreModelCallHook or Draft.IPostModelCallHook
            or Draft.IPreToolCallHook or Draft.IPostToolCallHook or Draft.IOutputHook or Draft.IAgentShutdownHook))
            throw new ArgumentException("The hook must implement at least one per-point hook interface.", nameof(hook));

        if (hook is Draft.IAgentStartupHook startup) OnAgentStartup(startup.OnAgentStartupAsync, options);
        if (hook is Draft.IInputHook input) OnInput(input.OnInputAsync, options);
        if (hook is Draft.IPreModelCallHook preModel) OnPreModelCall(preModel.OnPreModelCallAsync, options);
        if (hook is Draft.IPostModelCallHook postModel) OnPostModelCall(postModel.OnPostModelCallAsync, options);
        if (hook is Draft.IPreToolCallHook preTool) OnPreToolCall(preTool.OnPreToolCallAsync, options);
        if (hook is Draft.IPostToolCallHook postTool) OnPostToolCall(postTool.OnPostToolCallAsync, options);
        if (hook is Draft.IOutputHook output) OnOutput(output.OnOutputAsync, options);
        if (hook is Draft.IAgentShutdownHook shutdown) OnAgentShutdown(shutdown.OnAgentShutdownAsync, options);
        return this;
    }

    internal static IReadOnlyList<Draft.InterceptionPoint> ImplementedPoints(Draft.IHook hook)
    {
        var points = new List<Draft.InterceptionPoint>(8);
        if (hook is Draft.IAgentStartupHook) points.Add(Draft.InterceptionPoint.AgentStartup);
        if (hook is Draft.IInputHook) points.Add(Draft.InterceptionPoint.Input);
        if (hook is Draft.IPreModelCallHook) points.Add(Draft.InterceptionPoint.PreModelCall);
        if (hook is Draft.IPostModelCallHook) points.Add(Draft.InterceptionPoint.PostModelCall);
        if (hook is Draft.IPreToolCallHook) points.Add(Draft.InterceptionPoint.PreToolCall);
        if (hook is Draft.IPostToolCallHook) points.Add(Draft.InterceptionPoint.PostToolCall);
        if (hook is Draft.IOutputHook) points.Add(Draft.InterceptionPoint.Output);
        if (hook is Draft.IAgentShutdownHook) points.Add(Draft.InterceptionPoint.AgentShutdown);
        return points;
    }

    internal static IHookInterceptor WrapTypedHook(Draft.IHook hook) => new TypedHookInterceptor(hook);

    private sealed class TypedHookInterceptor(Draft.IHook hook) : IHookInterceptor
    {
        public async Task<HookOutcome> InterceptAsync(HookCall call, CancellationToken cancellationToken) => call.Point switch
        {
            Draft.InterceptionPoint.AgentStartup when hook is Draft.IAgentStartupHook h =>
                ContractSerializer.Serialize(await h.OnAgentStartupAsync(ContractSerializer.Deserialize<Draft.AgentStartupRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            Draft.InterceptionPoint.Input when hook is Draft.IInputHook h =>
                ContractSerializer.Serialize(await h.OnInputAsync(ContractSerializer.Deserialize<Draft.InputRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            Draft.InterceptionPoint.PreModelCall when hook is Draft.IPreModelCallHook h =>
                ContractSerializer.Serialize(await h.OnPreModelCallAsync(ContractSerializer.Deserialize<Draft.PreModelCallRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            Draft.InterceptionPoint.PostModelCall when hook is Draft.IPostModelCallHook h =>
                ContractSerializer.Serialize(await h.OnPostModelCallAsync(ContractSerializer.Deserialize<Draft.PostModelCallRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            Draft.InterceptionPoint.PreToolCall when hook is Draft.IPreToolCallHook h =>
                ContractSerializer.Serialize(await h.OnPreToolCallAsync(ContractSerializer.Deserialize<Draft.PreToolCallRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            Draft.InterceptionPoint.PostToolCall when hook is Draft.IPostToolCallHook h =>
                ContractSerializer.Serialize(await h.OnPostToolCallAsync(ContractSerializer.Deserialize<Draft.PostToolCallRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            Draft.InterceptionPoint.Output when hook is Draft.IOutputHook h =>
                ContractSerializer.Serialize(await h.OnOutputAsync(ContractSerializer.Deserialize<Draft.OutputRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            Draft.InterceptionPoint.AgentShutdown when hook is Draft.IAgentShutdownHook h =>
                ContractSerializer.Serialize(await h.OnAgentShutdownAsync(ContractSerializer.Deserialize<Draft.AgentShutdownRequest>(call.Request), cancellationToken).ConfigureAwait(false)),
            _ => throw new InvalidOperationException($"Hook does not implement an interface for {call.Point}."),
        };
    }
}
