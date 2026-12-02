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
| `AgentHooks.Contracts` | Types generated from `spec/draft` TypeSpec under `AgentHooks.Contracts.Draft`: per-point requests, responses (with `Allow`/`Deny`/`Escalate`/`Transform*` factories), transforms, verdicts, approval requests (with `Approve`/`Reject`/`Unresolved` helpers) and resolutions, `InterceptionRecord`, `HostDeclaration`, `AgentHooks.Contracts.Optional<T>`, per-point hook interfaces (`IAgentStartupHook` … `IAgentShutdownHook`), `IInterceptor`, `IApprovalResolver`, and `InterceptionPoints` metadata. |
| `AgentHooks` | The runtime under `AgentHooks`: `HookEmitter`, `HookEmitterBuilder`, `HookVerdict`, `HookCall`, `HookOutcome`, `IHookInterceptor`, `IRawApprovalResolver`, `BindingOptions`, `IdentityProvider`, `Jcs`, `HostErrors`, `HookException`, `ContractSerializer`, `HostSurface`, `HostRegistry`, and `DeclarationException`. |

`AgentHooks.Conformance`, the draft Conformance Test Kit runner and reference
harness, lives in the repository under `sdk/csharp/src/AgentHooks.Conformance`
and is not packed into NuGet. See [Conformance](../conformance.md) for harness
details.

The examples below alias the generated draft contracts namespace to avoid a
name collision between `System.Text.Json.Nodes.JsonObject` and
`AgentHooks.Contracts.Draft.JsonObject`:

```csharp
using System.Text.Json;
using System.Text.Json.Nodes;
using AgentHooks;
using Draft = AgentHooks.Contracts.Draft;
```

## Emitting interception points

Configure an emitter once with `HookEmitter.CreateBuilder()` and call `Build()`.
The built `HookEmitter` is immutable and safe for concurrent emissions; each
interceptor invocation receives an isolated deep clone of the request so
mutations never leak across bindings or back to the caller.

### Typed emission

`EmitAsync<TRequest>` accepts any generated draft request type and returns an
`EmitResult<TRequest>` with four properties:

- `Proceeds`: `true` when the guarded action may run (an `allow` or `transform`
  verdict, or any emission in `Draft.Mode.EvaluateOnly`); `false` when the host
  must block the action.
- `Request`: the effective typed request after any enforced whole-target
  transforms (the original instance when unchanged). **Always consume
  `result.Request`**, not the original request you passed in.
- `Verdict`: the typed in-process `HookVerdict` before record projection,
  exposing `Decision`, `Reason`, untruncated `Message`, `Warnings`,
  `ResultLabels`, `Evidence`, `IsLiftable`, and the raw wire `JsonObject` via
  `Raw`.
- `Record`: the payload-free `Draft.InterceptionRecord` delivered to any
  configured record sink.

```csharp
var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) => Task.FromResult(
        call.ToolCall.Name == "send_email"
            ? Draft.PreToolHookResponse.Deny("egress_blocked", "External email is disabled.")
            : Draft.PreToolHookResponse.Allow()),
        new BindingOptions { Name = "egress-guard" })
    .WithRecordSink(record =>
        Console.WriteLine($"{record.InterceptionPoint}: {record.Verdict.Decision}"))
    .Build();

var result = await emitter.EmitAsync(new Draft.PreToolCallRequest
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
var preModel = await emitter.EmitAsync(new Draft.PreModelCallRequest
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
var postModel = await emitter.EmitAsync(new Draft.PostModelCallRequest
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

`EmitAsync` never throws for a deny, an unbound point, a validation failure
(`HostErrors.ContextInvalid`), or cancellation during dispatch — all of those
fail closed in `EmitResult` and still emit an `InterceptionRecord`:

- **Unbound points:** Emitting an interception point with no bound interceptor
  fails closed with `HostErrors.NoInterceptor` in `Draft.Mode.Enforce`
  (`Proceeds` is `false`). Every emitted point needs at least one binding (or a
  wildcard `Use(...)` binding).
- **Cancellation:** Canceling the `CancellationToken` passed to `EmitAsync`
  does **not** throw `OperationCanceledException` — it fails closed with a
  non-continuable `HostErrors.InterceptorFailed` deny and still emits an
  `InterceptionRecord`.

`EmitAsync<TRequest>` throws `JsonException` only if the caller-supplied object
fails strict wire serialization (for example, lone UTF-16 surrogates).

### Wire-JSON emission and record sinks

Hosts that already hold wire JSON can call `EmitAsync(JsonObject, CancellationToken)`,
which returns a non-generic `EmitResult` whose `Request` is the effective wire
`JsonObject`. `ContractSerializer.Serialize<T>` and `ContractSerializer.Deserialize<T>`
convert strictly between generated contract types and `JsonObject` (rejecting
lone UTF-16 surrogates and excessive nesting depth).

Register a record sink with `WithRecordSink(Action<Draft.InterceptionRecord>)`.
Every emission invokes the sink once; exceptions thrown by the sink are
swallowed so audit delivery never disrupts enforcement.

### Recording unconstructible emissions

If a host cannot construct a valid request at an interception point (for
example, an adapter fails to serialize a tool payload), record the failure with
`RecordHostFailure` and fail the guarded action closed:

```csharp
Draft.InterceptionRecord record = emitter.RecordHostFailure(
    Draft.InterceptionPoint.PreToolCall,
    detail: "tool arguments could not be serialized",
    sessionId: "s-001",
    sequence: 4,
    timestamp: DateTimeOffset.UtcNow.ToString("O"));
```

`RecordHostFailure` produces a projected `Draft.InterceptionRecord` with a
`HostErrors.ContextInvalid` deny and `null` identities, and delivers it to the
configured sink.

## Authoring hooks

### Inline per-point delegates

`HookEmitterBuilder` provides a typed registration method for each of the eight
closed [interception points](../concepts/interception-points.md):

- `OnAgentStartup` (`Draft.AgentStartupRequest` → `Draft.AgentStartupHookResponse`)
- `OnInput` (`Draft.InputRequest` → `Draft.InputHookResponse`)
- `OnPreModelCall` (`Draft.PreModelCallRequest` → `Draft.PreModelHookResponse`)
- `OnPostModelCall` (`Draft.PostModelCallRequest` → `Draft.PostModelHookResponse`)
- `OnPreToolCall` (`Draft.PreToolCallRequest` → `Draft.PreToolHookResponse`)
- `OnPostToolCall` (`Draft.PostToolCallRequest` → `Draft.PostToolHookResponse`)
- `OnOutput` (`Draft.OutputRequest` → `Draft.OutputHookResponse`)
- `OnAgentShutdown` (`Draft.AgentShutdownRequest` → `Draft.AgentShutdownHookResponse`)

Each handler has signature `(TRequest request, CancellationToken ct) => Task<TResponse>`
and accepts an optional `BindingOptions`.

### Generated response factories

Every generated hook response type exposes `Allow()` and `Deny(reason, message?)`.
The seven liftable points (all points except `agent_shutdown`) also expose
`Escalate(reason, message?, approval?)`, and the six transformable points
expose whole-target transform factories:

| Interception point | Response type | Factories |
| --- | --- | --- |
| `agent_startup` | `Draft.AgentStartupHookResponse` | `Allow()`, `Deny(reason, message?)`, `Escalate(reason, message?, approval?)` |
| `input` | `Draft.InputHookResponse` | `Allow()`, `Deny(reason, message?)`, `Escalate(reason, message?, approval?)`, `TransformInput(Draft.Input)` |
| `pre_model_call` | `Draft.PreModelHookResponse` | `Allow()`, `Deny(reason, message?)`, `Escalate(reason, message?, approval?)`, `TransformMessages(Draft.Message[])` |
| `post_model_call` | `Draft.PostModelHookResponse` | `Allow()`, `Deny(reason, message?)`, `Escalate(reason, message?, approval?)`, `TransformResponse(Draft.Response)` |
| `pre_tool_call` | `Draft.PreToolHookResponse` | `Allow()`, `Deny(reason, message?)`, `Escalate(reason, message?, approval?)`, `TransformArgs(Draft.JsonObject)` |
| `post_tool_call` | `Draft.PostToolHookResponse` | `Allow()`, `Deny(reason, message?)`, `Escalate(reason, message?, approval?)`, `TransformValue(JsonElement)` |
| `output` | `Draft.OutputHookResponse` | `Allow()`, `Deny(reason, message?)`, `Escalate(reason, message?, approval?)`, `TransformOutput(Draft.Output)` |
| `agent_shutdown` | `Draft.AgentShutdownHookResponse` | `Allow()`, `Deny(reason, message?)` |

Transforms in the draft specification replace the **whole target member**, not
individual JSON paths:

```csharp
var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((request, _) => Task.FromResult(
        Draft.PreToolHookResponse.TransformArgs(new Draft.JsonObject
        {
            ["query"] = JsonSerializer.SerializeToElement("redacted"),
        })))
    .OnPostToolCall((request, _) => Task.FromResult(
        Draft.PostToolHookResponse.TransformValue(
            JsonSerializer.SerializeToElement("redacted"))))
    .Build();
```

`TransformValue` clones its `JsonElement` (including JSON `null`), so any
backing `JsonDocument` can be disposed before the handler returns. Runtime
schema and semantic validation still run on every factory-created response.

### Reusable per-point interfaces

For reusable or DI-managed policies, implement only the generated per-point
interfaces you need:

- `Draft.IAgentStartupHook` (`OnAgentStartupAsync`)
- `Draft.IInputHook` (`OnInputAsync`)
- `Draft.IPreModelCallHook` (`OnPreModelCallAsync`)
- `Draft.IPostModelCallHook` (`OnPostModelCallAsync`)
- `Draft.IPreToolCallHook` (`OnPreToolCallAsync`)
- `Draft.IPostToolCallHook` (`OnPostToolCallAsync`)
- `Draft.IOutputHook` (`OnOutputAsync`)
- `Draft.IAgentShutdownHook` (`OnAgentShutdownAsync`)
- `Draft.IInterceptor` (composes all eight interfaces)

Register an instance with `AddHook(hook, options?)`. `AddHook` binds every
implemented interface in specification order using the same `BindingOptions`,
and throws `ArgumentNullException` if `hook` is `null` or `ArgumentException`
if it implements none of the eight interfaces:

```csharp
sealed class EgressGuard : Draft.IPreToolCallHook, Draft.IPostToolCallHook
{
    public Task<Draft.PreToolHookResponse> OnPreToolCallAsync(
        Draft.PreToolCallRequest request, CancellationToken cancellationToken = default) =>
        Task.FromResult(request.ToolCall.Name == "send_email"
            ? Draft.PreToolHookResponse.Deny("egress_blocked")
            : Draft.PreToolHookResponse.Allow());

    public Task<Draft.PostToolHookResponse> OnPostToolCallAsync(
        Draft.PostToolCallRequest request, CancellationToken cancellationToken = default) =>
        Task.FromResult(Draft.PostToolHookResponse.Allow());
}

var emitter = HookEmitter.CreateBuilder()
    .AddHook(new EgressGuard(), new BindingOptions { Name = "egress-guard" })
    .Build();
```

### Advanced verdict metadata

When a policy needs warnings, offline-verifiable evidence, liftable-deny
approval metadata, or result labels, construct the generated verdict object
directly:

```csharp
// Allow with warnings and result labels
var advisory = new Draft.PreToolHookResponse
{
    Verdict = new Draft.AllowVerdict
    {
        Warnings = [new() { Reason = "quota_80_percent", Message = "80% of call budget used" }],
        ResultLabels = ["external_egress"],
    },
};

// Liftable deny with approval block and evidence
var escalate = new Draft.PreToolHookResponse
{
    Verdict = new Draft.DenyVerdict
    {
        Reason = "transfer_requires_approval",
        Message = "Requires operator approval.",
        Approval = new Draft.JsonObject
        {
            ["scope"] = JsonSerializer.SerializeToElement("wire_transfer"),
        },
        Evidence = new Draft.Evidence
        {
            Artefact = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            VerificationPointers = new Draft.VerificationPointers
            {
                ["policy"] = "https://example.invalid/policies/wire-transfer",
            },
        },
    },
};
```

See [Verdicts](../concepts/verdicts.md) for the verdict validation rules
(reserved `host_error:` / `host_warning:` prefixes and the 10,240-byte
canonical evidence cap).

### Low-level `IHookInterceptor` and HTTP adapters

Every typed delegate and interface binding adapts down to `IHookInterceptor`.
Implement `IHookInterceptor` (or pass a `Func<HookCall, CancellationToken, Task<HookOutcome>>`
delegate to `Use`) for untyped, multi-point, or bridge interceptors. Use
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
        Draft.InterceptionPoint.PreToolCall,
        Draft.InterceptionPoint.PostToolCall)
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
var request = new Draft.PreToolCallRequest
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

Draft.PreToolHookResponse response = await guard.OnPreToolCallAsync(request);
// Assert response.Verdict is Draft.DenyVerdict { Reason: "egress_blocked" }
```

## Composition, mode, timeouts, and failure posture

`HookEmitterBuilder` defaults to the specification baseline:
`Draft.Mode.Enforce`, `Draft.CompositionProfile.SequentialFirstDeny` with
`Draft.OnApproval.Stop`, `Draft.ConflictResolution.Deny`, a 5-second timeout,
`Draft.OnError.Deny`, and `Draft.ToolSeamHostError.Continue`.

```csharp
var emitter = HookEmitter.CreateBuilder()
    .WithComposition(
        Draft.CompositionProfile.SequentialFirstDeny,
        onApproval: Draft.OnApproval.Resume)
    .WithMode(Draft.Mode.Enforce)
    .WithTimeouts(
        interceptor: TimeSpan.FromSeconds(2),
        approvalResolver: TimeSpan.FromSeconds(30))
    .WithDefaultOnError(Draft.OnError.Deny)
    .WithToolSeamPosture(Draft.ToolSeamHostError.Continue)
    .OnControlFailure(notice =>
        Console.WriteLine($"control failed [{notice.Binding} at {notice.InterceptionPoint}]: {notice.Reason}"))
    .AddHook(
        new EgressGuard(),
        new BindingOptions
        {
            Name = "egress-guard",
            Timeout = TimeSpan.FromMilliseconds(500),
            OnError = Draft.OnError.Continue,
        })
    .Build();
```

Key behaviors:

- **Composition (`WithComposition`)**: Supports `SequentialFirstDeny` (knob:
  `onApproval` = `Stop` | `Resume`), `SequentialRunAll`, `ParallelStrictest`
  (knob: `onTransformConflict` = `Deny` | `Approval`), and `ParallelUnanimous`
  (knob: `onDisagreement` = `Deny` | `Approval`). Each profile consults only
  its own knob.
- **Enforcement mode (`WithMode`)**: In `Draft.Mode.EvaluateOnly`, transforms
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
  `OnError = Draft.OnError.Continue` substitutes an `allow` carrying a
  `HostErrors.ControlFailedWarning` (`host_warning:control_failed`) warning for
  continuable failures (timeouts, unhandled exceptions, `HookOutcome.Failed`,
  invalid verdicts) **only when `OnControlFailure` is registered and succeeds**.
  Without a notifier — or if the notifier throws — the fail-closed deny stands.
  Caller cancellation (`CancellationToken` canceled or `HookOutcome.Cancelled`)
  is never continuable. `ControlFailureNotice` carries `Index`, `Binding`,
  `Reason`, `Message`, and `InterceptionPoint`.
- **Tool-seam posture (`WithToolSeamPosture`)**: Configures
  `emitter.ToolSeamPosture` (`Draft.ToolSeamHostError.Continue` or `Terminate`)
  for host adapters handling tool-seam host errors.
- **Binding names (`BindingOptions.Name`)**: Payload-free label of 1–128 UTF-8
  bytes recorded in `InterceptionRecord.Verdicts[].Name` and
  `ControlFailureNotice.Binding`.

## Approval seam and context identity

### Approval resolver and redactor

Return `Escalate(reason, message?, approval?)` from a hook to produce a
liftable deny (a `DenyVerdict` with a non-null `Approval` block). Register an
approval resolver with `WithApprovalResolver` using a `Draft.IApprovalResolver`
implementation, a typed delegate, or a wire-level `IRawApprovalResolver`:

```csharp
sealed class OperatorResolver : Draft.IApprovalResolver
{
    public Task<Draft.ApprovalResolution> OnResolveAsync(
        Draft.ApprovalRequest request, CancellationToken cancellationToken = default)
    {
        // Approve, Reject, and Unresolved echo request.ContextIdentity automatically.
        return Task.FromResult(request.Approve("approved_by_operator", "Approved after review."));
    }
}

var emitter = HookEmitter.CreateBuilder()
    .OnPreToolCall((call, _) => Task.FromResult(
        call.ToolCall.Name == "wire_transfer"
            ? Draft.PreToolHookResponse.Escalate("transfer_requires_approval", "Requires operator approval.")
            : Draft.PreToolHookResponse.Allow()))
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
- `WithApprovalResolver` accepts a `Draft.IApprovalResolver`, an inline
  `Func<Draft.ApprovalRequest, CancellationToken, Task<Draft.ApprovalResolution>>`
  delegate, or a raw `IRawApprovalResolver` (`ResolveAsync(JsonObject, CancellationToken)`).
- The approval seam is consulted only in `Draft.Mode.Enforce` and never at
  `Draft.InterceptionPoint.AgentShutdown`. With no resolver registered,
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

## Host declarations

Hosts can be configured declaratively from a draft `HostDeclaration` JSON
document, a file on disk, or a typed `Draft.HostDeclaration` instance.

1. Describe what your host supports with `HostSurface` (or use
   `HostSurface.Default`, which includes `ModelCalls`, `ToolCalls`,
   `ParallelToolCalls`, `MultiTurn`, `Int64Json`, `BigintJson`,
   `HostDeclaration`, and `Draft.ToolSeamHostError.Continue`).
2. Register named factories and runtime seams in a `HostRegistry`.
3. Optionally validate and resolve defaults without invoking factories via
   `HookEmitter.ValidateDeclaration` / `ValidateDeclarationFile`, then build
   the emitter with `HookEmitter.FromDeclaration` / `FromDeclarationFile` (or
   `FromDeclarationAsync` / `FromDeclarationFileAsync` when any kind uses an
   async factory).

A minimal valid `agent-hooks.json` requires only `"spec"`
(`"agent-hooks/draft"`) and `"bindings"`; all other members default to the
specification's fail-closed values:

```json
{
  "spec": "agent-hooks/draft",
  "configuration": {
    "approval": { "resolver": "operator" }
  },
  "bindings": [
    {
      "id": "document-policy",
      "kind": "example.document_policy",
      "config": { "permitted_collection": "public" }
    }
  ]
}
```

```csharp
var surface = new HostSurface(
    new HashSet<Draft.Capability>
    {
        Draft.Capability.HostDeclaration,
        Draft.Capability.ModelCalls,
        Draft.Capability.ToolCalls,
    },
    Draft.ToolSeamHostError.Continue);

var registry = new HostRegistry(surface)
    .AddHookKind(
        "example.document_policy",
        binding => new DocumentPolicy(binding.Config),
        validateConfig: binding =>
        {
            if (binding.Config?["permitted_collection"] is null)
                throw new InvalidOperationException("permitted_collection is required");
        })
    .AddKindAsync("example.remote_policy", async (binding, ct) => await RemotePolicy.ConnectAsync(binding.Config, ct))
    .AddIdentityProvider(new IdentityProvider("host-hash", ComputeHostIdentity))
    .AddApprovalResolver("operator", new OperatorResolver())
    .AddApprovalRedactor("strip-secrets", RedactContext)
    .OnControlFailure(notice => Console.WriteLine($"{notice.Binding}: {notice.Reason}"))
    .WithRecordSink(record => auditLog.Write(record));

try
{
    // Validate and inspect resolved defaults without instantiating factories:
    Draft.HostDeclaration resolved = HookEmitter.ValidateDeclarationFile("agent-hooks.json", registry);

    // Instantiate sync and async bindings:
    HookEmitter emitter = await HookEmitter.FromDeclarationFileAsync("agent-hooks.json", registry);
    Draft.HostDeclaration? active = emitter.Declaration;
}
catch (DeclarationException ex)
{
    Console.Error.WriteLine($"Declaration refused ({ex.Code}):");
    foreach (var finding in ex.Findings)
    {
        var path = finding.Pointer.Length == 0 ? "/" : finding.Pointer;
        Console.Error.WriteLine($"  {path}: {finding.Detail}");
    }
}
```

`HostRegistry` supports four kind registrations — `AddKind` (`IHookInterceptor`),
`AddHookKind` (typed hook implementing generated per-point interfaces),
`AddKindAsync`, and `AddHookKindAsync` — each accepting an optional
`validateConfig` callback. Each factory receives a
`BindingDefinition(Id, Kind, Config)` where `Config` is a deep clone of the
binding's `config` JSON value (defaulting to an empty JSON object).
`AddApprovalResolver` accepts a `Draft.IApprovalResolver`, a typed delegate, or
an `IRawApprovalResolver`. `FromDeclarationFile` / `ValidateDeclarationFile`
enforce BOM-less UTF-8 and a 1 MiB maximum document size
(`declaration_error:unreadable` on violation).

Declarations are validated in strict §7.7.6 stage order; a refused document
throws `DeclarationException` with `Code` set to `declaration_error:<class>`
(`unreadable`, `malformed`, `spec_unsupported`, `unknown_field`,
`invalid_field`, `inconsistent`, `surface_unsupported`,
`reference_unresolved`, `kind_unknown`, or `binding_rejected`) and
payload-free `Findings` carrying RFC 6901 JSON pointers.

### Wire tri-state with `AgentHooks.Contracts.Optional<T>`

Generated contract properties where JSON omission and explicit `null` have
distinct meanings use `AgentHooks.Contracts.Optional<T>`, exposing `IsDefined`,
`Value`, and an implicit conversion from `T`:

- `default` (`IsDefined == false`) omits the member during JSON serialization
  (for example, inheriting a default timeout). Accessing `Value` when
  `IsDefined` is `false` throws `InvalidOperationException`.
- `new Optional<T>(value)` (including `new Optional<T?>(null)`) sets
  `IsDefined == true` and emits the value or explicit JSON `null` on the wire
  (for example, an unbounded timeout or `identity_provider: null`).

`Optional<T>` is used on `TimeoutsConfig` (`InterceptorMs`,
`ApprovalResolverMs`), `Binding.TimeoutMs`, `Binding.Config`,
`Configuration.IdentityProvider`, and `InterceptionRecord.DecidedBy` (as well
as `ApprovalConfig.Resolver`, `ApprovalConfig.Redactor`, and
`RecordsConfig.MaxBuffered`).

## Host obligations, DI, and NativeAOT

`HookEmitter` evaluates policies and emits records, while the surrounding host
owns the following runtime obligations:

- **Monotonic `Sequence`:** Assign a strictly increasing `Sequence` starting at
  `0` on `agent_startup` across every interception point within a `Session.Id`,
  including consuming the next sequence number when calling
  `RecordHostFailure`. `HookEmitter` is stateless per emission and does not
  generate or track sequence numbers.
- **Verbatim RFC 3339 `Timestamp`:** Supply an RFC 3339 UTC timestamp string
  (for example `DateTimeOffset.UtcNow.ToString("O")`) and preserve it verbatim:
  `jcs-sha256` hashes required request members including `timestamp` verbatim,
  so reformatting the same instant changes `input_identity`,
  `enforced_identity`, and approval `context_identity`.
- **`ResultLabels` (§5.4):** When `result.Proceeds` is `true`, persist
  `result.Verdict.ResultLabels` alongside the data produced at that point (tool
  result, model response, output) and resurface them as
  `extensions.<interceptor-namespace>.source_labels` on downstream hooks whose
  payload derives from that data. Never persist `ResultLabels` when
  `result.Proceeds` is `false`.
- **Enforcing `emitter.ToolSeamPosture`:** `emitter.ToolSeamPosture` exposes
  the configured `Draft.ToolSeamHostError` (`Continue` or `Terminate`), which
  the host loop must enforce when a `host_error:*` deny occurs at
  `pre_tool_call` or `post_tool_call`.
- **DI singleton lifetime:** `HookEmitter` is immutable and thread-safe. Build
  it once at startup and register it as a singleton
  (`services.AddSingleton(emitter)` or `services.AddSingleton<HookEmitter>(...)`)
  rather than rebuilding per request or turn.
- **NativeAOT and trimming posture:** `ResponsibleAI.AgentHooks` currently
  relies on `JsonSchema.Net` and reflection-based `System.Text.Json`
  serialization (`ContractSerializer`), and is not currently NativeAOT- or
  trimming-compatible.
