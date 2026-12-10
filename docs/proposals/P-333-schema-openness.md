# P-333: Open draft schema objects and value sets

- **Status:** Draft (released in 0.8)
- **Created:** 2026-12-08
- **Author(s):** Caitie McCaffrey (@CaitieM20)
- **PR:** https://github.com/responsibleai/agent-hooks/pull/333

See the [proposal process](README.md) for decision authority and lifecycle.

## Abstract

The draft contract closes every object (`additionalProperties`/
`unevaluatedProperties: false`) and every value set (closed `enum`s). As a
result, a sender one revision ahead of its receiver produces documents the
receiver rejects outright. This proposal opens **every** draft object and
every draft value set except the three variant selectors (`decision`,
`outcome`, `interception_point`), which stay closed without breaking
additive change. It adopts the MCP-style rule that receivers MUST
ignore unknown members. Wherever a value set controls host behaviour, the spec
gives an explicit fail-safe meaning for unknown values, so no unknown value
falls back to a more permissive behaviour.

It adds four further rules:

- A MUST-preserve rule for unknown members in transform replacements.
  Conformance vector AH-CTK-186 covers the host side of that path.
- An interim rule that interceptors MUST NOT rely on anything the advertised
  `spec` version does not define.
- The host-declaration loader no longer refuses unknown members, so no pipeline step produces `declaration_error:unknown_field`; the code itself stays in the code set.
- An explicit statement of where unknown members sit relative to the §10.1 identity: outside it at levels the §10.2 projection whitelists, hashed when nested in a member included whole.

Config-time version and capability negotiation, which replaces the interim
rule, is future work.

The change applies to the mutable draft only. It updates TypeSpec, normative
prose, generated schemas, CTK vectors and the C# SDK as far as the enforced CI
gates require. Go, Rust, Python and TypeScript SDK migration is follow-up
work.

## The gap (Motivation)

The draft takes a strictly closed stance. The response envelope, verdicts,
transforms, approvals, the host declaration tree, audit records and request
payloads all reject unknown members, and every enumerated string rejects
unknown values. The host declaration also has a dedicated
`declaration_error:unknown_field` refusal.

Closure turns every additive revision into a hard interoperability break:

- A host on draft N cannot accept a response from an interceptor built
  against draft N+1 that adds an optional `trace` member to a verdict. The
  host turns that response into `host_error:verdict_invalid`, and with
  `on_error: deny` that means a denied tool call.
- An interceptor on draft N cannot parse a request from a draft N+1 host
  that adds an optional request member or a new `summary.reason`.
- A host declaration written for a newer host fails to load on an older one,
  even when every new member is advisory.
- Adding a value to any enum (a new `role`, `finish_reason` or record
  reason) is a breaking change for every reader.

Hosts and interceptors are released independently by different parties. In
practice, closure means they must upgrade in lockstep, or every addition fails
closed into denials or load failures. The `extensions` namespace (§4.4) does
not solve this, because it is reserved for vendor metadata and cannot carry
additions to the standard contract.

## Goals and non-goals

Goals:

- Additive changes (new optional members, new values) never cause a hard
  parse or validation failure in a peer that reads them. The design intent is
  that versions with no breaking change between them (for example 1.0 and 1.1)
  interoperate, and openness is what makes additive changes safe for that.
  Today §3 still requires a receiver to know the named `spec` version, so
  cross-version acceptance depends on the deferred version work (Future
  work).
- An unknown value that controls enforcement never results in more permissive
  behaviour.
- A minimal receiving burden for SDKs: ignore what you don't know.

Non-goals:

- Version or capability negotiation. This is deferred; see Future work.
- Changing the meaning, type or constraints of any known member.
- Changing `extensions` namespace rules, I-JSON/duplicate-member rules,
  §10.1 identity/canonicalization, the record projection rules for
  defined members, or emitter sealing (§7.7.7). (§10.3 now states that
  unknown verdict, warning and evidence members are not carried into
  records.)
- Released contracts (`spec/0.1`, `conformance/0.1`) are untouched.

## Specification

### Recommended normative semantics (adopted in draft §4.5)

**Unknown members.** Every object the specification defines is open. A
receiver (host, interceptor, approval resolver, declaration loader, record
consumer or SDK) MUST ignore an object member its specification version does
not define. An ignored member has no effect. It is not an error, it does not
change the meaning of any known member, and it never acquires control
semantics, however it is named or nested. An unknown `scope` or `conditions`
inside an `allow` is ignored. Ignoring is the whole receiving requirement:
SDKs need not otherwise round-trip unknown members losslessly. The one
exception is a transform replacement (below).

**Unknown values.** Every listed value set other than a variant selector is
open. A receiver MUST accept an unlisted string without rejecting the
document, and MUST apply this fail-safe meaning:

| Location of the unknown value | Fail-safe meaning |
| --- | --- |
| `on_error` (failure block or binding) | `deny` |
| `mode` | `enforce` |
| `on_disagreement`, `on_transform_conflict` | `deny` |
| `composition.profile`, `composition.on_approval`, `posture.tool_seam_host_error`, surface point or capability, a value in a defined profile's `surface.profiles` support list, binding `at` | No safe fallback; refuse the declaration as `declaration_error:surface_unsupported` |
| A `surface.profiles` key that is not a defined profile | An unknown member: ignored, its lists never consulted, dropped from the resolved declaration |
| Descriptive values (`role`, `summary.reason`, `finish_reason`, record reasons, `resolved_by`, …) | Ignored or displayed verbatim |

Senders MUST still emit only values defined by the version they speak.

`on_approval` has no fail-safe fallback. `stop` ends the emission after an
approval and skips the remaining interceptors, while `resume` keeps consulting
them, so mapping an unknown value to `stop` could skip a restricting
interceptor the declaration's author expected to run, and mapping it to
`resume` would guess at semantics the author did not state. A present but
unknown `on_approval` is therefore refused as `surface_unsupported`
(AH-CTK-187). This is declaration-semantic validation: the schema value set
stays open. An omitted `on_approval` still defaults to `stop` (§7.2;
AH-CTK-120, AH-CTK-188).

**Variant selectors stay closed.** `verdict.decision`, approval `outcome` and
request `interception_point` choose which shape the rest of the object takes.
The schemas keep them closed and define no catch-all variant; the members of
each variant are still open. An undefined selector value fails validation,
and that is already the fail-safe result:

| Undefined selector value | Result |
| --- | --- |
| `verdict.decision` (interceptor response) | Invalid verdict: `deny` with `host_error:verdict_invalid`; `on_error` applies |
| `verdict.decision` (approval resolution's verdict) | Invalid resolution: `deny` with `host_error:verdict_invalid`; `on_error` does not apply to the approval seam, so the deny stands |
| Approval `outcome` | Invalid resolution: `host_error:approval_resolver_failed`; the deny stands |
| Request `interception_point` | Dispatch is limited only by a limited effective `at` set; an omitted `at` defaults to every point on the host's declared surface (§7.7.5), so an older interceptor may receive a newly added point |

A later revision adds a decision, outcome or point as a new variant. That is
schema-additive and needs no catch-all arm in today's schema, but it does not
by itself ensure compatibility. Support for a new point must be established
before dispatch, for example by limiting an older interceptor's binding `at`
to points it supports, or by a separately specified capability negotiation
mechanism (Future work). An explicit `at` list helps only when it is
configured from points the interceptor is known to support; the list itself
does not prove support.

**Transforms.** A transform replaces a whole member (§5.1.2.4). Interceptor
SDKs MUST preserve unknown members when they re-serialize a replacement, so
an interceptor that edits one known member does not strip members a newer host
added. Every SDK must behave the same way here, so this is a MUST rather than
a SHOULD. A member absent from the replacement is **removed**: the host MUST
NOT restore it from the original, whether or not it knows the member.

Conformance vector AH-CTK-186 covers the host side: a pre_tool_call `args`
transform that keeps extra scalar and nested arguments and edits one known
argument is accepted, and the tool receives exactly the replacement. Members
outside the replaced target, such as an unknown `tool_call` member, are
unchanged. Its scripted interceptor returns raw JSON, so the SDK side
(re-serializing through typed models) is covered by SDK unit tests; in C#,
`GeneratedContractTests.TypedTransformReplacementPreservesUnknownMembers`.

**Version boundary (interim).** Interceptors MUST NOT rely on members or
values that are not defined in the specification version the host advertises
in the request's `spec`. This rule exists because an older host silently
ignores a newer restricting field; see the Rationale section. Config-time
negotiation (Future work) replaces this rule.

**Host declaration.** The loader no longer refuses unknown members, so its
pipeline has one fewer step (§7.7.6 renumbered). The code
`declaration_error:unknown_field` stays in `DeclarationErrorCode` and the
§7.7.6 code table, but no pipeline step produces it.
**Trade-off:** a misspelt optional key (`on_eror`) is now silently ignored and
its default applies, where previously the declaration failed to load. Defaults
are chosen fail-safe (`on_error` defaults to deny, `mode` to enforce), so a
typo costs configuration intent, not enforcement. The resolved declaration
form (§7.7.3) contains only known members: the defined `host` values
unchanged, defined profiles with only the support list of the knob each
consults, and unknown members dropped at every level outside the opaque
binding `config` and top-level `extensions`.

**What does not change.**

- Known members keep every type, pattern, range and required-member
  constraint. An unknown member never substitutes for a missing required one.
- §4.3 I-JSON value domain and duplicate-member prohibition, at every depth.
- §10.1 context identity: unknown request members at the payload root or
  inside a §10.2 subfield whitelist are outside the hash; those nested in a
  member included whole (`messages`, `tool_call.args`) are hashed.
- Payload-free records exclude unknown verdict, warning and evidence
  members (§10.3); the resolved declaration excludes unknown members
  outside binding `config` and `extensions` (§7.7.3).
- `extensions` grammar, reservations and ownership.
- Emitter sealing (§7.7.7): no mutation after construction.

### Schema and wire impact

- `spec/draft/schema/src/*.tsp`: every `...Record<never>` seal is removed
  (about 62 shapes: request payloads, response envelopes, transform wrappers,
  verdicts, `Warning`/`Evidence`, approvals and resolutions, the
  `HostDeclaration` tree, `InterceptionRecord`).
- Extensible value sets are declared as named unions of their known string
  literals plus `string`, e.g. `union InputRole { User: "user", System:
  "system", External: "external", string, }`, and used directly
  (`role: InputRole`). This is the TypeSpec extensible-enum pattern, so SDK
  generators can produce extensible enum types and there is one literal list
  per value set. The generated schemas use `anyOf: [const..., {type: string}]`.
- Discriminated unions (`AgentContext`, verdicts, `ApprovalResolution`) are
  unchanged apart from opening each variant's members. Discriminators
  reference a named literal variant (`decision: Decision.Allow`) and there
  are no catch-all `Unknown*` arms, so an undefined `decision`, `outcome` or
  `interception_point` fails validation.
- `Outcome` and `InterceptionPoint` stay closed enums because they select
  variants. `InterceptionPoint` is also required as an enum by the C#
  point-metadata emitter, so non-selector members (`ApprovalRequest`,
  `InterceptionRecord`, host-declaration bindings) use a named wrapper
  `union OpenInterceptionPoint { InterceptionPoint, string, }` rather than a
  second literal list.
- `DeclarationErrorCode.UnknownField` is retained; only the loader step that produced it is removed.
- Generated JSON Schemas and C# contracts are regenerated with
  `pnpm generate`. `spec/draft/schema/README.md` and `CONTRIBUTING.md` now
  describe open objects and named extensible unions, not sealing.

## Rationale

### Options considered

#### A. Open everything (chosen)

All objects and all value sets are open. Unknown members are ignored, and
unknown control values take explicit fail-safe meanings. This is the MCP
model (and broadly that of JSON:API, OpenAPI extensions and most HTTP JSON
APIs).

| Advantages | Costs and risks |
| --- | --- |
| Additive changes never cause a hard schema failure, which is what lets versions with no breaking change between them (for example 1.0 and 1.1) interoperate once version acceptance lands (Future work). | **An older host silently ignores a newer restricting field.** If draft N+1 adds `allow.scope` or `allow.conditions`, an N host treats `{decision: allow, scope: …}` as an unconditional allow, rather than failing closed. |
| Small SDK burden: ignore unknown members; lossless round-trip only inside transform replacements. | Declaration typos are silently ignored (mitigated by fail-safe defaults). |
| Unknown control values are still safe: they take fail-safe meanings, never a more permissive one. | Misplaced known members (e.g. `transform` on an `allow`) are ignored rather than rejected. |
| One uniform rule; no per-object classification to maintain. | Schema validation alone no longer catches many authoring mistakes; `host_error:transform_invalid` becomes largely unreachable structurally (see Conformance). |

The first cost is real and is why the interim version-boundary rule exists.
Future revisions must not express a *restriction* as an optional new member
on an existing control object unless negotiation (Future work) is in place.
Otherwise, a restriction must be expressed as a new decision value, which an
older host fails safe on as `verdict_invalid`.

#### B. Keep control-bearing shapes closed, or protect them with a must-understand list

Open descriptive and transport metadata (request payloads, warnings,
evidence, records, summaries, descriptive value sets). Keep control-bearing
objects and value sets closed: verdicts, transforms, approvals and
resolutions, the host declaration, and the decision, mode, on_error and
profile values. There are two variants:

- **B1, closed:** control objects keep `additionalProperties: false`, and
  control enums stay closed. An unknown member or value is invalid, so the
  receiver fails closed (`verdict_invalid`, declaration refusal).
- **B2, must-understand:** control objects are open but may carry a
  `critical: ["scope", …]` list, in the manner of JOSE `crit`
  (RFC 7515 §4.1.11). A receiver that does not understand every listed
  member MUST treat the object as invalid. Unlisted unknown members are
  ignored.

| Advantages | Costs and risks |
| --- | --- |
| A new restricting field can never be silently ignored: B1 always fails closed, and B2 fails closed when the sender marks the field critical. | B1: any addition to a verdict or declaration is a hard break between versions, the interop failure Option A removes. |
| Enforcement semantics stay exactly what the receiver understands. | Requires a per-object open/closed classification that must be maintained and justified for each new shape. |
| B2 lets senders choose: advisory additions interoperate and restricting ones fail closed. | B2 adds a protocol mechanism (and conformance surface) with no demonstrated current need; senders must remember to mark fields critical, and a forgotten entry has Option A's failure mode. |
| | Fail-closed on an old host still means denials in production during rollouts; it is safe, but it is an outage. |

#### Variant selectors: closed, or open via catch-all or if/then

Option A opens value sets, but leaves the three variant selectors closed. Two
ways to open them were considered and not adopted:

- **Named catch-all arms** (`UnknownVerdict`, `UnknownResolution`,
  `UnknownPointContext`, each with a `not: {enum: [...]}` discriminator).
  These make unknown selectors schema-valid, but they add types to the
  contract that exist only to describe values the spec does not define, and
  every SDK and emitter must model them.
- **if/then per known value.** Encode each union as a set of
  `if: {properties: {decision: {const: "allow"}}} then: {$ref: AllowVerdict}`
  clauses instead of `anyOf`. An unknown discriminator matches no `if` and
  validates with no named Unknown type. It needs an emitter change, gives
  weaker validation errors, and is harder for code generators to map to
  typed unions.

Neither is needed for decisions or outcomes. An unknown decision or outcome
is an invalid verdict or resolution (deny, or the deny stands) whether the
schema rejects it or a §4.5 table handles it. A catch-all would not help with
a new interception point either: an older interceptor whose `at` is omitted
can still receive it, so support must be established before dispatch (see
above). Adding a variant later is schema-additive. Closed selectors also
keep generated unions simple.

### Recommendation

Option A. The draft's dominant failure mode is hard interop breakage
between independently released hosts and interceptors, and every additive
change triggers it. Option A removes that failure mode at the schema level. It keeps every
unknown *value* in a control position fail-safe, and it confines the
remaining risk (silently ignored new restricting *members*) to a clearly
stated interim rule and a future negotiation mechanism. Option B remains a
reasonable alternative and is recorded for discussion. In particular,
B2 could be added later without reverting A, because `critical` is itself
an additive member, provided hosts that predate it are excluded by
negotiation.

### Related decisions

- P-193 (host declaration spec versioning) introduced the `spec` member
  that the interim rule relies on, and `declaration_error:unknown_field`,
  which this proposal keeps in the code set but no longer produces. P-193 and P-008 are historical and not edited.
- P-213 (optional metadata without null) is unchanged: unknown members are
  ignored, and known optional members are still omitted rather than null.

## Future work

1. **Config-time version and capability negotiation via the Host
   Declaration.** Interceptors (bindings) declare the spec version and the
   capabilities or features they require. The host compares these with what it
   implements when it loads the declaration, and refuses to load (a new
   `declaration_error` class, or `surface_unsupported`) any interceptor whose
   requirements it does not meet. This moves the interim version-boundary rule
   from operator discipline to a startup failure, which is the right place to
   fail closed. It also lets a future revision add restricting members to
   control objects safely.
2. **Must-understand mechanism.** If a runtime (not config-time) guard
   proves necessary, add an Option B2 style `critical` list to control
   objects. It should be added only with a demonstrated need and only once
   negotiation can exclude hosts that predate `critical`.

3. **Minor-version compatibility.** The intended model is that versions with
   no breaking change between them (for example 1.0 and 1.1) interoperate:
   openness makes the additive difference safe to read. This proposal does not
   deliver that model. §3 still requires a receiver to know the named `spec`
   version, and a host refuses an unknown declaration version with
   `spec_unsupported`; neither rule changes here. Version acceptance and
   negotiation, including hosts and SDKs that accept more than one wire
   version, are deferred to a separate PR and release.
4. **Typed SDK value sets.** Generated SDK enums should gain an "unknown"
   representation so typed decoding follows the §4.5 fallbacks instead of
   failing (which is fail-safe but not interoperable). See the next section.
5. **Shared interceptor-side preservation vector.** A conformance vector that
   drives each SDK's typed interceptor callback and checks that its transform
   keeps unknown members is deferred until the Go, Rust, Python and
   TypeScript SDKs have typed draft models. Until then, AH-CTK-186 covers the
   host side and the C# unit test covers the SDK side.

## Security and privacy

- **Unknown control values never broaden permissions.** An unknown decision
  fails validation and is denied as `verdict_invalid`, and an unknown
  `on_error` denies. An unknown mode is enforced. An
  unknown surface point or profile refuses the declaration.
- **Unknown members never acquire control semantics.** The residual risk is
  the one stated under Option A: a newer restricting member is ignored by an
  older host. This is mitigated by the interim rule and the restriction on how
  future revisions express restrictions, and resolved by negotiation.
- **Payload-free auditing is preserved.** Unknown members are not copied
  into records or the resolved declaration, so openness opens no new
  disclosure path.
- **Identity and canonicalization are unchanged.** Unknown members at
  levels the §10.2 projection whitelists are outside the §10.1 hash;
  unknown members nested in a member included whole (e.g. `messages`,
  `tool_call.args`) are hashed, exactly as any content there already is.
- **Resource bounds are unchanged.** I-JSON limits and duplicate-member
  rejection still apply at every depth.

## Backward compatibility

The change applies to the draft only. Classified under
[VERSIONING.md](../../VERSIONING.md):

- **Wire:** every document valid before remains valid, with the same
  meaning. Some previously invalid documents (unknown members or values)
  are now valid and either ignored or fail-safe. Undefined variant
  selectors remain invalid, as before. This changes observable
  behaviour for those inputs: for example, a response with an unknown
  envelope member now applies its verdict instead of `verdict_invalid`.
- **Declaration contract:** `declaration_error:unknown_field` is no longer produced (the code stays defined).
  Declarations that previously failed to load because of unknown keys now
  load.
- **Released 0.1** contracts and vectors are unchanged.

## SDK surface and implementation impact

- **C# (in this PR, minimal):**
  - The emitter generates open models with an extension-data bag and maps
    each named extensible union (known literals plus `string`) to the
    existing closed C# enum, keeping the public C# API unchanged. Generating
    extensible C# enum structs is follow-up SDK work.
  - Union discriminators are unchanged; an undefined `decision` or
    `outcome` fails schema validation and is handled as `verdict_invalid`/
    `approval_resolver_failed` by the existing paths.
  - The declaration loader no longer emits `unknown_field` and applies the
    §4.5 fallbacks.
  - **Gap:** typed C# enums stay closed, so typed decoding of an unknown
    value fails rather than mapping to a fallback. The failure is fail-safe,
    but raw-JSON paths are needed for full fidelity.
  - Typed models re-emit unknown members through their extension-data bag,
    so a typed transform replacement keeps them
    (`GeneratedContractTests.TypedTransformReplacementPreservesUnknownMembers`).
    An unknown value in a typed enum member still fails decoding (gap above).
  - The reference CTK harness forwards the model's tool call whole, so
    unknown `tool_call` members reach `pre_tool_call` and the effective call.
    Its scripted interceptor returns raw JSON, so AH-CTK-186 checks the host
    side (accept and forward exactly); the typed SDK side is the unit test
    above.
- **Go, Rust, Python, TypeScript:** not migrated in this PR. They still
  reject unknown members, still emit or expect `unknown_field`, and do not
  implement the fallbacks. Their draft CTK jobs are advisory in CI and are
  expected to fail the rewritten and new vectors (including AH-CTK-186)
  until migrated. This is follow-up
  work per SDK.

## Conformance and tests

Rewritten and added draft vectors (`conformance/draft/vectors/`):

| Vector | Expected result |
| --- | --- |
| AH-CTK-102 `-runall-invalid-transform-others-still-run` (transform output missing required `content`) | `host_error:verdict_invalid` for that slot; under `run_all` the second interceptor still runs; previously an unknown member |
| AH-CTK-127 `-declaration-legacy-member-ignored` | Declaration loads, run completes |
| AH-CTK-130 `-declaration-unknown-top-level-ignored` | Loads |
| AH-CTK-131 `-declaration-unknown-nested-ignored` | Loads |
| AH-CTK-132 `-declaration-unknown-mode-enforces` | Loads; mode `audit` treated as `enforce` |
| AH-CTK-135 `-declaration-legacy-surface-member-ignored` | Loads |
| AH-CTK-157 `-declaration-unknown-on-error-denies` | Binding `on_error: "ignore"` → deny on failure |
| AH-CTK-172 `-response-unknown-member-ignored` | `allow` stands; run completes |
| AH-CTK-185 `-verdict-unknown-decision-denies` (new) | `decision: "escalate"` (`return_invalid`: fails schema validation) → deny, `verdict_invalid`, tool not invoked |
| AH-CTK-187 `-declaration-refusal-unknown-on-approval` (new) | `sequential/first_deny` with `on_approval: "escalate"` → refused as `declaration_error:surface_unsupported` |
| AH-CTK-188 `-declaration-omitted-on-approval-stops` (new) | `sequential/first_deny` declared, `on_approval` omitted → loads; records stamp `composition.on_approval: "stop"` |
| AH-CTK-189 `-on-error-continue-resolver-undefined-decision-denies` (new) | an `approve` resolution whose verdict has `decision: "escalate"`, on a binding with `on_error: continue` → deny `verdict_invalid` stands, no `substituted_for`, tool not invoked |
| AH-CTK-186 `-transform-preserves-unknown-tool-members` (new) | pre_tool_call `args` transform keeps extra scalar and nested args and edits `url`; accepted, the tool receives exactly the replacement, and an unknown `tool_call` member is unchanged at post_tool_call |

AH-CTK-171 (cross-hook transform) and AH-CTK-184 (invalid `extensions`
namespace) are unchanged: they still fail for structural reasons that
openness does not affect.

Other evidence:

- `spec/scripts/schema-openness.test.mjs`: schema-level cases with no
  conformance-vector equivalent. Unknown members validate in request, verdict,
  approval and record schemas; unknown values validate in open descriptive value
  sets (`role`, `summary.reason`); undefined `outcome` and `interception_point`
  values are rejected; known member types are still enforced. Behaviour every
  SDK must implement is in the vectors above.
- `conformance/scripts/vector-schema.test.mjs`: unmarked unknown members are
  now valid responses.

**Coverage caveat:** the response schema's transform payload reuses the
request models. A structurally invalid replacement therefore fails response
validation first (`verdict_invalid`), and `host_error:transform_invalid` no
longer has a structural vector. It remains reachable through semantic checks.
