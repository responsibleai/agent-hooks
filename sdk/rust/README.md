# agent-hooks (Rust)

Canonical implementation of
[AGENT-HOOKS-0.1](https://github.com/responsibleai/agent-hooks/blob/main/spec/0.1/AGENT-HOOKS-0.1.md).
The `core/` crate (`agent-hooks-sdk` on crates.io, lib name
`agent_hooks`) implements every contract primitive — canonical JSON,
context identity, verdict validation, transform application,
composition aggregation — and is also a full Rust host SDK. The
`ffi/` crate exposes the C ABI (`libagent_hooks_ffi`) that the
Python, TypeScript, and Go wrappers bind.

> **Trust model.** agent-hooks is a *cooperative contract*, not a security
> boundary: the host framework is fully trusted, interceptors run in-process
> with full data access, and no complete-mediation claim is made. Read
> [SECURITY.md](https://github.com/responsibleai/agent-hooks/blob/main/SECURITY.md)
> and [spec §1.4](https://github.com/responsibleai/agent-hooks/blob/main/spec/0.1/AGENT-HOOKS-0.1.md#14-trust-model-and-non-goals)
> before relying on it.

```bash
cargo add agent-hooks-sdk
```

## Opt-in `agent-hooks/0.8` contracts and runtime (`v08` feature)

The `0.8.0-beta.1` candidate requires Rust 1.88 or later. Once it is
published to crates.io, opt into Spec 0.8 with:

```bash
cargo add agent-hooks-sdk@0.8.0-beta.1 --features v08
```

The `v08` Cargo feature (off by default, leaving the `0.1` SDK, FFI, Python,
TypeScript, and Go bindings untouched) exposes the flat public namespace
[`agent_hooks::v08`](core/src/v08/mod.rs), generated from the edition pinned by
`[workspace.metadata.agent-hooks].spec_version` in [`Cargo.toml`](Cargo.toml)
(`0.8`).

It provides:

- wire structs, tagged unions (`AgentContext`, `ApprovalResolution`, `Surface`,
  per-point verdict unions), open and closed enums, `PayloadTimestamp`, and
  raw-token-preserving `Json` with strict Serde codecs (rejecting duplicate keys,
  unpaired surrogates, collisions with `additional`, and nesting deeper than 127);
- ergonomic response factories (`allow()`, `deny(reason)`, `escalate(reason)`
  omitted on `AgentShutdownHookResponse`, whole-target `transform_*` factories,
  fluent `.with_*` builders) and `ApprovalRequest::{approve, reject, unresolved}`;
- per-point `#[async_trait]` hook traits, composite `Interceptor`,
  `ApprovalResolver`, and blanket `Arc<T>` / `Box<T>` forwarding impls;
- §3/§5/§10.2 `InterceptionPointMetadata` (`points.rs`);
- zero-dependency raw-wire schema validation (`validate_wire_json`,
  `ValidateWire::{validate_wire, from_wire_json, to_wire_json}`,
  `ValidationError`, `WireJsonError`) and schema-directed `sanitize_pointer`;
- `HookEmitter` for typed and raw dispatch. In `parallel/strictest`, two winning
  transforms conflict even if their replacements are identical. A raw liftable
  deny at `agent_shutdown` is recorded without consulting the approval handler;
- Spec 0.8 §7.7 host declaration loader (`HostSurface`, `HostRegistry`,
  `ResolvedDeclaration`, `DeclarationError`, `BindingDefinition`, `RawInterceptor`,
  `TypedHook`, and `HookEmitter::{validate,from}_declaration*`) with full §7.7.6
  staged refusal ordering, three-path equivalence, sanitized pointers, and sealing.

Plain `serde_json::{from_str, to_string}` calls run structural codecs (required
members, fixed literals, numeric bounds, duplicate keys, depth <= 127, and
prohibited keys) and do not replace full schema validation (patterns, string
lengths, list constraints, RFC 3339 timestamps, and `InterceptionRecord` `allOf`
rules) or grant runtime policy authority. Use `ValidateWire::from_wire_json` /
`to_wire_json` / `validate_wire` for full schema-checked JSON interop.

Imperative `v08` bindings deny on failure unless each explicitly sets
`BindingOptions::on_error` to `Continue` and a notifier confirms delivery.
Declaration bindings can inherit their document's failure posture. Emitter-owned
numeric deadlines require `tokio-timeout` (with a time-enabled Tokio runtime) or
`with_timeout_timer`; a fault in either timer never substitutes an allow.
Managed raw bindings receive the resolved deadline and report timeout or
cancellation only after cleanup. Ordinary typed bindings use the emitter's timer.

Imperative emitters return each audit record and deliver it to any configured
sink without retaining a copy by default. Call `with_max_buffered_records` to
opt in; declarations use `configuration.records.max_buffered` and its spec
default. Declaration kind validators and factories receive canonical JSON config
so equivalent declarations run identically, while the resolved declaration
keeps the original config JSON.

In `sequential/first_deny`, a lone `allow` keeps its full evidence in the
host verdict. The audit record keeps only `artefact` and
`verification_pointers`, and `decided_by` is `null`.

Regenerate the contracts from the pinned TypeSpec edition with `pnpm generate`
(or `pnpm --filter @agent-hooks/sdk-rust run generate`). See the
[Rust contract emitter documentation](../../emitters/README.md#rust-contracts-spec_version-pin).

Run the numbered 0.8 conformance suite from `sdk/rust` with
`cargo test --locked -p agent-hooks-conformance`. The unpublished test crate
drives the public SDK as a buffered host: only the four `incremental_output`
vectors are capability-skipped.

## Host usage

```rust
use agent_hooks::{AgentContextBuilder, EnforcementMode, InterceptionEmitter, SpecVersion, Verdict};

// Every emitter and builder names its specification version;
// SpecVersion::Draft selects the draft. There is no default.
let mut emitter = InterceptionEmitter::new(SpecVersion::V0_1, EnforcementMode::Enforce, None);
emitter.register(Box::new(my_interceptor));
let mut builder = AgentContextBuilder::new(SpecVersion::V0_1, "my-agent", "my-fw", "s-1");

let mut ctx = builder.pre_tool_call("tc-1", "http_get", serde_json::json!({"url": url}));
match emitter.emit(&mut ctx).await {
    Ok(record) => { /* proceed with ctx["tool_call"]["args"] (post-transform) */ }
    Err(blocked) => { /* surface blocked.record.verdict.reason as a tool error */ }
}
```

Interceptors implement `Interceptor::intercept(&AgentContext) -> Verdict`;
`Verdict::warn(..)` / `Verdict::escalate(..)` are the §5 constructor
shortcuts. The CTK runner and reference harness live behind the `ctk`
feature; timeouts are host-owned (see the `emitter` module docs).

### Failure posture (`on_error`)

Every registration fails closed by default: a raise or panic, a timeout
or a §5-invalid return value becomes a `host_error:*` deny in that
registration's slot (spec section 6.3). A registration can instead be
best effort. `RegistrationOptions { on_error: OnError::Continue, .. }`
makes the host substitute an allow carrying the warning
`host_warning:control_failed` (message `<binding>: <host_error reason>;
host continued`), record the underlying reason on
`verdicts[].substituted_for`, and tell the principal through the
emitter's control failure notifier. Nothing else is covered: context
failures, cancellation, transform failures, approval failures,
`no_interceptor` and an explicit deny never continue.

```rust
use agent_hooks::{ControlFailureNotice, OnError, RegistrationOptions};

// The notifier comes first: a continue registration without one is a
// RegistrationError, so a silent continuation cannot be configured.
emitter.set_control_failure_notifier(|n: &ControlFailureNotice| {
    tell_the_user(&n.message); // "<binding>: host_error:...; host continued"
});
emitter.register_with_options(Box::new(best_effort_scanner), RegistrationOptions {
    name: Some("scanner".into()),
    on_error: OnError::Continue,
    ..RegistrationOptions::default()
})?;
```

An interceptor that runs external work (a process, an HTTP call) can
own its deadline instead of being wrapped in the emitter's timer:
implement `ManagedInterceptor`, whose `intercept_managed(ctx, bound)`
receives the resolved bound and reports a `ManagedInterceptorOutcome`
(`Verdict`, `Timeout` after cancelling and cleaning up the work,
`Cancelled`, `Failed`). Register it with `register_managed`, or through
a declaration with `HostRegistry::managed_kind`. A cancelled outcome is
never a timeout and never continues.

Golden identity vectors pin byte-identical canonicalization across all
five SDKs: `cargo test --workspace --all-features`.

## Host declaration

A host can load its configuration, declared surface and interceptor
bindings from a host declaration document (spec section 7.7) instead of
calling the setters. The document is a versioned contract of its own,
`agent-hooks-declaration/1.1`, separate from the wire version; the
loader also accepts `1.0`, whose documents keep their meaning. The
document's `spec` member names the specification version it is read
by: `agent-hooks/0.1` accepts 1.0, `agent-hooks/draft` accepts 1.0 and
1.1. The crate exports `DECLARATION_VERSION` and
`SUPPORTED_DECLARATION_VERSIONS`, beside `SPEC_VERSION_0_1`,
`SPEC_VERSION_DRAFT` and `SUPPORTED_SPEC_VERSIONS`, the specification
versions whose contexts it accepts.
Version 1.1 adds two optional members: `configuration.failure.on_error`
(the document default, `deny` or `continue`) and `bindings[].on_error`
(one binding's own posture). A document in which any binding resolves
to `continue` is refused at load (`surface_unsupported`, before any kind
resolver runs) unless the registry holds a `control_failure_notifier`.
In code, `DeclarationBuilder::failure_on_error`
and `bind_with(.., BindingOptions { on_error, .. })` write the members.

The host registers in code what a document may reference: its surface,
kind resolvers (one closure per binding kind), custom identity
providers, approval resolvers and redactors. A document that names
anything the registry does not hold is refused at load, before any
emission.

```rust
use agent_hooks::{HostRegistry, HostSurface, InterceptionEmitter, InterceptionPoint};

let surface = HostSurface::sdk_default()
    .with_points([InterceptionPoint::PreToolCall, InterceptionPoint::PostToolCall])
    .with_capabilities(["tool_calls".to_owned()]);

let registry = HostRegistry::new(surface)
    .kind("com.example.egress", Box::new(|config, _ctx| {
        // Validates its own config; never echoes it in errors.
        Egress::from_config(config).map(|i| Box::new(i) as Box<dyn agent_hooks::Interceptor>)
    }))?
    .approval_resolver("operator-queue", Box::new(queue))?;

// Three construction paths, one loader, the same records:
let emitter = InterceptionEmitter::from_declaration_path("agent-hooks.declaration.json", &registry)?;
let emitter = InterceptionEmitter::from_declaration_json(&text, &registry)?;
let decl = agent_hooks::HostDeclaration::builder()
    .approval_resolver(Some("operator-queue"))
    .bind("egress", "com.example.egress", serde_json::json!({"allow_hosts": ["internal.example"]}),
        Some(&[InterceptionPoint::PreToolCall, InterceptionPoint::Output]), None)
    .build()?;
let emitter = InterceptionEmitter::from_declaration(decl, &registry)?;
```

A refusal is a `DeclarationError` with `class`, `findings` (JSON pointer
and detail) and, for an unsupported version, `accepted`; `code()` gives
the namespaced class (`declaration_error:unknown_field`). The same
checks run for Python, TypeScript and Go, since Python and TypeScript bind
this crate in-process and Go calls it through the C ABI; the managed C# SDK
implements them independently.

An emitter built from a declaration is sealed: `register`,
`register_at` and the setters panic. `declaration()` returns the
resolved form; its `canonical_json()` is the same string for the path,
JSON and code paths. Every record such an emitter writes carries the document's own
version, `declaration: "agent-hooks-declaration/1.1"` (or `1.0`);
records from an emitter configured with `new` and the setters carry no
such member. Bindings
run per point: `register_at` offers the same per-point binding in code,
and `interceptors_registered`, `verdicts[].index` and `decided_by`
count the interceptors bound at the emitted point. A numeric
`timeouts.interceptor_ms` is refused unless the `tokio-timeout` feature
is on, because the core cannot bound execution without it.

## Native artifact notes

Rust hosts consume the `agent-hooks-sdk` crate directly — no dynamic
library involved. The `ffi/` crate (cdylib `libagent_hooks_ffi`) exists
for the other native-backed SDKs; build it with
`cargo build --release -p agent-hooks-ffi` when developing against
Python/TypeScript/Go locally (their READMEs cover per-OS
placement).

Windows MSVC builds use the repository's `.cargo/config.toml` to enable
Control Flow Guard (CFG) instrumentation and linking with
`-C control-flow-guard=checks`. Run Cargo from this checkout or one of
its subdirectories so that Cargo discovers the configuration. Do not
replace it with `nochecks`, which emits metadata without runtime checks.
The setting does not change non-Windows targets or the GNU cgo build.
