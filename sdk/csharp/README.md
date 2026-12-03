# agent-hooks (.NET SDK)

A managed .NET 8 host SDK for the
[agent-hooks draft specification](https://github.com/responsibleai/agent-hooks/blob/main/spec/draft/AGENT-HOOKS-DRAFT.md):
typed interception points, all four composition profiles, evaluation mode,
timeouts and failure posture, the approval seam, RFC 8785 context identity,
payload-free audit records, and host declarations. No native libraries or
platform-specific assets.

> **Trust model.** agent-hooks is a *cooperative contract*, not a security
> boundary: the host framework is fully trusted and interceptors run in-process
> with full data access. Read
> [SECURITY.md](https://github.com/responsibleai/agent-hooks/blob/main/SECURITY.md)
> before relying on it.

**Documentation:**
[.NET quickstart](https://responsibleai.github.io/agent-hooks/quickstart/dotnet/) ·
[.NET SDK guide](https://responsibleai.github.io/agent-hooks/sdk/dotnet/)

## Install

```sh
dotnet add package ResponsibleAI.AgentHooks --prerelease
```

## Package contents

The SDK ships as one NuGet package, `ResponsibleAI.AgentHooks`, carrying two
managed assemblies:

| Assembly | Contents |
| --- | --- |
| `AgentHooks.Contracts` | Types generated from `spec/draft` TypeSpec: per-point requests, responses (with `Allow`/`Deny`/`Escalate`/`Transform*` factories) and transforms, verdicts, approval requests (with `Approve`/`Reject`/`Unresolved` helpers) and resolutions, `InterceptionRecord`, `HostDeclaration`, `Optional<T>`, per-point hook interfaces (`IAgentStartupHook` … `IAgentShutdownHook`), `IInterceptor`, `IApprovalResolver`, and `InterceptionPoints` metadata. |
| `AgentHooks` | The runtime: `HookEmitter`, `HookEmitterBuilder`, `HookVerdict`, `HookCall`, `HookOutcome`, `IHookInterceptor`, `IRawApprovalResolver`, `BindingOptions`, `IdentityProvider`, `Jcs`, `HostErrors`, `ContractSerializer`, `HostSurface`, `HostRegistry`, and `DeclarationException`. |

`AgentHooks.Conformance`, the draft CTK runner and reference harness, lives in
the repository and is not packaged.

## Emitting

```csharp
using System.Text.Json;
using AgentHooks;
using Draft = AgentHooks.Contracts.Draft;

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) => Task.FromResult(
        call.ToolCall.Name == "send_email"
            ? Draft.PreToolHookResponse.Deny("egress_blocked")
            : Draft.PreToolHookResponse.Allow()),
        new BindingOptions { Name = "egress-guard", Timeout = TimeSpan.FromSeconds(2) })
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

- `EmitAsync<TRequest>` returns `Proceeds`, the effective `Request` (with any
  enforced whole-target transform applied — act on this, not the original), the
  typed in-process `HookVerdict` (`Decision`, `Reason`, untruncated `Message`,
  `Warnings`, `ResultLabels`, `Evidence`, `IsLiftable`, and `Raw`), and the
  projected `InterceptionRecord`. `EmitAsync(JsonObject)` provides the same
  flow at the wire JSON level. `HookEmitter.SpecVersion` exposes
  `"agent-hooks/draft"`.
- Unbound points fail closed with `HostErrors.NoInterceptor` in
  `Draft.Mode.Enforce` mode; observed `CancellationToken` cancellation fails
  closed without throwing `OperationCanceledException` (`HostErrors.InterceptorFailed`
  during dispatch or `HostErrors.ApprovalResolverFailed` during approval
  consultation; `EvaluateOnly` still returns `Proceeds == true` with the deny
  recorded).
- `RecordHostFailure` emits a fail-closed `HostErrors.ContextInvalid` record
  (with `null` identities) to the sink when a host cannot construct a request.
- Emitters are immutable and thread-safe; sink exceptions are swallowed so
  audit delivery never disrupts enforcement. See the
  [.NET SDK guide](https://responsibleai.github.io/agent-hooks/sdk/dotnet/)
  for host obligations, `Optional<T>`, DI lifetime, and NativeAOT details.

## Authoring hooks

Prefer inline typed delegates (`OnAgentStartup` … `OnAgentShutdown`) for simple
policies. Each generated response type has static factories:

| Point | Factories |
| --- | --- |
| Agent startup | `Draft.AgentStartupHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)` |
| Input | `Draft.InputHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformInput(input)` |
| Pre-model call | `Draft.PreModelHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformMessages(messages)` |
| Post-model call | `Draft.PostModelHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformResponse(response)` |
| Pre-tool call | `Draft.PreToolHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformArgs(args)` |
| Post-tool call | `Draft.PostToolHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformValue(value)` |
| Output | `Draft.OutputHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformOutput(output)` |
| Agent shutdown | `Draft.AgentShutdownHookResponse.Allow()`, `.Deny(reason, message?)` |

Transforms replace the **whole target member**, not individual keys or paths.
`TransformValue` clones its `JsonElement` (including JSON `null`), so a source
`JsonDocument` may be disposed. Use generated verdict initializers
(`Draft.AllowVerdict`, `Draft.DenyVerdict`) when attaching `Warnings`,
`Evidence`, `Approval`, or `ResultLabels`.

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

For reusable classes, implement only the per-point interfaces you need
(`Draft.IAgentStartupHook` through `Draft.IAgentShutdownHook`, or
`Draft.IInterceptor` for all eight). `AddHook` binds every implemented
interface in specification order with the same `BindingOptions`:

```csharp
var emitter = HookEmitter.CreateBuilder()
    .AddHook(new EgressGuard(), new BindingOptions { Name = "egress-guard" })
    .Build();

sealed class EgressGuard : Draft.IPreToolCallHook, Draft.IPostToolCallHook
{
    public Task<Draft.PreToolHookResponse> OnPreToolCallAsync(
        Draft.PreToolCallRequest request, CancellationToken ct) =>
        Task.FromResult(request.ToolCall.Name == "send_email"
            ? Draft.PreToolHookResponse.Deny("egress_blocked")
            : Draft.PreToolHookResponse.Allow());

    public Task<Draft.PostToolHookResponse> OnPostToolCallAsync(
        Draft.PostToolCallRequest request, CancellationToken ct) =>
        Task.FromResult(Draft.PostToolHookResponse.Allow());
}
```

For untyped, HTTP-bridged, or multi-point interceptors, implement
`IHookInterceptor` (or pass a delegate to `Use`): it receives a `HookCall`
(point, isolated `JsonObject` copy, timeout, plus `TryGetTarget(out JsonNode?)`)
and returns a `HookOutcome` (a wire response `JsonObject`,
`HookOutcome.FromJson(rawJson)` for strict `Jcs.Parse` parsing,
`HookOutcome.Timeout`, `HookOutcome.Cancellation`, or `HookOutcome.Failed`).
Hook classes can be unit-tested directly with constructible generated requests
without special test factories.

## Composition, approval, identity, and failure posture

- **Composition & mode:** `WithComposition` configures all four profiles
  (`SequentialFirstDeny`, `SequentialRunAll`, `ParallelStrictest`,
  `ParallelUnanimous`) and their knobs (`onApproval`, `onTransformConflict`,
  `onDisagreement`). `WithMode(Draft.Mode.EvaluateOnly)` evaluates and records
  verdicts without blocking or applying transforms.
- **Timeouts & failure posture:** The emitter enforces a 5000 ms default
  timeout (`WithTimeouts`, `BindingOptions.Timeout`). Failures map to reserved
  `HostErrors.*` reasons; `OnError = Draft.OnError.Continue` (via
  `WithDefaultOnError` or `BindingOptions.OnError`) substitutes an allow with
  `HostErrors.ControlFailedWarning` only when `OnControlFailure` is registered
  and succeeds (caller cancellation is never continuable). `WithToolSeamPosture`
  sets `Draft.ToolSeamHostError.Continue` or `Terminate`.
- **Approval & identity:** Return `Escalate(reason, message?, approval?)` for
  liftable denies, and register a resolver via `WithApprovalResolver` (accepting
  `Draft.IApprovalResolver`, a typed delegate using `request.Approve(...)` /
  `request.Reject(...)` / `request.Unresolved()`, or `IRawApprovalResolver`) and
  optionally `WithApprovalRedactor`. `WithIdentityProvider` selects
  `IdentityProvider.JcsSha256` (default, backed by `Jcs` including `Jcs.Parse`),
  a custom provider, or `null` (identity-unbound).

## Host declarations

A minimal `agent-hooks.json` (only `"spec"` and `"bindings"` are required; all
other members take the specification's fail-closed defaults):

```json
{
  "spec": "agent-hooks/draft",
  "bindings": [
    {
      "id": "doc-policy",
      "kind": "example.document_policy",
      "at": ["pre_tool_call"],
      "config": { "permitted_collection": "public" }
    }
  ]
}
```

```csharp
var registry = new HostRegistry()
    .AddHookKind("example.document_policy", binding => new DocumentPolicy(binding.Config))
    .AddApprovalResolver("operator", new OperatorResolver())
    .WithRecordSink(audit.Write);

Draft.HostDeclaration resolved = HookEmitter.ValidateDeclarationFile("agent-hooks.json", registry);
HookEmitter emitter = HookEmitter.FromDeclarationFile("agent-hooks.json", registry);
```

`HookEmitter.ValidateDeclaration` / `ValidateDeclarationFile` validates and
resolves defaults (including optional `validateConfig` callbacks) without
invoking factories, and `emitter.Declaration` exposes the resolved typed
`Draft.HostDeclaration`. `HookEmitter.FromDeclaration` / `FromDeclarationAsync`
also accept JSON text, file paths, or a generated `Draft.HostDeclaration`, and
`HostRegistry` supports `AddKind`, `AddHookKind`, `AddKindAsync`,
`AddHookKindAsync`, a custom `HostSurface`, `AddIdentityProvider`,
`AddApprovalResolver` (`Draft.IApprovalResolver`, delegate, or
`IRawApprovalResolver`), `AddApprovalRedactor`, and `OnControlFailure`. A
refused document throws `DeclarationException` with `Code`
(`declaration_error:<class>`) and RFC 6901 JSON-pointer `Findings`.

## Development

```bash
dotnet build sdk/csharp
dotnet test sdk/csharp                              # everything
dotnet test sdk/csharp --filter Category=draft      # CTK vectors + contract examples
```

`src/AgentHooks.Contracts/Generated/` and the embedded JSON Schemas are produced
by `pnpm generate` from `spec/draft` (emitter in `emitters/csharp/`); never edit
them by hand. CI checks drift with `git diff --exit-code` after generating.
