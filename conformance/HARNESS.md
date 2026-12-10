# Implementing a CTK Harness

A **harness** is the ~100-line shim a framework author writes once so the
agent-hooks CTK can drive that framework through the conformance vectors. The
harness owns three responsibilities:

1. **Wire the scenario.** Inject the vector's mock model (a deterministic
   response script) and mock tools (a `name → args → return` lookup table)
   into the framework so a run is hermetic — no real LLM, no real I/O.
2. **Register the interceptor.** Attach the CTK-supplied `Interceptor` (a
   `ScriptedInterceptor` that records every `AgentContext` and replays the
   vector's `interceptor_script`) at every interception point the framework supports.
3. **Run and report.** Execute one agent session and return a `RunRecord`
   describing what happened.

The CTK runner handles everything else: loading vectors, building the
scripted interceptor/resolver, validating every recorded context against the full §4 envelope (required-core types plus per-point conditional fields — the same check the emitters run), and asserting
`expect`.

## Hosted response fixtures

`conformance/golden/interceptor-response.json` pins the decided P-006 response
parser in all five SDKs, separately from host CTK execution. Raw JSON cases cover
closed members, duplicates at every object level, nested Verdict semantics,
namespaced receipts, legacy root-receipt rejection and unsafe integer literals.
Invalid cases share the `host_error:verdict_invalid` code. `metadata_bounds`
describes generated extensions: each SDK expands `padding` into the value of
`extensions.provider.receipt.p`, optionally adds `extensions.second: {}` when
`second_provider` is true, checks the canonical byte count of the complete
extensions object, and checks acceptance.
This avoids embedding repeated 64 KiB strings in the golden file.

## Interface (per language)

The exact signature is defined per SDK. The Python shape is canonical:

```python
from agent_hooks import SPEC_VERSION_0_1, Interceptor, ApprovalResolver, EnforcementMode
from agent_hooks.ctk import Harness, Scenario, RunRecord, Capability

class MyFrameworkHarness(Harness):
    name = "my-framework"
    # The version the harness builds its emitter and contexts under.
    spec = SPEC_VERSION_0_1
    capabilities = {Capability.MODEL_CALLS, Capability.TOOL_CALLS}

    def setup(
        self,
        scenario: Scenario,
        interceptors: list[Interceptor],
        resolver: ApprovalResolver | None,
        mode: EnforcementMode,
        composition: CompositionConfig,
        identity_provider: str | None,
    ) -> None:
        # 1. Build a mock model from scenario.model_script
        # 2. Build mock tools from scenario.tools (record every invocation!)
        # 3. Construct your framework's agent with those mocks
        # 4. Register `interceptors` (in order) so they receive an
        #    AgentContext at every interception point
        # 5. Register `resolver` as the approval seam (if your framework
        #    supports lifting deny+approval verdicts)
        # 6. Set enforcement mode, the vector's composition profile
        #    (§7.2), and its identity provider ("jcs-sha256" or None,
        #    §10.1)
        ...

    async def run(self) -> RunRecord:
        # Execute one session with scenario.input. Catch InterceptionBlocked.
        # Return outcome, final_output, the tool-invocation log captured by
        # your mock tools, and — from your emitter — the per-emission
        # identity pairs and wire-shaped InterceptionRecords (§10.3; they
        # power expect.identities_equal and expect.records).
        ...

    def teardown(self) -> None:
        ...
```

Equivalent interfaces ship in `sdk/typescript/src/ctk/index.ts`,
`sdk/csharp/src/AgentHooks.Conformance/IHarness.cs`,
`sdk/go/conformance/harness.go`, and `sdk/rust/core/src/ctk.rs (`ctk` feature)`.

SDK CTK runs currently use `conformance/0.1/` and report against the
released `agent-hooks/0.1` contract. The separate
`conformance/draft/` suite tracks work on the next specification
version and is validated by repository CI. The `draft-tests` job
enforces that every vector in `conformance/draft/` validates against the
draft vector schema and the draft's generated hook schemas: an invalid
vector fails the job, and so does a failing .NET draft suite. Its other
SDK steps are advisory. The SDK steps run every draft
vector under the draft, including IDs also present in the released
suite, and do not block the required 0.1 SDK checks. The job also runs version-boundary and draft-only runtime unit
tests. Reference harnesses require an explicit specification version;
their committed declaration/1.0 document names `agent-hooks/0.1`, and
contexts follow the specification of the loaded emitter. A claim names a
released version, and every runner refuses a conformance report that names
`agent-hooks/draft` ([RUNNER.md](RUNNER.md)).

### Typed hook contract (draft suite)

The draft vector contract follows AGENT-HOOKS-DRAFT §5.
`conformance/schema/generated/vectors.schema.json` references the generated
schemas in `spec/draft/schema/generated` rather than copying them. Existing
vectors still need migration from the released format:

- An `interceptor_script` rule's `return` is the **complete hook
  response** `{verdict, extensions?}`, not a bare verdict. The vector
  schema validates it against the `<Hook>HookResponse` schema selected
  by the rule's `at` (for example `PreToolHookResponse` for
  `pre_tool_call`). The scripted interceptor returns it verbatim,
  including `extensions`.
- Transforms are whole-member replacements (§5.1.2.4): `{input}` at
  `input`, `{messages}` at `pre_model_call`, `{response}` at
  `post_model_call`, `{args}` at `pre_tool_call`, `{value}` at
  `post_tool_call`, `{output}` at `output`. `agent_startup` and
  `agent_shutdown` admit no transform. The legacy `{path, value}` form
  and the `$target`/`$policy_target` roots are not part of the draft.
- A negative rule sets `return_invalid: true`; its `return` is meant to
  fail the hook's response schema (a transform at a non-transform hook,
  a transform naming another hook's member, an unknown envelope member,
  a `host_warning:*` warning reason).
  The vector schema exempts a marked `return` from the per-hook check
  but does not verify that it is invalid.
  The host reports `host_error:verdict_invalid` and applies the binding's
  error posture (default `deny`; §6.3.1).
- Each recorded request is validated against the `<Hook>Request` schema
  for its interception point (`context_must_validate`, default true),
  not only the `AgentContext` union. Context assertions name request
  members (for example `tool_call.args.url`); the draft request has no
  `target`, `sequence`, or `session` members.
- `approval_script[].resolve.verdict` is an allow verdict (approve) or a
  deny verdict (reject), validated against the generated
  `ApprovalResolution` verdict shapes; `verdict_invalid: true` marks a
  deliberately invalid resolution verdict, which the vector schema
  exempts from that check without verifying that it is invalid.

## Mock model

`scenario.model_script` supplies one response per call to the mock model.
A denied `pre_model_call` does not consume a response. A harness that supports
the draft CTK capability `model_invocation_count` counts calls inside the mock
and returns the count in its run record, even if the host discards a response.
Hook emissions alone cannot tell whether the host made the call.

## Mock tools

`scenario.tools[].behavior` is a list of `{when_args?, return, is_error?}`
clauses evaluated top-down; the first whose `when_args` deep-equals the
invocation args (or has no `when_args`) wins. **Your mock MUST record every
invocation** `{name, args}` into a list the harness returns in
`RunRecord.tool_invocations` — this is how the CTK proves a `transform` was
actually honoured independently of what the host *reports* in
`post_tool_call`.

## Capabilities

Declare only what your framework actually does. A vector whose
`capabilities` are not a subset of yours is **skipped**, not failed. The
mandatory baseline is `{}` (lifecycle only: `agent_startup`, `input`,
`output`, `agent_shutdown`).

`int64_json` declares that your harness *language* can hold integers
beyond 2^53 from vector JSON losslessly (§4.4). JavaScript harnesses
omit it (`JSON.parse` rounds before any guard can run); Go harnesses
need `json.Number` decoding to claim it (see `sdk/go/conformance/runner.go`).

`bigint_json` is the stronger form: integer tokens beyond u64/i64
survive your JSON layer byte-faithfully (Python `int`, Go
`json.Number`, .NET `JsonNode`). Rust harnesses omit it — `serde_json`
coerces such literals to a double at load — which is exactly the
coercion class the core's raw-text scan (§10.2) exists to reject; see
`AH-CTK-091`.

`buffered_output` (§12.1a) is **declaration-only**: it defaults to
`true` (the host buffers caller-bound output until the `output`
combined verdict permits), and a host that streams to its caller
without buffering declares `buffered_output: false` in its surface and
claim. The CTK drives hosts with mocked I/O and cannot exercise
streaming egress, so no vector carries this capability — the
declaration exists to make the retraction limitation visible (§13.3).

`incremental_output` gates the `streaming/incremental` vector part
(`AH-CTK-110`–`AH-CTK-113`), which exercises the §12.1 exception's
accounting discipline against a mocked stream (see "Incremental
mediation" below). Declare it only when your host declares
`buffered_output: false` **and** mediates `post_model_call`
incrementally with watermark-gated release (declared exposure bound:
none — the posture ACS §18.1 calls `blocking`); the vectors pin that
posture's deterministic release points, so a host with a looser bound
does not declare the capability and skips the part. A buffering host
never declares it.

`host_declaration` (§7.7.9) declares that the host builds its emitter
from a host declaration document through the loader. It gates the
`declaration/load`, `declaration/bindings`, `declaration/refusal`,
`failure_posture/deny` and `failure_posture/continue` parts
(`AH-CTK-120` onwards). A harness that declares it implements
the declaration seam below; one that does not skips those
forty vectors with a stated reason. All five in-tree reference
harnesses (Rust, Python, TypeScript, .NET and Go) declare it and build
every emitter through the loader.

Non-finite floats (NaN/Infinity) and lone surrogates cannot be
expressed in a JSON vector at all — those §4.4 marshalling guards are
pinned by per-SDK unit tests, not vectors.

## Postures

Where the spec permits two host behaviors, the harness **declares**
which one its host implements and the runner selects the single
expected outcome for that declared surface — a vector never accepts
"either outcome", so a pass always attests one specific behavior.

`tool_seam_host_error: continue | terminate` (default `continue`)
declares what the host does with the run after a `host_error:*` deny
at `pre_tool_call`/`post_tool_call` (§6.2): `continue` surfaces a tool
error to the model and keeps the loop going; `terminate` means the
host's own semantics terminate the turn — the posture §6.2's "unless
the host's own semantics terminate the turn" clause permits. Vectors
whose run ends in such a deny carry `expect.run_outcome_by_posture`,
and the runner resolves it against this declaration (forwarded in the
run-record wire as `postures.tool_seam_host_error`).

Declare it per SDK convention: a `tool_seam_host_error` attribute
(Python), `toolSeamHostError` (TypeScript), the optional
`ToolSeamHostErrorDeclarer` interface (Go), the `ToolSeamHostError`
property (default interface member, .NET), or the
`tool_seam_host_error()` trait method (Rust). Omitting it declares
`continue` — the posture every in-tree reference harness implements.
The declaration belongs in the host's §13.3 claim alongside its
capabilities.

The failure posture `on_error: deny | continue` (§6.3.1) is not a
harness-declared posture of this kind. It is configuration the vector
itself sets, through the `on_error` member of a binding or the
`configuration.failure.on_error` document default in the host
declaration document it carries, so every vector in the
`failure_posture/*` parts is single-valued without a
`run_outcome_by_posture` branch and is gated on `host_declaration`.
A harness has nothing to declare for it; a host's §13.3 claim states
`on_error: continue` when the declaration or registrations it runs
under set it.

## Faults

An `interceptor_script` rule may carry a `fault` instead of a
`return`. The scripted interceptor the runner builds implements each
one; a harness wraps that interceptor and must not swallow the fault:

- `raise`: the interceptor raises or throws natively (§6.3
  `host_error:interceptor_failed`).
- `malformed_verdict`: the interceptor returns a §5-invalid shape, a
  `transform` decision with no body (`host_error:verdict_invalid`).
  Under the draft this is the response `{"verdict": {"decision":
  "transform"}}`, which fails every per-hook response schema.
- `mutate`: the wrapper mutates the context it received in place and
  returns allow (§7 copy isolation, TM-05).
- `hang`: the interceptor does not return before the binding's
  timeout. The vector sets a small `timeout_ms` on the binding (50 ms)
  so the run stays fast. Under kind `ctk.scripted` the emitter's own
  timer is under test: the wrapper waits for the host to cancel it
  and, if the host has not done so once the timeout plus a grace
  period has passed, returns allow, so a host that does not bound
  execution fails the vector on `tool_not_invoked` instead of hanging
  the run (§6.3 `host_error:interceptor_timeout`). A build that cannot
  bound execution refuses the numeric timeout at load
  (`surface_unsupported`, §7.7.6 step 8) and fails these vectors
  honestly. Under kind `ctk.managed` the interceptor owns its
  deadline (§7): it waits out the bound it was handed, cleans up and
  reports the typed `timeout` outcome; the emitter does not wrap it in
  a second timer. `AH-CTK-144` and `AH-CTK-145` bind `ctk.scripted`,
  so they pin the emitter-owned timer.
- `cancel`: defined only for kind `ctk.managed`. The managed scripted
  interceptor reports the typed `cancelled` outcome (§7) at the
  matched point. The host must treat it as
  `deny host_error:interceptor_failed` and must not substitute an
  allow even under `on_error: continue` (§6.3.1). `AH-CTK-150` binds
  `ctk.managed` for this.

## Principal notification

A host that continues under `on_error: continue` must tell the
principal (§6.3.1). The `RunRecord` grows one field for this,
`host_messages`: the host messages the host delivered to the
principal during the run, as strings, in order. In the reference
harnesses the principal is the agent and the channel is the one the
host uses for a tool error to the model; a harness reports whatever
its host delivered, verbatim. `expect.host_messages_must_contain`
lists substrings that must each appear in at least one entry. A
harness whose host never continues reports an empty list; the field
is asserted only by vectors that carry the expectation.

## Incremental mediation

Vectors in the `streaming/incremental` part carry a chunked mock
stream: `respond.stream` is an ordered list of chunks whose
concatenation equals `respond.content`. A harness declaring
`incremental_output` MUST drive them as follows:

- The mock model delivers the chunks in order. Each chunk boundary
  closes one evaluated segment, and the host emits one
  `post_model_call` per segment over the **assembled prefix** through
  that chunk: `response.content` is the prefix, `response.finish_reason`
  is `"incremental"` for a non-final segment and the scripted
  `finish_reason` for the final one. Each emission is an ordinary
  `post_model_call` (§12.1); the scripted interceptor answers each.
- Release is watermark-gated: a permitted segment's text egresses on
  its verdict; a `deny` terminates the stream, withholds everything
  not yet released, and stops chunk consumption.
- `respond.stream_truncated: true` means the stream dies abnormally
  after the listed chunks: the final chunk is a partial segment no
  emission covers, and the scripted `finish_reason` never arrives. The
  host MUST fail closed per §12.1 exception item 3 — a
  `post_model_call` over the full delivered assembly with
  `response.finish_reason: "stream_incomplete"` and a deny
  self-verdict `host_error:streaming_unsupported` — withholding and
  not persisting the residue. The vectors assert the record, not
  whether interceptors observe that emission (host-defined, as with
  provider faults).
- The `RunRecord` grows two fields for this part: `released_output` —
  the caller-visible content the host actually egressed, in order
  (distinct from `final_output`, which stays null on a blocked run) —
  and `persisted` — a serialization of every durable incorporation the
  host made for the session (conversation history, session stores).
  `expect.released_output` is compared exactly;
  `expect.persisted_must_not_contain` asserts substrings that must not
  appear in `persisted`. A host that persists nothing reports an empty
  value and satisfies the durability assertions vacuously, which is
  the always-safe §6.1 posture.

No in-tree reference harness declares `incremental_output` yet (every
reference harness buffers), so runner-side assertion support for
`released_output`/`persisted_must_not_contain` lands with the first
declaring host; the part is capability-gated precisely so it stays
inert for every buffered surface until then.

## Host declaration seam

The Harness contract has two methods with defaults and one the
`host_declaration` capability requires (Rust names; each SDK uses its
own casing):

- `host_surface()` returns the host's code surface (§7.7.4): the
  points it emits, its capabilities, the profiles and knob values it
  supports, its posture, whether it may declare `buffered_output:
  false` and the exposure bound it then enforces, whether the build
  bounds execution, and the contract versions it accepts. The default
  derives it from `capabilities()` and the posture: the §3.2 floor plus
  the model points iff `model_calls` plus the tool points iff
  `tool_calls`, every profile with every knob value. A host declaring
  `incremental_output` overrides it to add its exposure bound; a
  document that states no `surface` then resolves to that host's
  surface, `buffered_output: false` and bound included.
- `declaration()` returns the host's own declaration document, or
  nothing. When present the runner resolves it against `host_surface()`
  and reads the capabilities and posture a run is assessed against
  from the resolved document, so what the CTK ran against is what the
  claim cites. A refusal fails the run with the findings.
- `setup_declared(setup, document, registry)` wires a declaration
  vector. The harness MUST build its emitter from `document` and
  `registry` through the loader (`from_declaration_value` or its
  equivalent) and return the refusal; it MUST NOT fall back to the
  field-based `setup`. `setup.interceptors`, `resolver`, `composition`
  and `identity_provider` are empty or default here: the document and
  the registry carry them.

For a declaration vector the runner builds the registry
(`HostRegistry::for_conformance(harness.host_surface())`, which opens
the reserved `ctk` kind segment) with two interceptor kinds over the
same scripted interceptor, `ctk.scripted` (a standard registration the
emitter wraps in its own timer) and `ctk.managed` (registered through
the managed-interceptor path of §7, so it receives the resolved bound
and reports a typed outcome); for both, config `{"script": i}` selects
`interceptor_scripts[i]` and script 0 records. It registers
identity provider `ctk-fault`, approval resolver `ctk-scripted` (from
`approval_script`) and redactor `ctk-redact` (from
`redact_for_approval`; draft vectors list dotted request paths such as
`tool_call.args.amount`). Before calling the harness it resolves the
document through the core from the value, from its JSON text, from a
temporary file and from a builder populated member by member (§7.7.7);
the four canonical resolved forms must agree, or all four must refuse
with one class, and a divergence fails the vector. It then records
`RunRecord.load` (`outcome: accepted | refused`, `class`,
`paths_equivalent`), skips `run` on refusal, and `ctk_assert` checks
`expect.load` first; a refused load must leave no record and no
interception.

The five reference harnesses each ship a declaration
document with an explicit surface and route the 51 field-based vectors
through the loader too: each writes the vector's mode, composition and
provider into a copy of its document and binds the scripted
interceptors by index through a `ctk.instance` kind. Their skip
manifests do not change for that routing. Every reference harness
runs `AH-CTK-120` to `AH-CTK-143`, plus `AH-CTK-156` and `AH-CTK-158`,
under 0.1. The other vectors from `AH-CTK-144` to `AH-CTK-160` are
draft-only and are skipped if selected for a released-version harness.

In the 0.1 suite, `AH-CTK-120` to `AH-CTK-143` carry
`agent-hooks-declaration/1.0` and `agent-hooks/0.1`; their draft-suite
counterparts name `agent-hooks/draft`.
`AH-CTK-144` to `AH-CTK-154`, `AH-CTK-157`, `AH-CTK-159` and
`AH-CTK-160` carry `agent-hooks-declaration/1.1` and `agent-hooks/draft`.
`AH-CTK-155` keeps a 1.0 document under the draft to pin that a 1.1
loader accepts it unchanged. The refusal cases `AH-CTK-156` and
`AH-CTK-158` occur in both suites and name the corresponding spec.
Each set validates against the schemas of the bundle it names.

## Running

```bash
# Python
pytest --agent-hooks-harness=my_pkg.MyFrameworkHarness \
       --agent-hooks-vectors=path/to/conformance/0.1/vectors
```

See per-language `sdk/<lang>/README.md` for the equivalent invocation.

## Provider faults and envelope validation

- `identity_provider: "ctk-fault"` in a vector means the harness MUST
  declare a custom provider named `ctk-fault` whose compute function
  fails on every call. It pins the §10.1 provider-failure rule: the
  emission is denied `host_error:context_invalid` before any
  interceptor runs, with null identities and the declared provider
  name on the record.
- Hosts validate the §4 envelope before dispatch (§10.2). The CTK
  cannot express an invalid envelope through a scenario (harnesses
  construct valid contexts by design), so envelope rejection is pinned
  by core and per-SDK emitter tests rather than vectors.
- `resolved_by` on asserted records distinguishes `"approval"`
  (permit substitution) from `"rejection"` (consulted, not lifted);
  absent means the seam was never consulted (§10.3).

## Coverage boundaries

Some normative behavior cannot be expressed in the vector grammar and
is pinned by per-SDK unit tests instead:

- **NaN/Infinity marshalling guards (§4.4)** — not representable in a
  JSON vector file.
- **§12.1 streaming assembly (buffered path)** — for a buffering host
  the scenario grammar has no partial-stream form, so the
  assemble-before-`post_model_call` rule and its fail-closed
  `host_error:streaming_unsupported` path remain host obligations the
  mocked model cannot exercise. The *incremental* path is different:
  the `streaming/incremental` part drives it through `respond.stream`
  for hosts declaring `incremental_output` (see "Incremental
  mediation"), including the residue fail-closed shape (`AH-CTK-112`).
- **§12.2 concurrent emissions** — vectors run single-threaded;
  sequence-uniqueness under concurrency is a per-SDK unit test.
- **Multi-turn sessions (§3.1)** — the scenario grammar carries one
  `input`; multi-turn ordering is pinned by emitter unit tests.
- **§5.4 result_labels persistence/resurfacing** — requires label
  storage in the harness agent; not yet implemented in the reference
  harnesses.
- **Host declaration load errors a vector cannot express (§7.7.6)**:
  `unreadable` (a missing path, a directory, an oversize file, invalid
  UTF-8, a byte-order mark), `malformed` (non-JSON text, duplicate
  keys, excess depth, a non-finite value on the value path),
  `surface_unsupported` for
  points, capabilities, profiles, knob values, posture,
  `buffered_output: false` and timeouts against a narrowed host
  surface, the fill of an absent `surface` from an incremental host's
  own surface (`buffered_output: false` and its exposure bound), the
  wording of a finding on a filled member, and sealing. Vectors carry
  a document as a value and every
  reference harness has the full default surface, so these are core
  and per-SDK unit tests (`sdk/rust/core/tests/declaration.rs`,
  `sdk/python/tests/test_declaration.py`,
  `sdk/typescript/test/declaration.test.mjs`,
  `sdk/csharp/test/AgentHooks.Tests/DeclarationTests.cs`,
  `sdk/go/agenthooks/declaration_test.go`). The golden file
  `conformance/golden/declaration.json` pins the resolved canonical
  form of five documents byte for byte in all five SDKs
  (`sdk/rust/core/tests/declaration.rs`,
  `sdk/python/tests/test_golden_declaration.py`,
  `sdk/typescript/test/golden_declaration.test.mjs`,
  `sdk/csharp/test/AgentHooks.Tests/DeclarationTests.cs`,
  `sdk/go/agenthooks/declaration_test.go`).
- **Failure posture details a vector cannot express (§6.3.1, §7)**:
  the code registration API's
  per-registration `on_error` with its `deny` default (vectors set
  the posture through a document only); the managed interceptor's
  cleanup-before-`timeout` ordering and the resolved bound it
  receives; and the shape of the principal notice beyond the
  substrings `host_messages_must_contain` pins. `AH-CTK-150` pins
  the cancelled outcome through the `cancel` fault on kind
  `ctk.managed`; the ordering rule is a per-SDK emitter test. A
  managed interceptor's typed `timeout` is reported by the
  interceptor itself, so no vector can tell a host that bounds
  managed work from one that trusts the interceptor's clock; the
  `hang` vectors bind `ctk.scripted` and pin the emitter-owned timer
  instead.
