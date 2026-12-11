# agent-hooks (Go SDK)

Go implementation of
[AGENT-HOOKS-0.1](https://github.com/responsibleai/agent-hooks/blob/main/spec/0.1/AGENT-HOOKS-0.1.md)
over the canonical Rust core (`libagent_hooks_ffi` via cgo):
interception points, `AgentContextBuilder`, `Verdict` types,
host-side `InterceptionEmitter` with the four composition profiles,
the identity-provider seam, and the CTK runner.

> **Trust model.** agent-hooks is a *cooperative contract*, not a security
> boundary: the host framework is fully trusted, interceptors run in-process
> with full data access, and no complete-mediation claim is made. Read
> [SECURITY.md](https://github.com/responsibleai/agent-hooks/blob/main/SECURITY.md)
> and [spec §1.4](https://github.com/responsibleai/agent-hooks/blob/main/spec/0.1/AGENT-HOOKS-0.1.md#14-trust-model-and-non-goals)
> before relying on it.

```bash
# Module path: github.com/responsibleai/agent-hooks/sdk/go
# (private repo — requires a Rust toolchain to build the native lib)
git clone https://github.com/responsibleai/agent-hooks && cd agent-hooks
bash sdk/go/dev.sh build:native
# Set CGO_LDFLAGS and the platform loader path as described below.
cd sdk/go && CGO_ENABLED=1 bash ./dev.sh build
```

## Usage

```go
import "github.com/responsibleai/agent-hooks/sdk/go/agenthooks"

// The host names the specification version it runs under, here 0.1;
// agenthooks.SpecVersionDraft selects the draft. There is no default.
e := agenthooks.NewInterceptionEmitter(agenthooks.SpecVersion01, agenthooks.Enforce, nil)
e.Register(myPolicy{}) // implements Intercept(ctx, AgentContext) (Verdict, error)
b := agenthooks.NewAgentContextBuilder(agenthooks.SpecVersion01, "my-agent", "my-fw", "s-1")

ctx := b.PreToolCall("tc-1", "http_get", map[string]any{"url": url})
rec, err := e.EmitUnchecked(context.Background(), ctx)
if err != nil { /* infrastructure error */ }
if !rec.Proceeds() { /* surface rec.Verdict.Reason as a tool error */ }
// proceed with ctx["tool_call"].(map[string]any)["args"] (post-transform)
```

`agenthooks.Warn(..)` / `agenthooks.Escalate(..)` are the §5
constructor shortcuts. Interceptor/resolver panics are recovered and
fail closed (§6.3). **Value-domain note (spec §4.4):** decode JSON
carrying 64-bit integers with `json.Number` — default `any`
decoding rounds beyond 2^53 exactly like JavaScript.

### Failure handling

Every registration fails closed by default: a raise or panic, a
timeout or an invalid verdict becomes a `host_error:*` deny in that
interceptor's slot (§6.3), and cancellation, approval, context and
transform failures, `no_interceptor` and an explicit deny always do.
A host may mark one registration best effort with
`RegisterWithOptions(i, RegistrationOptions{Name: "defender", OnError: agenthooks.OnErrorContinue})`,
or with `on_error: "continue"` on a binding or as the
`configuration.failure.on_error` default of a 1.1 declaration; the
emitter then substitutes an allow carrying `host_warning:control_failed`
in that slot, records the reason as `verdicts[].substituted_for`, and
tells the principal through the `SetControlFailureNotifier` callback
(the registry's `ControlFailureNotifier` on the declaration path),
without which such a registration or document is refused (§6.3.1).
An interceptor that owns external work implements `ManagedInterceptor`:
it receives the resolved bound and reports a typed `ManagedTimeout()`,
`ManagedCancelled()` or `ManagedFailed(..)` outcome instead of being cut
off by the emitter's timer.

## Host declaration

A host can load its configuration, declared surface and interceptor
bindings from a host declaration document (spec section 7.7) instead of
calling the setters. The document is a versioned contract of its own,
`agent-hooks-declaration/1.1` under the draft and 1.0 under 0.1 (a 1.0
document loads under both), separate from the wire version the document
names in its required `spec` member. The module exports
`agenthooks.DeclarationVersion`, `agenthooks.SupportedDeclarationVersions`
and `DeclarationVersionsFor(spec)`, beside `agenthooks.SupportedSpecVersions`
and the wire strings `agenthooks.SpecVersion01` and
`agenthooks.SpecVersionDraft`, the specification versions it supports;
`DeclarationVersions()` reads the core's values.

The host registers in code what a document may reference: its surface,
kind resolvers (one Go func per binding kind), custom identity
providers, approval resolvers and redactors. A document that names
anything the registry does not hold is refused at load, before any
emission.

```go
surface := agenthooks.DefaultHostSurface().
	WithPoints(agenthooks.PreToolCall, agenthooks.PostToolCall).
	WithCapabilities("tool_calls")

reg := agenthooks.NewHostRegistry(surface)
if err := reg.Kind("com.example.egress", func(config json.RawMessage, ctx agenthooks.BindingContext) (agenthooks.Interceptor, error) {
	return newEgress(config) // validates its own config; never echoes it in errors
}); err != nil {
	return err
}
if err := reg.ApprovalResolver("operator-queue", queue); err != nil {
	return err
}

// Three construction paths, one loader, the same records:
e, err := agenthooks.NewInterceptionEmitterFromDeclarationPath("agent-hooks.declaration.json", reg)
e, err = agenthooks.NewInterceptionEmitterFromDeclarationJSON([]byte(text), reg)
decl, err := agenthooks.NewDeclarationBuilder(agenthooks.SpecVersion01).
	Composition(agenthooks.StrictestComposition("")).
	ApprovalResolver("operator-queue").
	Bind("egress", "com.example.egress", map[string]any{"allow_hosts": []string{"internal.example"}},
		agenthooks.BindAt(agenthooks.PreToolCall, agenthooks.Output)).
	Build()
if err != nil {
	return err
}
e, err = agenthooks.NewInterceptionEmitterFromDeclaration(decl, reg)
```

A refusal is a `*agenthooks.DeclarationError` with `Class`,
`Findings` (JSON pointer and detail) and, for an unsupported version,
`Accepted`; `errors.As` recovers it and `Code()` gives the namespaced
class (`declaration_error:unknown_field`). Steps 2 to 10 of the load
pipeline run in the Rust core, so Go reports the same class for a
document as every other SDK. A document a kind resolver refuses is
`declaration_error:binding_rejected`.

An emitter built from a declaration is sealed: the setters return
`agenthooks.ErrEmitterSealed` (or panic where their signature has no
error), and `Timeout` is read-only. `Declaration()` returns the
resolved form; its `CanonicalJSON()` is the same string for the path,
JSON and code paths. Every record such an emitter writes carries
`declaration` with the document's own version; records from an emitter
configured in code carry no such member. Bindings run per point:
`RegisterAt` offers the same per-point binding in code, and
`interceptors_registered`, `verdicts[].index` and `decided_by` count
the interceptors bound at the emitted point.

## Local development

The repository's `dev.sh` commands need Bash, Go, Rust and a C toolchain,
not Node.js or pnpm. From the repository root:

```bash
bash sdk/go/dev.sh build:native
export CGO_ENABLED=1
export CGO_LDFLAGS="-L$(pwd)/sdk/rust/target/release -lagent_hooks_ffi"
# Set the loader path for your OS (see Native library deployment below).
export LD_LIBRARY_PATH="$(pwd)/sdk/rust/target/release"   # Linux
export DYLD_LIBRARY_PATH="$(pwd)/sdk/rust/target/release" # macOS
bash sdk/go/dev.sh lint
bash sdk/go/dev.sh test -v
bash sdk/go/dev.sh test:draft -v
```

`build:native` uses the pinned Rust workspace toolchain and accepts Cargo
arguments, such as `--target <triple>`. For Windows, use Git Bash and
`--target x86_64-pc-windows-gnu` with a matching GNU C toolchain; point
`CGO_LDFLAGS` and `PATH` at `sdk/rust/target/<triple>/release`.
`build` runs `go build ./...`; `test` builds and runs all tests except
`TestDraftSuite*`, matching required CI and release. `test:draft` runs
only that advisory draft suite. `lint` checks gofmt and runs go vet.
CI, release and CodeQL call these same commands, leaving platform loader
configuration to the caller. Standalone consumers can continue to use
`cargo build`, `go build` and `go test` directly.

## Native library deployment

The Go SDK links `libagent_hooks_ffi` via cgo. Build-time and run-time
are separate concerns:

```bash
# Build time (compile + link)
export CGO_ENABLED=1
export CGO_LDFLAGS="-L/path/to/agent-hooks/sdk/rust/target/release -lagent_hooks_ffi"
go build ./...

# Run time (dynamic loader must find the library)
# Linux:   export LD_LIBRARY_PATH=/path/to/sdk/rust/target/release
# macOS:   export DYLD_LIBRARY_PATH=/path/to/sdk/rust/target/release
# Windows: add the directory to PATH
```

To avoid the run-time variable on Linux, bake an rpath at link time:
`CGO_LDFLAGS="-L... -lagent_hooks_ffi -Wl,-rpath,/opt/agent-hooks/lib"`.
A missing library fails at process start with a loader error naming
`libagent_hooks_ffi` — deployment, not code. Cross-compiling requires a
Rust target + C toolchain for the same triple; build the cdylib with
`cargo build --release --target <triple> -p agent-hooks-ffi` first.
