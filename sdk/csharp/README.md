# agent-hooks (.NET SDK)

A managed .NET 8 host SDK for
[Agent Hooks Specification 0.8](https://github.com/responsibleai/agent-hooks/blob/main/spec/0.8/AGENT-HOOKS-0.8.md)
(`agent-hooks/0.8`):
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

```bash
dotnet add package ResponsibleAI.AgentHooks --prerelease
```

## Package contents

The SDK ships as one NuGet package, `ResponsibleAI.AgentHooks`, containing a
single managed assembly, `ResponsibleAI.AgentHooks.dll`. It combines the runtime
with all contracts generated from the compiled specification bundle's TypeSpec
(`spec/0.8`). Every public type is in the
`ResponsibleAI.AgentHooks` namespace.

`AgentHooks.Conformance`, the CTK runner and reference harness, lives in
the repository and is not packaged.

## Emitting

```csharp
using System.Text.Json;
using System.Text.Json.Nodes;
using ResponsibleAI.AgentHooks;

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) => Task.FromResult(
        call.ToolCall.Name == "send_email"
            ? PreToolHookResponse.Deny("egress_blocked")
            : PreToolHookResponse.Allow()),
        new BindingOptions { Name = "egress-guard", Timeout = TimeSpan.FromSeconds(2) })
    .WithRecordSink(record => Console.WriteLine($"{record.InterceptionPoint}: {record.Verdict.Decision}"))
    .Build();

var result = await emitter.EmitAsync(new PreToolCallRequest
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
  version of the compiled specification bundle (`"agent-hooks/0.8"` for this
  release).
- In wire JSON, `usage` counters belong to `post_model_call` and `summary`
  counters belong to `agent_shutdown`. At other points, members with those
  names are extension metadata and are not validated as counters.
- When you read a typed request from JSON and write it back, the SDK keeps
  the original `timestamp` text so the request identity stays the same.
  If you assign `Timestamp`, the SDK formats it the same way it would on a new request.
- `RecordHostFailure` emits a fail-closed `HostErrorReason.ContextInvalid` record
  (with `null` identities) to the sink when a host cannot construct a request.
- Emitters are immutable and thread-safe; sink exceptions are swallowed so
  audit delivery never disrupts enforcement.

## Authoring hooks

Prefer inline typed delegates (`OnAgentStartup` … `OnAgentShutdown`) for simple
policies. Each generated response type has static factories:

| Point | Factories |
| --- | --- |
| Agent startup | `AgentStartupHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)` |
| Input | `InputHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformInput(input)` |
| Pre-model call | `PreModelHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformMessages(messages)` |
| Post-model call | `PostModelHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformResponse(response)` |
| Pre-tool call | `PreToolHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformArgs(args)` |
| Post-tool call | `PostToolHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformValue(value)` |
| Output | `OutputHookResponse.Allow()`, `.Deny(reason, message?)`, `.Escalate(reason, message?, approval?)`, `.TransformOutput(output)` |
| Agent shutdown | `AgentShutdownHookResponse.Allow()`, `.Deny(reason, message?)` |

Transforms replace the **whole target member**, not individual keys or paths.
`TransformValue` clones its `JsonElement` (including JSON `null`), so a source
`JsonDocument` may be disposed. Use generated verdict initializers
(`AllowVerdict`, `DenyVerdict`) when attaching `Warnings`,
`Evidence`, `Approval`, or `ResultLabels`.

```csharp
var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((request, ct) => Task.FromResult(
        PreToolHookResponse.TransformArgs(new JsonObject
        {
            ["query"] = "redacted",
        })))
    .OnPostToolCall((request, ct) => Task.FromResult(
        PostToolHookResponse.TransformValue(JsonSerializer.SerializeToElement("redacted"))))
    .Build();
```

For reusable classes, implement only the per-point interfaces you need
(`IAgentStartupHook` through `IAgentShutdownHook`, or
`IInterceptor` for all eight). `AddHook` binds every implemented
interface in specification order with the same `BindingOptions`:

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
  `onDisagreement`). `WithMode(EnforcementMode.EvaluateOnly)` evaluates and records
  verdicts without blocking or applying transforms.
- **Timeouts & failure posture:** The emitter enforces a 5000 ms default
  timeout (`WithTimeouts`, `BindingOptions.Timeout`). Failures map to reserved
  `HostErrorReason` reasons; `OnError = OnError.Continue` (via
  `WithDefaultOnError` or `BindingOptions.OnError`) substitutes an allow with
  `HostWarningReason.ControlFailed` only when `OnControlFailure` is registered
  and succeeds (caller cancellation is never continuable). `WithToolSeamPosture`
  sets `ToolSeamHostError.Continue` or `Terminate`.
- **Approval & identity:** Return `Escalate(reason, message?, approval?)` for
  liftable denies, and register a resolver via `WithApprovalResolver` (accepting
  `IApprovalResolver`, a typed delegate using `request.Approve(...)` /
  `request.Reject(...)` / `request.Unresolved()`, or `IRawApprovalResolver`) and
  optionally `WithApprovalRedactor`. `WithIdentityProvider` selects
  `IdentityProvider.JcsSha256` (default, backed by `JsonCanonicalizer` including `JsonCanonicalizer.Parse`),
  a custom provider, or `null` (identity-unbound).

For string-valued reasons, import `ResponsibleAI.AgentHooks` and compare
against `HostErrorReason.ContextInvalid.ToWire()` (or another reason enum value).

## Host declarations

```csharp
var registry = new HostRegistry()
    .AddHookKind("example.document_policy", binding => new DocumentPolicy(binding.Config))
    .AddApprovalResolver("operator", new OperatorResolver())
    .WithRecordSink(audit.Write);

HostDeclaration resolved = HookEmitter.ValidateDeclarationFile("agent-hooks.json", registry);
HookEmitter emitter = HookEmitter.FromDeclarationFile("agent-hooks.json", registry);
```

`HookEmitter.ValidateDeclaration` / `ValidateDeclarationFile` validates and
resolves defaults (including optional `validateConfig` callbacks) without
invoking factories, and `emitter.GetDeclaration()` returns a copy of the resolved typed
`HostDeclaration`. `HookEmitter.FromDeclaration` / `FromDeclarationAsync`
also accept JSON text, file paths, or a generated `HostDeclaration`, and
`HostRegistry` supports `AddKind` and `AddHookKind` (each with sync and
async factory overloads), a custom `HostSurface`, `AddIdentityProvider`,
`AddApprovalResolver` (`IApprovalResolver`, delegate, or
`IRawApprovalResolver`), `AddApprovalRedactor`, and `OnControlFailure`. A
refused document throws `DeclarationException` with `Code`
(`declaration_error:<class>`) and RFC 6901 JSON-pointer `Findings`.

When a declaration omits `surface`, the SDK uses the host's output
posture. An unbuffered host registers `SurfaceCapability.Streaming` and
sets `HostSurface.ExposureBound` to the bound its code enforces. Incremental
mediation also requires `IncrementalOutput` and `ModelCalls`. An explicit
`surface` keeps its own rules: `buffered_output` defaults to `true`, and
`false` requires an explicit `exposure_bound`. If that surface omits
`capabilities`, consistency findings on `/surface/capabilities` say that
the list was inherited from the host.

## Development

```bash
dotnet build sdk/csharp
dotnet test sdk/csharp
```

`src/AgentHooks/Generated/` is
produced by `pnpm --filter @agent-hooks/sdk-csharp run generate` from the
specification bundle selected by `<AgentHooksSpecVersion>` in
`sdk/csharp/Directory.Build.props` (currently `spec/0.8`); never edit generated files by
hand. After changing `<AgentHooksSpecVersion>` or `emitters/csharp/`, run
that targeted generation command and commit the regenerated output. It does
not regenerate the frozen specification or conformance artifacts. CI checks drift with
`git diff --exit-code`, and standard release packaging rebuilds cleanly via
`dotnet pack src/AgentHooks -c Release` (without `--no-build`).

The ordinary test run (including CI's `Category!=draft` selection, which excludes any draft-tagged tests) loads every
vector from `conformance/0.8/vectors` and examples from `spec/0.8`. The reference
harness intentionally does not declare `incremental_output`: vectors
AH-CTK-110 through AH-CTK-113 assert capability skips; all other vectors must
pass. The C# contract suite does not track future changes to `spec/draft` or
`conformance/draft`.
