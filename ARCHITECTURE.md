# Architecture

## Managed C# runtime

`sdk/csharp` (NuGet package `ResponsibleAI.AgentHooks`) is the only
SDK. It implements every primitive directly in managed .NET 8, with no
native-library dependency, pinned against the shared golden fixtures
and conformance suites:

| §    | Primitive | Symbol |
| ---- | --------- | ------ |
| 10.2 | Canonical JSON (RFC 8785) | `Jcs.Canonicalize` |
| 10.2 | Context identity (jcs-sha256 provider, fail-closed I-JSON domain) | `Jcs.ContextIdentity` |
| 5    | Verdict wire validation | `Verdicts` |
| 7.3/7.5 | Multi-verdict aggregation (severity, unions, conflicts) | `HookEmitter.Dispatch` |
| 10.3 | Record assembly | `HookEmitter.Dispatch` |

The C# SDK is draft-only and built on `AgentHooks.Contracts` (bundled in the
single `ResponsibleAI.AgentHooks` package), generated from
TypeSpec using emitter-framework and Alloy. Requests and verdicts flow through
the engine as wire JSON (`JsonObject`); the generated records, interfaces and
request types are the typed edge (`HookEmitterBuilder.OnPreToolCall(...)`,
`HookEmitter.EmitAsync<TRequest>`). Request, response, approval and declaration
validation use the embedded generated JSON Schemas with JsonSchema.Net;
RFC 8785/identity (`Jcs`), composition (`HookEmitter.Dispatch`), verdict
checks (`Verdicts`) and declaration staging (`Declarations`) are handwritten.
The CTK runner and reference harness live in `AgentHooks.Conformance`.

The Python, TypeScript, Rust and Go SDKs, and the Rust core and FFI
bindings they shared, were removed for now.

## TCB surface

The security primitives: canonical JSON + context identity (§10), the
§5 verdict gate, severity aggregation, transform application (§5.2),
record assembly and the payload-free projection (§10.3), the per-profile
dispatch loops (§7.4–§7.5 fold, short-circuit, snapshot isolation),
approval-seam consultation and substitution (§7.6, §9), timeout
enforcement, the §7.3 union application on substitution paths, and the
CTK engine. The pin is the CTK — the composition vectors assert
wire-shaped records (combined verdict, `decided_by`, `verdicts[]`,
`fold_truncated`, `resolved_by`), so a divergence from the specification
fails the SDK's self-test. Identity golden vectors additionally pin
canonical bytes and hashes. (AH-CTK-104's `verdicts[]` assertions caught
exactly such a drift during development.)

## Latency budget

The emitter sits on the critical path of every model and tool call.
Budget (allow path, `sequential/first_deny`, jcs-sha256 provider, per
emission, excluding interceptor bodies):

| Context size | Interceptors | Budget |
| --- | --- | --- |
| ≤1 KiB | 1 | < 50 µs |
| ≤100 KiB | 5 | < 2 ms |
| ≤1 MiB | 10 | < 20 ms |

Dominated by canonicalization+hash of the payload (once per emission on
the allow path when no transform folded). Numbers are targets on
commodity x86-64; CI does not gate on them (shared-runner variance
makes threshold gates flaky), and the .NET SDK has no benchmark suite yet.

## Golden vectors

`conformance/golden/identity.json` is a committed fixture, generated
from the former Rust core. Its generator was removed with that core;
the fixture is frozen until an equivalent generator exists.
The managed C# SDK asserts the fixtures in `JcsTests`.

## Design decisions

Contract-level decisions are made through written proposals under
[`docs/proposals/`](docs/proposals/README.md) (P-001..P-004 to date:
verdict algebra, composition profiles, identity provider seam). The
proposal README defines which change classes require one.
