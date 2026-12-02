# agent-hooks (.NET SDK)

A managed .NET 8 host SDK for the
[agent-hooks draft specification](https://github.com/responsibleai/agent-hooks/blob/main/spec/draft/AGENT-HOOKS-DRAFT.md):
typed interception points, all four composition profiles, evaluation mode,
timeouts and failure posture, the approval seam, RFC 8785 context identity,
payload-free audit records, and host declarations. No native libraries or
platform-specific assets.

```sh
dotnet add package ResponsibleAI.AgentHooks --prerelease
```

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
| `AgentHooks.Contracts` | Types generated from `spec/draft` TypeSpec under `AgentHooks.Contracts.Draft`: per-point requests (`IHookRequest`), responses (with `Allow`/`Deny`/`Escalate`/`Transform*` factories), transforms, verdicts, `JsonMap`, `Optional<T>`, approval requests (with `Approve`/`Reject`/`Unresolved` helpers and typed `LiftableDeny` accessors) and `ApprovalResolution`, `InterceptionRecord`, `HostDeclaration`, per-point hook interfaces (`IHook`, `IAgentStartupHook` … `IAgentShutdownHook`), `IInterceptor`, `IApprovalResolver`, and `InterceptionPoints` metadata. |
| `AgentHooks` | The runtime under `AgentHooks`: `HookEmitter`, `HookEmitterBuilder`, `HookVerdict`, `HookCall`, `HookOutcome`, `IHookInterceptor`, `IRawApprovalResolver`, `BindingOptions`, `IdentityProvider`, `Jcs`, `HostErrors`, `HostWarnings`, `HookException`, `ContractSerializer`, `HostSurface`, `HostRegistry`, and `DeclarationException`. |

`AgentHooks.Conformance`, the draft CTK runner and reference harness, lives in
the repository and is not packaged.

## Emitting

```csharp
using System.Text.Json;
using AgentHooks;
using AgentHooks.Contracts.Draft;

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall(call => call.ToolCall.Name == "send_email"
        ? PreToolHookResponse.Deny("egress_blocked")
        : PreToolHookResponse.Allow(),
        new BindingOptions { Name = "egress-guard", Timeout = TimeSpan.FromSeconds(2) })
    .WithRecordSink(record => Console.WriteLine($"{record.InterceptionPoint}: {record.Verdict.Decision}"))
    .Build();

var result = await emitter.EmitAsync(new PreToolCallRequest
{
    Timestamp = DateTimeOffset.UtcNow.ToString("O"),
    Sequence = 0,
    Agent = new() { Id = "support-agent", Framework = "quickstart" },
    Session = new() { Id = "s-001" },
    ToolCall = new() { Id = "t-1", Name = "send_email", Args = new() { ["body"] = JsonSerializer.SerializeToElement("hi") } },
});
if (!result.Proceeds) Console.WriteLine($"denied: {result.Verdict.Reason}");
```

- `EmitAsync<TRequest>` (constrained to `IHookRequest`) returns `Proceeds`,
  the effective `Request` (with any enforced whole-target transform applied —
  act on this, not the original), the typed in-process `HookVerdict`
  (`Decision`, `Reason`, untruncated `Message`, `Warnings`, `ResultLabels`,
  `Evidence`, `IsLiftable`, and `Raw`), and the projected `InterceptionRecord`.
  `EmitAsync(JsonObject)` provides the same flow at the wire JSON level.
  `HookEmitter.SpecVersion` exposes `"agent-hooks/draft"`.
- **Fail-closed defaults:** Emitting a point with no bound interceptor denies
  with `HostErrors.NoInterceptor` in `Enforce` mode. Canceling the
  `CancellationToken` passed to `EmitAsync` does **not** throw
  `OperationCanceledException` — it fails closed with a non-continuable
  `HostErrors.InterceptorFailed` deny and still delivers an
  `InterceptionRecord`.
- **Host obligations:** Maintain monotonically increasing `Sequence` numbers
  per session, pass RFC 3339 `Timestamp` strings verbatim (preserved for JCS
  hashing and audit records), persist `result.Verdict.ResultLabels` with
  produced data (§5.4), and enforce `emitter.ToolSeamPosture` in your host
  loop.
- `RecordHostFailure` emits a fail-closed `HostErrors.ContextInvalid` record
  (with `null` identities) to the sink when a host cannot construct a request.
- **Lifetime & DI:** `HookEmitter` instances are immutable and thread-safe —
  register a built emitter as a singleton in `IServiceCollection`. Record sink
  exceptions are swallowed so audit delivery never disrupts enforcement.
- **Trimming / NativeAOT:** The runtime uses `JsonSchema.Net` and
  reflection-based `System.Text.Json` and is not currently NativeAOT-compatible.

## Authoring hooks

Prefer inline typed delegates (`OnAgentStartup` … `OnAgentShutdown`) for simple
policies — both synchronous `(request) => response` and asynchronous
`(request, ct) => Task<TResponse>` overloads are supported. Each generated
response type has static factories (all accepting optional `warnings`,
`evidence`, `extensions`, and — on permitting verdicts — `resultLabels`):

| Point | Factories |
| --- | --- |
| Agent startup | `AgentStartupHookResponse.Allow(...)`, `.Deny(reason, ...)`, `.Escalate(reason, ...)` |
| Input | `InputHookResponse.Allow(...)`, `.Deny(reason, ...)`, `.Escalate(reason, ...)`, `.TransformInput(input, ...)` |
| Pre-model call | `PreModelHookResponse.Allow(...)`, `.Deny(reason, ...)`, `.Escalate(reason, ...)`, `.TransformMessages(messages, ...)` |
| Post-model call | `PostModelHookResponse.Allow(...)`, `.Deny(reason, ...)`, `.Escalate(reason, ...)`, `.TransformResponse(response, ...)` |
| Pre-tool call | `PreToolHookResponse.Allow(...)`, `.Deny(reason, ...)`, `.Escalate(reason, ...)`, `.TransformArgs(args, ...)` |
| Post-tool call | `PostToolHookResponse.Allow(...)`, `.Deny(reason, ...)`, `.Escalate(reason, ...)`, `.TransformValue(value, ...)` |
| Output | `OutputHookResponse.Allow(...)`, `.Deny(reason, ...)`, `.Escalate(reason, ...)`, `.TransformOutput(output, ...)` |
| Agent shutdown | `AgentShutdownHookResponse.Allow(...)`, `.Deny(reason, ...)` |

Transforms replace the **whole target member**, not individual keys or paths.
`TransformValue` clones its `JsonElement` (including JSON `null`), so a source
`JsonDocument` may be disposed.

```csharp
var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall(_ => PreToolHookResponse.TransformArgs(new JsonMap
    {
        ["query"] = JsonSerializer.SerializeToElement("redacted"),
    }))
    .OnPostToolCall(_ => PostToolHookResponse.TransformValue(
        JsonSerializer.SerializeToElement("redacted")))
    .Build();
```

For reusable classes, implement only the per-point interfaces you need
(`IAgentStartupHook` through `IAgentShutdownHook`, all inheriting `IHook`, or
`IInterceptor` for all eight). `AddHook` binds every implemented interface in
specification order with the same `BindingOptions`:

```csharp
var emitter = HookEmitter.CreateBuilder()
    .AddHook(new EgressGuard(), new BindingOptions { Name = "egress-guard" })
    .Build();

sealed class EgressGuard : IPreToolCallHook, IPostToolCallHook
{
    public Task<PreToolHookResponse> OnPreToolCallAsync(
        PreToolCallRequest request, CancellationToken ct) =>
        Task.FromResult(request.ToolCall.Name == "send_email"
            ? PreToolHookResponse.Deny("egress_blocked")
            : PreToolHookResponse.Allow());

    public Task<PostToolHookResponse> OnPostToolCallAsync(
        PostToolCallRequest request, CancellationToken ct) =>
        Task.FromResult(PostToolHookResponse.Allow());
}
```

For untyped, HTTP-bridged, or multi-point interceptors, implement
`IHookInterceptor` (or pass a sync or async delegate to `Use`): it receives a
`HookCall` (point, isolated `JsonObject` copy, timeout, plus
`TryGetTarget(out JsonNode?)`) and returns a `HookOutcome` (a wire response
`JsonObject`, `HookOutcome.FromJson(rawJson)` for strict `Jcs.Parse` parsing,
`HookOutcome.Timeout`, `HookOutcome.Cancellation`, or `HookOutcome.Failed`).
Hook classes can be unit-tested directly with constructible generated requests
without special test factories.

## Composition, approval, identity, and failure posture

- **Composition & mode:** `WithComposition` configures all four profiles
  (`SequentialFirstDeny`, `SequentialRunAll`, `ParallelStrictest`,
  `ParallelUnanimous`) and their knobs (`onApproval`, `onTransformConflict`,
  `onDisagreement`). `WithMode(Mode.EvaluateOnly)` evaluates and records
  verdicts without blocking or applying transforms.
- **Timeouts & failure posture:** The emitter enforces a 5000 ms default
  timeout (`WithTimeouts`, `BindingOptions.Timeout`). Failures map to reserved
  `HostErrors.*` reasons; `OnError = OnError.Continue` (via
  `WithDefaultOnError` or `BindingOptions.OnError`) substitutes an allow with
  `HostWarnings.ControlFailed` only when `OnControlFailure` is registered and
  succeeds (caller cancellation is never continuable). `WithToolSeamPosture`
  sets `ToolSeamHostError.Continue` or `Terminate`.
- **Approval & identity:** Return `Escalate(reason, message?, approval?)` for
  liftable denies, and register a resolver via `WithApprovalResolver` (accepting
  `IApprovalResolver`, a typed delegate using `request.Approve(...)` /
  `request.Reject(...)` / `request.Unresolved()`, or `IRawApprovalResolver`) and
  optionally `WithApprovalRedactor`. Inside a typed resolver, inspect
  `request.Verdict.Reason`, `request.Verdict.Message`,
  `request.Verdict.Approval`, and `request.Context`. `WithIdentityProvider`
  selects `IdentityProvider.JcsSha256` (default, backed by `Jcs` including
  `Jcs.Parse`), a custom provider, or `null` (identity-unbound). Note that
  `Jcs` enforces the I-JSON ±(2^53 − 1) integer domain and throws
  `HookException(HostErrors.ContextInvalid, ...)` for out-of-range integers.

## `Optional<T>` properties

Contract properties where JSON omission and explicit `null` have distinct
meanings (for example, `TimeoutsConfig.InterceptorMs`, `Binding.TimeoutMs`,
`Configuration.IdentityProvider`, `Binding.Config`, and
`InterceptionRecord.DecidedBy`) use `AgentHooks.Contracts.Optional<T>`:

- `Optional<T>.Undefined` (or `default`): property omitted on the wire.
- `new Optional<long?>(null)` (or implicit `null` conversion): explicit JSON
  `null` (for example, unbounded timeout).
- `5000L` (implicit conversion): explicit value.
- Read safely with `IsDefined`, `TryGetValue(out var value)`, or
  `GetValueOrDefault(...)`.

## Host declarations

Minimal `agent-hooks.json`:

```json
{
  "spec": "agent-hooks/draft",
  "configuration": {
    "approval": { "resolver": "operator" }
  },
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

HostDeclaration resolved = HookEmitter.ValidateDeclarationFile("agent-hooks.json", registry);
HookEmitter emitter = await HookEmitter.FromDeclarationFileAsync("agent-hooks.json", registry);
HostDeclaration? active = emitter.GetDeclaration();
```

`HookEmitter.ValidateDeclaration` / `ValidateDeclarationFile` validates and
resolves defaults (including optional `validateConfig` callbacks) without
invoking factories, and `emitter.GetDeclaration()` returns a defensive copy of
the resolved typed `HostDeclaration`. `HookEmitter.FromDeclaration` /
`FromDeclarationAsync` also accept JSON text, file paths, or a generated
`HostDeclaration`, and `HostRegistry` supports sync and async overloads of
`AddKind` and `AddHookKind`, a custom `HostSurface`, `AddIdentityProvider`,
`AddApprovalResolver` (`IApprovalResolver`, delegate, or
`IRawApprovalResolver`), `AddApprovalRedactor`, and `OnControlFailure`. A
refused document throws `DeclarationException` with `Code`
(`declaration_error:<class>`), typed `ErrorCode` (`DeclarationErrorCode?`), and
RFC 6901 JSON-pointer `Findings`.

## Development

```bash
dotnet build sdk/csharp
dotnet test sdk/csharp                              # everything
dotnet test sdk/csharp --filter Category=draft      # CTK vectors + contract examples
```

`src/AgentHooks.Contracts/Generated/` and the embedded JSON Schemas are produced
by `pnpm generate` from `spec/draft` (emitter in `emitters/csharp/`); never edit
them by hand. CI checks drift with `git diff --exit-code` after generating.
