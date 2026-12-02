---
title: .NET SDK
---

`ResponsibleAI.AgentHooks` is a fully managed .NET 8 host SDK targeting the
[draft specification](../../spec/draft/): typed interception points, all four
[composition profiles](../concepts/composition.md), evaluation mode, timeouts
and failure posture, the [approval seam](../concepts/approval.md), RFC 8785
[context identity](../concepts/identity.md), payload-free
[interception records](../concepts/records.md), and host declarations. It
ships with no native libraries or platform-specific assets.

```sh
dotnet add package ResponsibleAI.AgentHooks --prerelease
```

If you want a five-minute walkthrough first, start with the
[.NET quickstart](../quickstart/dotnet.md).

:::caution[Trust model]
Agent Hooks is a cooperative contract, not a security boundary: the host is
fully trusted and interceptors run in-process with full access to request
payloads. See [§1.4 of the draft specification](../../spec/draft/#14-trust-model-and-non-goals).
:::

## Package layout

The `ResponsibleAI.AgentHooks` NuGet package bundles two managed assemblies:

| Assembly | Contents |
| --- | --- |
| `AgentHooks.Contracts` | Types generated from `spec/draft` TypeSpec under `AgentHooks.Contracts.Draft`: per-point requests (`IHookRequest`), responses (with `Allow`/`Deny`/`Escalate`/`Transform*` factories), transforms, verdicts, `JsonMap`, `Optional<T>`, approval requests (with `Approve`/`Reject`/`Unresolved` helpers and typed `LiftableDeny` accessors) and `ApprovalResolution`, `InterceptionRecord`, `HostDeclaration`, per-point hook interfaces (`IHook`, `IAgentStartupHook` … `IAgentShutdownHook`), `IInterceptor`, `IApprovalResolver`, and `InterceptionPoints` metadata. |
| `AgentHooks` | The runtime under `AgentHooks`: `HookEmitter`, `HookEmitterBuilder`, `HookVerdict`, `HookCall`, `HookOutcome`, `IHookInterceptor`, `IRawApprovalResolver`, `BindingOptions`, `IdentityProvider`, `Jcs`, `HostErrors`, `HostWarnings`, `HookException`, `ContractSerializer`, `HostSurface`, `HostRegistry`, and `DeclarationException`. |

`AgentHooks.Conformance`, the draft Conformance Test Kit runner and reference
harness, lives in the repository under `sdk/csharp/src/AgentHooks.Conformance`
and is not packed into NuGet. See [Conformance](../conformance.md) for harness
details.

The examples below import the runtime and draft contract namespaces directly:

```csharp
using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks;
using AgentHooks.Contracts;
using AgentHooks.Contracts.Draft;
```

## Emitting interception points

Configure an emitter once with `HookEmitter.CreateBuilder()` and call `Build()`.
The built `HookEmitter` is immutable and safe for concurrent emissions (register
it as a singleton in `IServiceCollection`); each interceptor invocation receives
an isolated deep clone of the request so mutations never leak across bindings or
back to the caller.

### Typed emission

`EmitAsync<TRequest>` accepts any generated draft request type implementing
`IHookRequest` and returns an `EmitResult<TRequest>` with four properties:

- `Proceeds`: `true` when the guarded action may run (an `allow` or `transform`
  verdict, or any emission in `Mode.EvaluateOnly`); `false` when the host
  must block the action.
- `Request`: the effective typed request after any enforced whole-target
  transforms (the original instance when unchanged). **Always consume
  `result.Request`**, not the original request you passed in.
- `Verdict`: the typed in-process `HookVerdict` before record projection,
  exposing `Decision`, `Reason`, untruncated `Message`, `Warnings`,
  `ResultLabels`, `Evidence`, `IsLiftable`, and the raw wire `JsonObject` via
  `Raw`.
- `Record`: the payload-free `InterceptionRecord` delivered to any
  configured record sink.

```csharp
var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall(call => call.ToolCall.Name == "send_email"
        ? PreToolHookResponse.Deny("egress_blocked", "External email is disabled.")
        : PreToolHookResponse.Allow(),
        new BindingOptions { Name = "egress-guard" })
    .WithRecordSink(record =>
        Console.WriteLine($"{record.InterceptionPoint}: {record.Verdict.Decision}"))
    .Build();

var result = await emitter.EmitAsync(new PreToolCallRequest
{
    Timestamp = DateTimeOffset.UtcNow.ToString("O"),
    Sequence = 0,
    Agent = new() { Id = "support-agent", Framework = "my-host" },
    Session = new() { Id = "s-001" },
    ToolCall = new()
    {
        Id = "t-1",
        Name = "send_email",
        Args = new() { ["body"] = JsonSerializer.SerializeToElement("hello") },
    },
});

if (!result.Proceeds)
{
    Console.WriteLine($"blocked: {result.Verdict.Reason} ({result.Verdict.Message})");
    return;
}

// Pass result.Request.ToolCall.Args to the tool, not the original arguments.
```

### Model-call requests (`PreModelCallRequest` and `PostModelCallRequest`)

`PreModelCallRequest` carries `Model`, `Messages`, and optional `Tools`;
`PostModelCallRequest` carries `Model` and `Response` (requiring `Content`,
`ToolCalls`, and `FinishReason`):

```csharp
var preModel = await emitter.EmitAsync(new PreModelCallRequest
{
    Timestamp = DateTimeOffset.UtcNow.ToString("O"),
    Sequence = 1,
    Agent = new() { Id = "support-agent", Framework = "my-host" },
    Session = new() { Id = "s-001" },
    Model = new() { Id = "gpt-5" },
    Messages =
    [
        new() { Role = "user", Content = JsonSerializer.SerializeToElement("Email the Q4 summary to Alice.") },
    ],
    Tools =
    [
        new() { Name = "send_email", Description = "Send an email message." },
    ],
});
if (!preModel.Proceeds) return;

// Call your model with preModel.Request.Messages, then emit post_model_call:
var postModel = await emitter.EmitAsync(new PostModelCallRequest
{
    Timestamp = DateTimeOffset.UtcNow.ToString("O"),
    Sequence = 2,
    Agent = new() { Id = "support-agent", Framework = "my-host" },
    Session = new() { Id = "s-001" },
    Model = new() { Id = "gpt-5" },
    Response = new()
    {
        Content = JsonSerializer.SerializeToElement(""),
        ToolCalls =
        [
            new()
            {
                Id = "tc-1",
                Name = "send_email",
                Args = new() { ["to"] = JsonSerializer.SerializeToElement("alice@example.invalid") },
            },
        ],
        FinishReason = "tool_calls",
    },
});
if (!postModel.Proceeds) return;
// Consume postModel.Request.Response (carries any enforced transform).
```

`EmitAsync` never throws for a deny, an unbound point (`HostErrors.NoInterceptor`),
a validation failure (`HostErrors.ContextInvalid`), or cancellation during
dispatch — all of those fail closed in `EmitResult` and still emit an
`InterceptionRecord`. `EmitAsync<TRequest>` throws `JsonException` only if the
caller-supplied object fails strict wire serialization (for example, lone
UTF-16 surrogates).

Host obligations when integrating into an agent loop:

- **Monotonic sequence & verbatim timestamps:** Increment `Sequence`
  monotonically per session. `Timestamp` is an RFC 3339 `string` (rather than
  `DateTimeOffset`) so wire formatting is preserved verbatim for RFC 8785 JCS
  identity hashing and `InterceptionRecord` echoing.
- **Result labels (§5.4):** Persist `result.Verdict.ResultLabels` alongside
  produced data and resurface them on subsequent interception points as
  required by your host policy.
- **Tool-seam posture:** Check `emitter.ToolSeamPosture`
  (`ToolSeamHostError.Continue` vs `Terminate`) when handling a tool-seam host
  error in your loop.
- **Trimming & NativeAOT:** The runtime uses `JsonSchema.Net` and
  reflection-based `System.Text.Json`, and is not currently
  NativeAOT-compatible.

### Wire-JSON emission and record sinks

Hosts that already hold wire JSON can call `EmitAsync(JsonObject, CancellationToken)`,
which returns a non-generic `EmitResult` whose `Request` is the effective wire
`JsonObject`. `ContractSerializer.Serialize<T>` and `ContractSerializer.Deserialize<T>`
convert strictly between generated contract types and `JsonObject` (rejecting
lone UTF-16 surrogates and excessive nesting depth).

Register a record sink with `WithRecordSink(Action<InterceptionRecord>)`.
Every emission invokes the sink once; exceptions thrown by the sink are
swallowed so audit delivery never disrupts enforcement.

### Recording unconstructible emissions

If a host cannot construct a valid request at an interception point (for
example, an adapter fails to serialize a tool payload), record the failure with
`RecordHostFailure` and fail the guarded action closed:

```csharp
InterceptionRecord record = emitter.RecordHostFailure(
    InterceptionPoint.PreToolCall,
    detail: "tool arguments could not be serialized",
    sessionId: "s-001",
    sequence: 4,
    timestamp: DateTimeOffset.UtcNow.ToString("O"));
```

`RecordHostFailure` produces a projected `InterceptionRecord` with a
`HostErrors.ContextInvalid` deny and `null` identities, and delivers it to the
configured sink.

## Authoring hooks

### Inline per-point delegates

`HookEmitterBuilder` provides a typed registration method for each of the eight
closed [interception points](../concepts/interception-points.md):

- `OnAgentStartup` (`AgentStartupRequest` → `AgentStartupHookResponse`)
- `OnInput` (`InputRequest` → `InputHookResponse`)
- `OnPreModelCall` (`PreModelCallRequest` → `PreModelHookResponse`)
- `OnPostModelCall` (`PostModelCallRequest` → `PostModelHookResponse`)
- `OnPreToolCall` (`PreToolCallRequest` → `PreToolHookResponse`)
- `OnPostToolCall` (`PostToolCallRequest` → `PostToolHookResponse`)
- `OnOutput` (`OutputRequest` → `OutputHookResponse`)
- `OnAgentShutdown` (`AgentShutdownRequest` → `AgentShutdownHookResponse`)

Each method has both a synchronous `(TRequest request) => TResponse` overload
and an asynchronous `(TRequest request, CancellationToken ct) => Task<TResponse>`
overload, and accepts an optional `BindingOptions`.

### Generated response factories

Every generated hook response type exposes `Allow(...)` and `Deny(reason, ...)`.
The seven liftable points (all points except `agent_shutdown`) also expose
`Escalate(reason, ...)`, and the six transformable points expose whole-target
transform factories. All factories accept optional `warnings`, `evidence`,
`extensions`, and (on permitting verdicts) `resultLabels` parameters:

| Interception point | Response type | Factories |
| --- | --- | --- |
| `agent_startup` | `AgentStartupHookResponse` | `Allow(...)`, `Deny(reason, ...)`, `Escalate(reason, ...)` |
| `input` | `InputHookResponse` | `Allow(...)`, `Deny(reason, ...)`, `Escalate(reason, ...)`, `TransformInput(Input, ...)` |
| `pre_model_call` | `PreModelHookResponse` | `Allow(...)`, `Deny(reason, ...)`, `Escalate(reason, ...)`, `TransformMessages(Message[], ...)` |
| `post_model_call` | `PostModelHookResponse` | `Allow(...)`, `Deny(reason, ...)`, `Escalate(reason, ...)`, `TransformResponse(Response, ...)` |
| `pre_tool_call` | `PreToolHookResponse` | `Allow(...)`, `Deny(reason, ...)`, `Escalate(reason, ...)`, `TransformArgs(JsonMap, ...)` |
| `post_tool_call` | `PostToolHookResponse` | `Allow(...)`, `Deny(reason, ...)`, `Escalate(reason, ...)`, `TransformValue(JsonElement, ...)` |
| `output` | `OutputHookResponse` | `Allow(...)`, `Deny(reason, ...)`, `Escalate(reason, ...)`, `TransformOutput(Output, ...)` |
| `agent_shutdown` | `AgentShutdownHookResponse` | `Allow(...)`, `Deny(reason, ...)` |

Transforms in the draft specification replace the **whole target member**, not
individual JSON paths:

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

`TransformValue` clones its `JsonElement` (including JSON `null`), so any
backing `JsonDocument` can be disposed before the handler returns. Runtime
schema and semantic validation still run on every factory-created response.

### Reusable per-point interfaces

For reusable or DI-managed policies, implement only the generated per-point
interfaces you need (each inherits the `IHook` marker interface):

- `IAgentStartupHook` (`OnAgentStartupAsync`)
- `IInputHook` (`OnInputAsync`)
- `IPreModelCallHook` (`OnPreModelCallAsync`)
- `IPostModelCallHook` (`OnPostModelCallAsync`)
- `IPreToolCallHook` (`OnPreToolCallAsync`)
- `IPostToolCallHook` (`OnPostToolCallAsync`)
- `IOutputHook` (`OnOutputAsync`)
- `IAgentShutdownHook` (`OnAgentShutdownAsync`)
- `IInterceptor` (composes all eight interfaces)

Register an instance with `AddHook(hook, options?)`. `AddHook` binds every
implemented interface in specification order using the same `BindingOptions`,
and throws `ArgumentNullException` if `hook` is `null` or `ArgumentException`
if it implements none of the eight per-point interfaces:

```csharp
sealed class EgressGuard : IPreToolCallHook, IPostToolCallHook
{
    public Task<PreToolHookResponse> OnPreToolCallAsync(
        PreToolCallRequest request, CancellationToken cancellationToken = default) =>
        Task.FromResult(request.ToolCall.Name == "send_email"
            ? PreToolHookResponse.Deny("egress_blocked")
            : PreToolHookResponse.Allow());

    public Task<PostToolHookResponse> OnPostToolCallAsync(
        PostToolCallRequest request, CancellationToken cancellationToken = default) =>
        Task.FromResult(PostToolHookResponse.Allow());
}

var emitter = HookEmitter.CreateBuilder()
    .AddHook(new EgressGuard(), new BindingOptions { Name = "egress-guard" })
    .Build();
```

### Advanced verdict metadata

Factories support warnings, result labels, offline-verifiable evidence, and
extensions directly via named arguments:

```csharp
// Allow with warnings and result labels
var advisory = PreToolHookResponse.Allow(
    warnings: [new() { Reason = "quota_80_percent", Message = "80% of call budget used" }],
    resultLabels: ["external_egress"]);

// Liftable deny with approval block and evidence
var escalate = PreToolHookResponse.Escalate(
    reason: "transfer_requires_approval",
    message: "Requires operator approval.",
    approval: new JsonMap
    {
        ["scope"] = JsonSerializer.SerializeToElement("wire_transfer"),
    },
    evidence: new Evidence
    {
        Artefact = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        VerificationPointers = new VerificationPointers
        {
            ["policy"] = "https://example.invalid/policies/wire-transfer",
        },
    });
```

See [Verdicts](../concepts/verdicts.md) for the verdict validation rules
(reserved `host_error:` / `host_warning:` prefixes and the 10,240-byte
canonical evidence cap).

### Low-level `IHookInterceptor` and HTTP adapters

Every typed delegate and interface binding adapts down to `IHookInterceptor`.
Implement `IHookInterceptor` (or pass a sync or async delegate to `Use`) for
untyped, multi-point, or bridge interceptors. Use
`call.TryGetTarget(out JsonNode? target)` to inspect the point's target payload
(`agent_init`, `input`, `messages`, `response`, `tool_call.args`,
`tool_result.value`, `output`, or `summary`) without switching across all eight
points:

```csharp
sealed class HttpPolicyInterceptor(HttpClient http, Uri endpoint) : IHookInterceptor
{
    public async Task<HookOutcome> InterceptAsync(HookCall call, CancellationToken cancellationToken)
    {
        if (call.TryGetTarget(out JsonNode? target))
        {
            // Inspect or log metadata about the point's target without a manual switch.
        }

        using var content = new StringContent(call.Request.ToJsonString(), System.Text.Encoding.UTF8, "application/json");
        using var response = await http.PostAsync(endpoint, content, cancellationToken);
        if (!response.IsSuccessStatusCode)
            return new HookOutcome.Failed($"HTTP {(int)response.StatusCode}");

        // Parses strictly via Jcs.Parse (rejecting duplicate keys, lone surrogates, and non-object roots)
        // and maps malformed bodies to continuable HostErrors.VerdictInvalid.
        return HookOutcome.FromJson(await response.Content.ReadAsStringAsync(cancellationToken));
    }
}

var emitter = HookEmitter.CreateBuilder()
    .Use(
        new HttpPolicyInterceptor(httpClient, new Uri("https://policy.internal/evaluate")),
        new BindingOptions { Name = "remote-policy" },
        InterceptionPoint.PreToolCall,
        InterceptionPoint.PostToolCall)
    .Build();
```

Omitting `points` binds the interceptor at all eight points. Besides returning
`HookOutcome.FromJson(rawJson)` or a wire response `JsonObject`
(`HookOutcome.Responded`), low-level interceptors can return
`HookOutcome.Timeout` (`HookOutcome.TimedOut`), `HookOutcome.Cancellation`
(`HookOutcome.Cancelled`), or `new HookOutcome.Failed(detail)` to report
execution outcomes explicitly.

### Unit-testing hooks directly

Generated request types are plain constructible classes with no runtime
dependencies, so hooks can be tested directly without spinning up a
`HookEmitter` or mocking special request factories:

```csharp
var guard = new EgressGuard();
var request = new PreToolCallRequest
{
    Timestamp = "2026-07-21T09:14:03.120Z",
    Sequence = 0,
    Agent = new() { Id = "test-agent", Framework = "xunit" },
    Session = new() { Id = "s-test" },
    ToolCall = new()
    {
        Id = "t-1",
        Name = "send_email",
        Args = new() { ["to"] = JsonSerializer.SerializeToElement("a@example.invalid") },
    },
};

PreToolHookResponse response = await guard.OnPreToolCallAsync(request);
// Assert response.Verdict is DenyVerdict { Reason: "egress_blocked" }
```

## Composition, mode, timeouts, and failure posture

`HookEmitterBuilder` defaults to the specification baseline:
`Mode.Enforce`, `CompositionProfile.SequentialFirstDeny` with
`OnApproval.Stop`, `ConflictResolution.Deny`, a 5-second timeout,
`OnError.Deny`, and `ToolSeamHostError.Continue`.

```csharp
var emitter = HookEmitter.CreateBuilder()
    .WithComposition(
        CompositionProfile.SequentialFirstDeny,
        onApproval: OnApproval.Resume)
    .WithMode(Mode.Enforce)
    .WithTimeouts(
        interceptor: TimeSpan.FromSeconds(2),
        approvalResolver: TimeSpan.FromSeconds(30))
    .WithDefaultOnError(OnError.Deny)
    .WithToolSeamPosture(ToolSeamHostError.Continue)
    .OnControlFailure(notice =>
        Console.WriteLine($"control failed [{notice.Binding} at {notice.InterceptionPoint}]: {notice.Reason}"))
    .AddHook(
        new EgressGuard(),
        new BindingOptions
        {
            Name = "egress-guard",
            Timeout = TimeSpan.FromMilliseconds(500),
            OnError = OnError.Continue,
        })
    .Build();
```

Key behaviors:

- **Composition (`WithComposition`)**: Supports `SequentialFirstDeny` (knob:
  `onApproval` = `Stop` | `Resume`), `SequentialRunAll`, `ParallelStrictest`
  (knob: `onTransformConflict` = `Deny` | `Approval`), and `ParallelUnanimous`
  (knob: `onDisagreement` = `Deny` | `Approval`). Each profile consults only
  its own knob. Inspect the built emitter's active configuration via
  `emitter.Mode`, `emitter.CompositionProfile`, `emitter.IdentityProviderName`,
  and `emitter.ToolSeamPosture`.
- **Enforcement mode (`WithMode`)**: In `Mode.EvaluateOnly`, transforms
  are still validated against the point's request schema, but they are not
  applied to `result.Request`, the approval seam is not consulted, and
  `result.Proceeds` is always `true`. The emitted `InterceptionRecord` records
  what would have been decided.
- **Timeouts (`WithTimeouts`, `BindingOptions.Timeout`)**: Both the default
  interceptor timeout and per-binding overrides must be positive or
  `Timeout.InfiniteTimeSpan`. When `approvalResolver` is omitted, it defaults
  to the emitter's interceptor timeout. A timeout cancels the binding's
  `CancellationToken` and maps to `HostErrors.InterceptorTimeout` (or
  `HostErrors.ApprovalResolverFailed` for the resolver).
- **Failure posture (`WithDefaultOnError`, `BindingOptions.OnError`, `OnControlFailure`)**:
  Failures synthesize a reserved `HostErrors.*` deny by default. Setting
  `OnError = OnError.Continue` substitutes an `allow` carrying a
  `HostWarnings.ControlFailed` (`host_warning:control_failed`) warning for
  continuable failures (timeouts, unhandled exceptions, `HookOutcome.Failed`,
  invalid verdicts) **only when `OnControlFailure` is registered and succeeds**.
  Without a notifier — or if the notifier throws — the fail-closed deny stands.
  Caller cancellation (`CancellationToken` canceled or `HookOutcome.Cancelled`)
  is never continuable. `ControlFailureNotice` carries `Index`, `Binding`,
  `Reason`, `Message`, and `InterceptionPoint`.
- **Tool-seam posture (`WithToolSeamPosture`)**: Configures
  `emitter.ToolSeamPosture` (`ToolSeamHostError.Continue` or `Terminate`)
  for host adapters handling tool-seam host errors.
- **Binding names (`BindingOptions.Name`)**: Payload-free label of 1–128 UTF-8
  bytes recorded in `InterceptionRecord.Verdicts[].Name` and
  `ControlFailureNotice.Binding`.

## Approval seam and context identity

### Approval resolver and redactor

Return `Escalate(reason, message?, approval?)` from a hook to produce a
liftable deny (a `DenyVerdict` with a non-null `Approval` block). Register an
approval resolver with `WithApprovalResolver` using an `IApprovalResolver`
implementation, a typed delegate, or a wire-level `IRawApprovalResolver`:

```csharp
sealed class OperatorResolver : IApprovalResolver
{
    public Task<ApprovalResolution> OnResolveAsync(
        ApprovalRequest request, CancellationToken cancellationToken = default)
    {
        // Typed LiftableDeny accessors and pattern matching on AgentContext:
        string? reason = request.Verdict.Reason;
        if (request.Context is PreToolCallContext tool && tool.ToolCall.Name == "wire_transfer")
        {
            // Approve, Reject, and Unresolved echo request.ContextIdentity automatically.
            return Task.FromResult(request.Approve("approved_by_operator", $"Approved ({reason})."));
        }

        return Task.FromResult(request.Reject("denied_by_operator", "Not eligible for auto-approval."));
    }
}

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall(call => call.ToolCall.Name == "wire_transfer"
        ? PreToolHookResponse.Escalate("transfer_requires_approval", "Requires operator approval.")
        : PreToolHookResponse.Allow())
    .WithApprovalRedactor(context =>
    {
        // Mutate the isolated clone before the resolver sees it.
        // context_identity is computed over this redacted context.
        context["tool_call"]!["args"] = new JsonObject { ["redacted"] = true };
        return context;
    })
    .WithApprovalResolver(new OperatorResolver())
    .Build();
```

- Typed resolvers return `request.Approve(reason?, message?)`,
  `request.Reject(reason, message?)`, or `request.Unresolved()`, each of which
  automatically echoes `request.ContextIdentity` verbatim (including `null`
  when identity-unbound). Any identity mismatch fails closed with
  `HostErrors.ApprovalIdentityMismatch`; `Unresolved()` fails closed with
  `HostErrors.ApprovalUnresolved`.
- `WithApprovalResolver` accepts an `IApprovalResolver`, an inline
  `Func<ApprovalRequest, CancellationToken, Task<ApprovalResolution>>`
  delegate, or a raw `IRawApprovalResolver` (`ResolveAsync(JsonObject, CancellationToken)`).
- The approval seam is consulted only in `Mode.Enforce` and never at
  `InterceptionPoint.AgentShutdown`. With no resolver registered,
  liftable denies are enforced as plain denies (`result.Verdict.IsLiftable == true`).

### Context identity and `Jcs`

By default, the emitter uses `IdentityProvider.JcsSha256` (`"jcs-sha256"`),
which computes RFC 8785 canonical JSON over the required fields of the request
and hashes it with SHA-256. Configure identity with `WithIdentityProvider`:

```csharp
// Default: RFC 8785 + SHA-256 (jcs-sha256)
builder.WithIdentityProvider(IdentityProvider.JcsSha256);

// Custom provider (name matches ^[a-z][a-z0-9_-]*$ and must not start with "jcs")
builder.WithIdentityProvider(new IdentityProvider(
    "my-host-sha256",
    request => ComputeHostIdentity(request)));

// Explicitly identity-unbound (records report identity_provider: null)
builder.WithIdentityProvider(null);
```

If a custom provider throws `HookException`, the emitter maps its `Reason` and
`Detail` directly into a fail-closed deny; any other exception maps to
`HostErrors.ContextInvalid`.

`Jcs` also exposes the standalone helpers `Jcs.ProviderName` (`"jcs-sha256"`),
`Jcs.Parse(string, int)` (strict I-JSON parsing rejecting duplicate keys, lone
UTF-16 surrogates, non-finite numbers, and excessive depth),
`Jcs.Canonicalize(JsonNode?)`, and `Jcs.ContextIdentity(JsonObject)`. Like the
other SDKs, `Jcs` enforces the I-JSON ±(2^53−1) integer domain and throws
`HookException(HostErrors.ContextInvalid, ...)` rather than silently rounding
64-bit integers. `HookEmitter.SpecVersion` exposes `"agent-hooks/draft"`.

## `Optional<T>` properties

Contract properties where JSON omission and explicit `null` carry distinct
meanings (`TimeoutsConfig.InterceptorMs`, `TimeoutsConfig.ApprovalResolverMs`,
`Binding.TimeoutMs`, `Binding.Config`, `Configuration.IdentityProvider`,
`ApprovalConfig.Resolver`, `ApprovalConfig.Redactor`,
`RecordsConfig.MaxBuffered`, and `InterceptionRecord.DecidedBy`) use
`AgentHooks.Contracts.Optional<T>`:

- `Optional<T>.Undefined` (or `default`): the property is omitted on the wire.
- `new Optional<long?>(null)` (or implicit `null` conversion): explicit JSON
  `null` (for example, an unbounded timeout).
- `5000L` (implicit conversion): an explicit value.
- Inspect safely with `IsDefined`, `TryGetValue(out var value)`, or
  `GetValueOrDefault(...)`.

## Host declarations

Hosts can be configured declaratively from a draft `HostDeclaration` JSON
document, a file on disk, or a typed `HostDeclaration` instance.

1. Describe what your host supports with `HostSurface` (or use
   `HostSurface.Default`, which includes `ModelCalls`, `ToolCalls`,
   `ParallelToolCalls`, `MultiTurn`, `Int64Json`, `BigintJson`,
   `HostDeclaration`, and `ToolSeamHostError.Continue`).
2. Register named factories and runtime seams in a `HostRegistry`.
3. Optionally validate and resolve defaults without invoking factories via
   `HookEmitter.ValidateDeclaration` / `ValidateDeclarationFile`, then build
   the emitter with `HookEmitter.FromDeclaration` / `FromDeclarationFile` (or
   `FromDeclarationAsync` / `FromDeclarationFileAsync` when reading
   asynchronously or when any kind uses an async factory).

```csharp
var surface = new HostSurface(
    new HashSet<Capability>
    {
        Capability.HostDeclaration,
        Capability.ModelCalls,
        Capability.ToolCalls,
    },
    ToolSeamHostError.Continue);

var registry = new HostRegistry(surface)
    .AddHookKind(
        "example.document_policy",
        binding => new DocumentPolicy(binding.Config),
        validateConfig: binding =>
        {
            if (binding.Config?["permitted_collection"] is null)
                throw new InvalidOperationException("permitted_collection is required");
        })
    .AddKind("example.remote_policy", async (binding, ct) => await RemotePolicy.ConnectAsync(binding.Config, ct))
    .AddIdentityProvider(new IdentityProvider("host-hash", ComputeHostIdentity))
    .AddApprovalResolver("operator", new OperatorResolver())
    .AddApprovalRedactor("strip-secrets", RedactContext)
    .OnControlFailure(notice => Console.WriteLine($"{notice.Binding}: {notice.Reason}"))
    .WithRecordSink(record => auditLog.Write(record));

try
{
    // Validate and inspect resolved defaults without instantiating factories:
    HostDeclaration resolved = HookEmitter.ValidateDeclarationFile("agent-hooks.json", registry);

    // Instantiate sync and async bindings:
    HookEmitter emitter = await HookEmitter.FromDeclarationFileAsync("agent-hooks.json", registry);
    HostDeclaration? active = emitter.GetDeclaration();
}
catch (DeclarationException ex)
{
    Console.Error.WriteLine($"Declaration refused ({ex.Code} / {ex.ErrorCode}):");
    foreach (var finding in ex.Findings)
    {
        var path = finding.Pointer.Length == 0 ? "/" : finding.Pointer;
        Console.Error.WriteLine($"  {path}: {finding.Detail}");
    }
}
```

`HostRegistry` supports sync and async overloads of `AddKind`
(`IHookInterceptor`) and `AddHookKind` (`IHook` implementing generated
per-point interfaces), each accepting an optional `validateConfig` callback.
Each factory receives a `BindingDefinition(Id, Kind, Config)` where `Config` is
a deep clone of the binding's `config` JSON value (defaulting to an empty JSON
object). `AddApprovalResolver` accepts an `IApprovalResolver`, a typed
delegate, or an `IRawApprovalResolver`. `FromDeclarationFile` /
`FromDeclarationFileAsync` / `ValidateDeclarationFile` enforce BOM-less UTF-8
and a 1 MiB maximum document size (`declaration_error:unreadable` on
violation).

Declarations are validated in strict §7.7.6 stage order; a refused document
throws `DeclarationException` with `Code` set to `declaration_error:<class>`,
strongly typed `ErrorCode` (`DeclarationErrorCode?`), and payload-free
`Findings` carrying RFC 6901 JSON pointers.
