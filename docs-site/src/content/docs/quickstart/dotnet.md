---
title: .NET quickstart
---

```sh
dotnet add package ResponsibleAI.AgentHooks --prerelease
```

The package is fully managed (.NET 8) and targets the draft specification.
The examples alias `AgentHooks.Contracts.Draft` as `Draft` to avoid a name
collision between `AgentHooks.Contracts.Draft.JsonObject` and
`System.Text.Json.Nodes.JsonObject`. A minimal host with one control interceptor:

```csharp
using System.Text.Json;
using AgentHooks;
using Draft = AgentHooks.Contracts.Draft;

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) => Task.FromResult(
        call.ToolCall.Name == "send_email"
            ? Draft.PreToolHookResponse.Deny("egress_blocked")
            : Draft.PreToolHookResponse.Allow()),
        new BindingOptions { Name = "egress-guard" })
    .WithRecordSink(record => Console.WriteLine($"{record.InterceptionPoint}: {record.Verdict.Decision}"))
    .Build();

var result = await emitter.EmitAsync(new Draft.PreToolCallRequest
{
    Timestamp = DateTimeOffset.UtcNow.ToString("O"),
    Sequence = 0,
    Agent = new() { Id = "support-agent", Framework = "quickstart" },
    Session = new() { Id = "s-001" },
    ToolCall = new() { Id = "t-1", Name = "send_email", Args = new() { ["body"] = JsonSerializer.SerializeToElement("hi") } },
});
if (!result.Proceeds) Console.WriteLine($"denied: {result.Verdict.Reason}");
```

Output:

```text
PreToolCall: Deny
denied: egress_blocked
```

Things to notice:

- Handlers use the generated request/response types; `EmitAsync` never throws
  for a deny or cancellation. Check `Proceeds` and act on `result.Request`,
  which carries any enforced transform.
- Emitting an interception point with no bound interceptor fails closed with
  `HostErrors.NoInterceptor` in `Draft.Mode.Enforce` mode.
- Canceling the `CancellationToken` passed to `EmitAsync` does **not** throw
  `OperationCanceledException` — it fails closed with a non-continuable
  `HostErrors.InterceptorFailed` deny and still emits an `InterceptionRecord`.
- Every emission produces a payload-free `InterceptionRecord` for the sink.
- The emitter enforces a 5000 ms default timeout on interceptors and
  resolvers, mapping breaches to the reserved fail-closed reasons.

## Returning a transform

Every generated response type has `Allow()` and `Deny(reason, message?)` factories; all points except `agent_shutdown` also expose `Escalate(reason, message?, approval?)` for liftable denies. Transformable points also expose whole-target helpers, for example:

```csharp
var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((request, ct) => Task.FromResult(
        Draft.PreToolHookResponse.TransformArgs(new Draft.JsonObject
        {
            ["query"] = JsonSerializer.SerializeToElement("redacted"),
        })))
    .OnPostToolCall((request, ct) => Task.FromResult(
        Draft.PostToolHookResponse.TransformValue(JsonSerializer.SerializeToElement("redacted"))))
    .Build();
```

`TransformArgs` replaces the entire arguments object; `TransformValue`
replaces the entire result, including JSON null. Always consume the effective
`result.Request` after checking `Proceeds`.

Reusable policies can implement any of the generated per-point interfaces,
`Draft.IAgentStartupHook` through `Draft.IAgentShutdownHook` (for example
`Draft.IPreToolCallHook`). Register an instance with
`builder.AddHook(hook, new BindingOptions { Name = "policy" })`; each implemented
point is bound automatically. These optional interfaces use `Task<TResponse>`
and the same constructible generated requests as delegates, so policies can
be tested or mocked without special request factories.

## Next steps

See the [.NET SDK guide](../sdk/dotnet.md) for the complete API: all eight
interception points, composition profiles, evaluation mode, timeouts and
`on_error` failure posture, approval resolvers and redactors, context identity
providers, host declarations, and unit testing.
