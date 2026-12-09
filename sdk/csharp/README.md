# agent-hooks (.NET SDK)

A managed .NET 8 host SDK for the
[agent-hooks specification](https://github.com/responsibleai/agent-hooks/tree/main/spec)
(targeting the specification bundle pinned by `AgentHooksSpecVersion` in
`Directory.Build.props`, `draft` by default):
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

## Package contents

The SDK ships as one NuGet package, `ResponsibleAI.AgentHooks`, carrying two
managed assemblies:

| Assembly | Contents |
| --- | --- |
| `AgentHooks.Contracts` | Types generated from the compiled specification bundle's TypeSpec (`spec/draft` by default, or `spec/<MAJOR.MINOR>`): per-point requests, responses (with `Allow`/`Deny`/`Escalate`/`Transform*` factories) and transforms, verdicts, approval requests (with `Approve`/`Reject`/`Unresolved` helpers) and resolutions, `InterceptionRecord`, `HostDeclaration`, per-point hook interfaces (`IAgentStartupHook` … `IAgentShutdownHook`), `IInterceptor`, `IApprovalResolver`, and `InterceptionPointMetadata`. |
| `AgentHooks` | The runtime: `HookEmitter`, `HookEmitterBuilder`, `HookVerdict`, `HookCall`, `HookOutcome`, `IHookInterceptor`, `IRawApprovalResolver`, `BindingOptions`, `IdentityProvider`, `JsonCanonicalizer`, `HookSerializer`, `HostSurface`, `HostRegistry`, and `DeclarationException`. |

`AgentHooks.Conformance`, the CTK runner and reference harness, lives in
the repository and is not packaged.

## Emitting

```csharp
using System.Text.Json;
using System.Text.Json.Nodes;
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
    Timestamp = DateTimeOffset.UtcNow,
    ToolCall = new() { Id = "t-1", Name = "send_email", Args = new() { ["body"] = "hi" } },
});
if (!result.Proceeds) Console.WriteLine($"denied: {result.Verdict.Reason}");
```

- `EmitAsync<TRequest>` returns `Proceeds`, the effective `Request` (with any
  enforced whole-target transform applied — act on this, not the original), the
  typed in-process `HookVerdict` (`Decision`, `Reason`, untruncated `Message`,
  `Warnings`, `ResultLabels`, `Evidence`, `IsLiftable`, and `Raw`), and the
  projected `InterceptionRecord`. `EmitAsync(JsonObject)` provides the same
  flow at the wire JSON level. `HookEmitter.SpecVersion` exposes the wire
  version of the compiled specification bundle (for example,
  `"agent-hooks/draft"` for draft builds or `"agent-hooks/<MAJOR.MINOR>"` for
  numbered-bundle builds).
- When you read a typed request from JSON and write it back, the SDK keeps
  the original `timestamp` text so the request identity stays the same.
  If you assign `Timestamp`, the SDK formats it the same way it would on a new request.
- `RecordHostFailure` emits a fail-closed `Draft.HostErrorReason.ContextInvalid` record
  (with `null` identities) to the sink when a host cannot construct a request.
- Emitters are immutable and thread-safe; sink exceptions are swallowed so
  audit delivery never disrupts enforcement.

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
        Draft.PreToolHookResponse.TransformArgs(new JsonObject
        {
            ["query"] = "redacted",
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
`HookOutcome.FromJson(rawJson)` for strict `JsonCanonicalizer.Parse` parsing,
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
  `Draft.HostErrorReason` reasons; `OnError = Draft.OnError.Continue` (via
  `WithDefaultOnError` or `BindingOptions.OnError`) substitutes an allow with
  `Draft.HostWarningReason.ControlFailed` only when `OnControlFailure` is registered
  and succeeds (caller cancellation is never continuable). `WithToolSeamPosture`
  sets `Draft.ToolSeamHostError.Continue` or `Terminate`.
- **Approval & identity:** Return `Escalate(reason, message?, approval?)` for
  liftable denies, and register a resolver via `WithApprovalResolver` (accepting
  `Draft.IApprovalResolver`, a typed delegate using `request.Approve(...)` /
  `request.Reject(...)` / `request.Unresolved()`, or `IRawApprovalResolver`) and
  optionally `WithApprovalRedactor`. `WithIdentityProvider` selects
  `IdentityProvider.JcsSha256` (default, backed by `JsonCanonicalizer` including `JsonCanonicalizer.Parse`),
  a custom provider, or `null` (identity-unbound).

For string-valued reasons, import `AgentHooks.Contracts.Draft` and compare
against `HostErrorReason.ContextInvalid.ToWire()` (or another reason enum value).

## Host declarations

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
invoking factories, and `emitter.GetDeclaration()` returns a copy of the resolved typed
`Draft.HostDeclaration`. `HookEmitter.FromDeclaration` / `FromDeclarationAsync`
also accept JSON text, file paths, or a generated `Draft.HostDeclaration`, and
`HostRegistry` supports `AddKind` and `AddHookKind` (each with sync and
async factory overloads), a custom `HostSurface`, `AddIdentityProvider`,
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

`src/AgentHooks.Contracts/Generated/Draft/` is produced by `pnpm generate`
(and `pnpm build`) from the specification bundle selected by
`<AgentHooksSpecVersion>` in `sdk/csharp/Directory.Build.props` (`draft` by
default, or a cut `spec/<MAJOR.MINOR>` bundle); never edit generated files by
hand. After changing `<AgentHooksSpecVersion>` or `emitters/csharp/`, run
`pnpm generate` and commit the regenerated output. CI checks drift with
`git diff --exit-code`, and standard release packaging rebuilds cleanly via
`dotnet pack src/AgentHooks -c Release` (without `--no-build`).
