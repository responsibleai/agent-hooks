# Implementing a CTK Harness

A **harness** is the ~100-line shim a framework author writes once so the
agent-hooks CTK can drive that framework through the conformance vectors. The
harness owns three responsibilities:

1. **Wire the scenario.** Inject the vector's mock model (a deterministic
   response script) and mock tools (a `name → args → return` lookup table)
   into the framework so a run is hermetic — no real LLM, no real I/O.
2. **Emit through the CTK emitter.** Route every interception point the
   framework supports through the emitter the runner supplies; it carries
   the CTK's scripted interceptors, which record every `AgentContext` and
   replay the vector's `interceptor_script`.
3. **Run and report.** Execute one agent session and return a `RunRecord`
   describing what happened.

The CTK runner handles everything else: loading vectors, building the
scripted interceptor/resolver, validating every recorded context against the full §4 envelope (required-core types plus per-point conditional fields — the same check the emitters run), and asserting
`expect`.

## Hosted response fixtures

`conformance/golden/interceptor-response.json` pins the decided P-006 response
parser, separately from host CTK execution; the .NET tests do not read
it yet. Raw JSON cases cover
closed members, duplicates at every object level, nested Verdict semantics,
namespaced receipts, legacy root-receipt rejection and unsafe integer literals.
Invalid cases share the `host_error:verdict_invalid` code. `metadata_bounds`
describes generated extensions: a consumer expands `padding` into the value of
`extensions.provider.receipt.p`, optionally adds `extensions.second: {}` when
`second_provider` is true, checks the canonical byte count of the complete
extensions object, and checks acceptance.
This avoids embedding repeated 64 KiB strings in the golden file.

## Interface

The interface ships with the .NET SDK in
`sdk/csharp/src/AgentHooks.Conformance/Harness.cs`. The runner builds the
emitter from the vector (mode, composition profile, identity provider,
scripted interceptors and resolver, or the vector's host declaration
through the loader) and captures records, identities and control-failure
messages itself; the harness wires its framework around that emitter:

```csharp
using AgentHooks;
using AgentHooks.Conformance;
using Draft = AgentHooks.Contracts.Draft;

public sealed class MyFrameworkHarness : IHarness
{
    public string Name => "my-framework";

    // What the host implements; vectors needing other capabilities are skipped.
    // The optional second argument declares the tool-seam posture (default Continue).
    public HostSurface Surface { get; } = new(new HashSet<Draft.Capability>
    {
        Draft.Capability.ModelCalls,
        Draft.Capability.ToolCalls,
    });

    public async Task<RunRecord> RunAsync(
        Scenario scenario, HookEmitter emitter, CancellationToken cancellationToken = default)
    {
        // 1. Build a mock model from scenario.ModelScript
        // 2. Build mock tools from scenario.Tools (record every invocation!)
        // 3. Construct your framework's agent with those mocks, emitting
        //    every interception point through `emitter`
        // 4. Execute one session with scenario.Input
        // 5. Return the outcome, the final output and the tool-invocation
        //    log captured by your mock tools
        ...
    }
}
```

`ReferenceHarness.cs` in the same project is the in-tree reference
harness.

The .NET SDK supports the draft specification only, so its CTK run uses
`conformance/draft/` and the emitter it builds names `agent-hooks/draft`.
The advisory `draft-tests` job runs every vector in `conformance/draft/`
under the draft, including IDs also present in the released suite, and
the version-boundary and draft-only runtime unit tests. The released
`conformance/0.1/` suite is still validated against its schemas by
repository CI, but no in-tree SDK runs it at present. A claim names a
released version, and every runner refuses a conformance report that
names `agent-hooks/draft` ([RUNNER.md](RUNNER.md)).

## Mock model

`scenario.model_script` is an ordered list of responses. The Nth
`pre_model_call` your framework dispatches MUST receive `model_script[N]` as
its response. Your mock model implementation is typically a closure over a
counter.

## Mock tools

`scenario.tools[].behavior` is a list of `{when_args?, return, is_error?}`
clauses evaluated top-down; the first whose `when_args` deep-equals the
invocation args (or has no `when_args`) wins. **Your mock MUST record every
invocation** `{name, args}` into a list the harness returns in
`RunRecord.ToolInvocations` — this is how the CTK proves a `transform` was
actually honoured independently of what the host *reports* in
`post_tool_call`.

## Capabilities

Declare only what your framework actually does. A vector whose
`capabilities` are not a subset of yours is **skipped**, not failed. The
mandatory baseline is `{}` (lifecycle only: `agent_startup`, `input`,
`output`, `agent_shutdown`).

`int64_json` declares that your harness *language* can hold integers
beyond 2^53 from vector JSON losslessly (§4.4). JavaScript harnesses
omit it (`JSON.parse` rounds before any guard can run).

`bigint_json` is the stronger form: integer tokens beyond u64/i64
survive your JSON layer byte-faithfully (for example .NET `JsonNode`).
A JSON layer that coerces such literals to a double at load omits it;
that is exactly the coercion class the raw-text scan (§10.2) exists to
reject; see `AH-CTK-091`.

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
forty vectors with a stated reason. The in-tree .NET reference harness
declares it and the runner builds every declaration vector's emitter
through the loader.

Non-finite floats (NaN/Infinity) and lone surrogates cannot be
expressed in a JSON vector at all — those §4.4 marshalling guards are
pinned by SDK unit tests, not vectors.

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

Declare it through the `ToolSeamPosture` member of the harness's
`HostSurface` (`Draft.ToolSeamHostError.Continue` or `Terminate`).
Omitting it declares `continue` — the posture the in-tree reference
harness implements.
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

The runner, not the harness, builds every emitter, so the seam needs
no extra harness member: `IHarness.Surface` is the host's code surface
(§7.7.4), its capabilities and tool-seam posture, and the runner
builds the registry and the emitter over it. A field-based vector
builds the emitter with `HookEmitterBuilder` directly from the
vector's mode, composition, identity provider and scripts.

For a declaration vector the runner builds a `HostRegistry` over
`harness.Surface` with two interceptor kinds over the same scripted
interceptor, `ctk.scripted` and `ctk.managed`; for both, config
`{"script": i}` selects `interceptor_scripts[i]` and script 0 records.
It registers identity provider `ctk-fault`, approval resolver
`ctk-scripted` (from `approval_script`) and redactor `ctk-redact`
(from `redact_for_approval`). Before calling the harness it resolves
the document from its JSON text, from a temporary file and, when the
generated `Draft.HostDeclaration` model can represent it, from that
typed value (§7.7.7); the canonical resolved forms must agree, or all
must refuse with one class, and a divergence fails the vector. It then
records `load` (`outcome: accepted | refused`, `class`,
`paths_equivalent`), skips `RunAsync` on refusal, and the assertion
checks `expect.load` first; a refused load must leave no record and no
interception.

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

The in-tree reference harness runs the draft suite as xUnit tests:

```bash
dotnet test sdk/csharp --filter Category=draft
```

A framework harness drives the same runner directly:

```csharp
foreach (var vector in Runner.LoadVectors("path/to/conformance/draft/vectors"))
{
    var result = await Runner.RunVectorAsync(new MyFrameworkHarness(), vector);
    Console.WriteLine($"{result.Id} {result.Status} {string.Join("; ", result.Failures)}");
}
```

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
  by SDK emitter tests rather than vectors.
- `resolved_by` on asserted records distinguishes `"approval"`
  (permit substitution) from `"rejection"` (consulted, not lifted);
  absent means the seam was never consulted (§10.3).

## Coverage boundaries

Some normative behavior cannot be expressed in the vector grammar and
is pinned by SDK unit tests instead:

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
  sequence-uniqueness under concurrency is an SDK unit test.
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
  a document as a value and the
  reference harness has the full default surface, so these are SDK
  unit tests (`sdk/csharp/test/AgentHooks.Tests/DeclarationTests.cs`).
  The golden file `conformance/golden/declaration.json` pins the
  resolved canonical form of five documents byte for byte; the .NET
  tests do not read it yet.
- **Failure posture details a vector cannot express (§6.3.1, §7)**:
  an interceptor that emits a `host_warning:*` warning reason (the
  vector schema's verdict reference forbids the prefix, so the §5
  rejection is an SDK gate test); the code registration API's
  per-registration `on_error` with its `deny` default (vectors set
  the posture through a document only); the managed interceptor's
  cleanup-before-`timeout` ordering and the resolved bound it
  receives; and the shape of the principal notice beyond the
  substrings `host_messages_must_contain` pins. `AH-CTK-150` pins
  the cancelled outcome through the `cancel` fault on kind
  `ctk.managed`; the ordering rule is an SDK emitter test. A
  managed interceptor's typed `timeout` is reported by the
  interceptor itself, so no vector can tell a host that bounds
  managed work from one that trusts the interceptor's clock; the
  `hang` vectors bind `ctk.scripted` and pin the emitter-owned timer
  instead.
