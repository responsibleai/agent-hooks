# P-37: Open draft schema objects

- **Status:** Draft
- **Created:** 2026-12-08
- **Author(s):** Caitie McCaffrey (@CaitieM20)
- **PR:** https://github.com/CaitieM20/agent-hooks/pull/37

See the [proposal process](README.md) for decision authority and lifecycle.

## Abstract

The draft closes every object (`additionalProperties` or
`unevaluatedProperties: false`). As a result, a sender one revision ahead of
its receiver produces documents the receiver rejects outright. This proposal
opens **every** draft object shape and adopts the MCP rule that receivers
MUST ignore unknown members. **Enum value sets stay closed**: an unlisted
value is still invalid, so an unknown decision, mode or `on_error` still
fails closed exactly as it does today.

It adds four further rules:

- SDKs SHOULD preserve unknown members when they re-emit objects in
  transform outputs.
- An interim rule: interceptors MUST NOT rely on fields not defined in the
  spec version the host advertises in the request's `spec`.
- Unknown request members are outside the §10.1 identity hash.
- `declaration_error:unknown_field` is removed.

Config-time version and capability negotiation, which would replace the
interim rule, is future work.

The change applies to the mutable draft only. It updates the TypeSpec
source, normative prose, generated schemas, CTK vectors and the C# SDK as
far as the enforced CI gates require. Go, Rust, Python and TypeScript SDK
migration is follow-up work.

## The gap (Motivation)

The draft takes a strictly closed stance. The response envelope, verdicts,
transforms, approvals and resolutions, the host declaration tree, audit
records and request payloads all reject unknown members. The host
declaration also has a dedicated `declaration_error:unknown_field` refusal.

Closure turns every additive revision into a hard interoperability break:

- A host on draft N cannot accept a response from an interceptor built
  against draft N+1 that adds an optional `trace` member to a verdict. The
  host turns that response into `host_error:verdict_invalid`. With
  `on_error: deny`, that means a denied tool call.
- An interceptor on draft N cannot parse a request from a draft N+1 host
  that adds an optional member to a request payload.
- A host declaration written for a newer host fails to load on an older one,
  even when every new member is advisory.

Hosts and interceptors are released independently by different parties. In
practice, closure means they must upgrade in lockstep, or every addition
fails closed into denials or load failures. The `extensions` namespace
(§4.4) does not solve this, because it is reserved for vendor metadata and
cannot carry additions to the standard contract.

## Goals and non-goals

Goals:

- Adding an optional member never causes a hard parse or validation failure
  in an older peer.
- A minimal receiving burden for SDKs: ignore what you don't know.

Non-goals:

- **Opening enum value sets.** Every enum stays closed. An unknown value is
  invalid and is handled exactly as before; see "Value sets stay closed".
- Version or capability negotiation. This is deferred; see Future work.
- Changing the meaning, type or constraints of any known member.
- Changing the `extensions` namespace rules, the I-JSON and duplicate-member
  rules, §10.1 identity and canonicalization, record projections, or
  emitter sealing (§7.7.7).
- Changing released contracts (`spec/0.1`, `conformance/0.1`).

## Specification

### Normative semantics (adopted in draft §4.5)

**Unknown members.** Every object the specification defines is open. A
receiver (host, interceptor, approval resolver, declaration loader, record
consumer or SDK) MUST ignore an object member that its specification
version does not define. An ignored member has no effect:

- It is not an error.
- It does not change the meaning of any known member.
- It never acquires control semantics, however it is named or nested. An
  unknown `scope` or `conditions` member inside an `allow` is ignored.

Ignoring is the whole receiving requirement. SDKs need not round-trip
unknown members losslessly.

**Value sets stay closed.** Every enumerated value set remains closed. This
covers decisions, approval outcomes, modes, `on_error`, profiles and
composition knobs, capabilities, interception points, roles, reasons and
every other listed string. A value outside its set is invalid, with the
existing consequences:

- An unknown `decision` is `host_error:verdict_invalid`.
- An unknown approval outcome is `host_error:approval_resolver_failed`.
- An unknown value in a host declaration is refused as
  `declaration_error:invalid_field`.

Opening members does not open values.

**Transforms.** A transform replaces a whole member (§5.1.2.4). SDKs SHOULD
preserve unknown fields when re-emitting objects in transform outputs. A
member absent from the replacement is **removed**: the host MUST NOT
restore it from the original, whether or not the host knows the member.
An interceptor on an older SDK that drops a newer member therefore removes
it. This is the documented cost of not requiring lossless round-trip.

**Version boundary (interim).** Interceptors MUST NOT rely on fields not
defined in the spec version the host advertises in the request's `spec`.
This rule exists because an older host silently ignores a newer restricting
member; see the Rationale section. Config-time negotiation (Future work)
replaces this rule.

**Host declaration.** `declaration_error:unknown_field` is removed. The
loader pipeline loses a step: §7.7.6 is renumbered, leaving nine error
classes. An enum violation is still `invalid_field`.

**Trade-off:** host-declaration typos are now silently ignored. A misspelt
optional key such as `on_eror` no longer fails the load. The member is
ignored and its default applies. The defaults are fail-safe (`on_error`
defaults to deny, `mode` to enforce), so a typo costs configuration intent,
not enforcement. A misspelt *value* (`on_error: "contine"`) is still refused.
The resolved declaration form (§7.7.3) contains only known members, so
operators can diff it against their source to spot ignored keys.

**What does not change.**

- Known members keep every type, pattern, range and required-member
  constraint. An unknown member never substitutes for a missing required one.
  For example, a transform without its required replacement member is still
  invalid.
- The §4.3 I-JSON value domain and the duplicate-member prohibition apply
  at every depth, including inside unknown members.
- §10.1 context identity: unknown request members are outside the §10.2
  projection and therefore outside the identity hash.
- Payload-free records and the resolved declaration exclude unknown members.
- The `extensions` grammar, reservations and ownership are unchanged. A
  malformed `extensions` namespace is still invalid.
- Emitter sealing (§7.7.7) still forbids mutation after construction.

### Schema and wire impact

- `spec/draft/schema/src/*.tsp`: every `...Record<never>` seal is removed.
  That is about 62 shapes:
  - request payloads
  - response envelopes and transform wrappers
  - `Allow`/`Deny`/`Transform` verdicts, `Warning` and `Evidence`
  - `ApprovalRequest` and the resolution variants
  - the `HostDeclaration` tree
  - `InterceptionRecord` and its nested objects
- Enums and discriminated unions are unchanged. Discriminators still select,
  and are validated against, exactly one typed arm.
- `DeclarationErrorCode.UnknownField` is removed.
- The generated JSON Schemas, the conformance vector schema and the C#
  contracts are regenerated with `pnpm generate`; none are hand-edited.
- `spec/draft/schema/README.md` and `CONTRIBUTING.md` now say that objects
  are open (never seal) and that enum value sets stay closed.

## Rationale

### Options considered

#### A. Open every object; keep value sets closed (chosen)

Every object shape is open, and unknown members are ignored. Every enum
stays closed. This matches the MCP model and, broadly, JSON:API, OpenAPI and
most HTTP JSON APIs.

| Advantages | Costs and risks |
| --- | --- |
| Adding an optional member never causes a hard cross-version failure, so hosts and interceptors upgrade independently. | **An older host silently ignores a newer restricting member.** Suppose draft N+1 adds `allow.scope` or `allow.conditions`. An N host treats `{decision: allow, scope: …}` as an unconditional allow instead of failing closed. |
| Minimal SDK burden: ignore unknown members, with no lossless round-trip required. | Host-declaration typos in member names are silently ignored (mitigated by fail-safe defaults and the resolved form). |
| Closed enums keep every unknown control value fail-closed. A new decision value is still `verdict_invalid` on an older host. | Adding an enum value is still a breaking change for older readers (see Future work). |
| One uniform rule, with no per-object open/closed classification to maintain. | Misplaced known members (for example, `transform` on an `allow`) are ignored rather than rejected, so schema validation catches fewer authoring mistakes. |

The first cost is real, and it is why the interim version-boundary rule
exists. Until negotiation is in place, future revisions should not express
a *restriction* as an optional new member on an existing control object.
They should express it as a new decision value instead. Because value sets
stay closed, an older host fails closed on that value as `verdict_invalid`.

#### B. Keep control-bearing objects closed, or protect them with a must-understand list (alternative, not chosen)

Open descriptive and transport metadata: request payloads, warnings,
evidence, records and summaries. Keep **control-bearing objects** closed:
verdicts, transforms, approvals and resolutions, and the host declaration.
Keep enums and control values closed, as in Option A. There are two
variants:

- **B1, closed:** control objects keep `additionalProperties: false`. An
  unknown member makes the document invalid, so the receiver fails closed
  (`verdict_invalid`, or a declaration refusal).
- **B2, must-understand:** control objects are open but may carry a
  `critical: ["scope", …]` list, in the manner of JOSE `crit`
  (RFC 7515 §4.1.11). A receiver that does not understand every listed
  member MUST treat the object as invalid. Unlisted unknown members are
  ignored.

| Advantages | Costs and risks |
| --- | --- |
| A new restricting member can never be silently ignored. B1 always fails closed. B2 fails closed whenever the sender marks the member critical. | B1: any addition to a verdict, approval or declaration is a hard break between versions. That is the interop failure Option A removes, and it lands on exactly the objects that change most. |
| Enforcement semantics stay exactly what the receiver understands. | Requires an open/closed classification for every object, which must be maintained and justified for each new shape. Nested metadata inside control objects is a recurring boundary question. |
| B2 lets senders choose: advisory additions interoperate and restricting ones fail closed. | B2 adds a protocol mechanism, with conformance surface, before there is a demonstrated need. Senders must remember to mark members critical; a forgotten entry has Option A's failure mode. |
| Matches the conservative posture of an enforcement protocol: when in doubt, deny. | Failing closed on an old host still means production denials or load failures during rollouts. That is safe, but it is an outage, and it pushes deployments back towards lockstep upgrades. |

### Recommendation

Option A. The draft's dominant failure mode is hard interop breakage
between independently released hosts and interceptors, and every additive
change triggers it. Option A removes that failure mode for members. Keeping
value sets closed means every unknown *value* in a control position still
fails closed. The remaining risk, a silently ignored new restricting
*member*, is confined to a clearly stated interim rule and a future
negotiation mechanism.

Option B is a reasonable alternative and is recorded for discussion. B2 in
particular could be added later without reverting A, because `critical` is
itself an additive member, provided negotiation excludes hosts that predate
it.

### Related decisions

- P-193 (host declaration spec versioning) introduced the `spec` member
  that the interim rule relies on, and `declaration_error:unknown_field`,
  which this proposal removes. P-193 and P-008 are historical and are not
  edited.
- P-213 (optional metadata without null) is unchanged. Unknown members are
  ignored, and known optional members are still omitted rather than null.

## Future work

1. **Config-time version and capability negotiation via the Host
   Declaration.** Interceptors (bindings) would declare the spec version and
   the capabilities or features they require. When the host loads the
   declaration, it compares these with what it implements. It refuses to
   load any interceptor whose requirements it does not meet, reporting a
   new `declaration_error` class or `surface_unsupported`. This turns the
   interim version-boundary rule from operator discipline into a startup
   failure, which is the right place to fail closed. It also lets a future
   revision add restricting members to control objects safely.
2. **Must-understand mechanism.** If a runtime guard (not a config-time
   one) proves necessary, add an Option B2 `critical` list to control
   objects. Add it only once there is a demonstrated need, and only once
   negotiation can exclude hosts that predate `critical`.
3. **Opening value sets.** Adding an enum value remains a breaking change for
   older readers. Once negotiation exists, a revision could open descriptive
   value sets (`role`, `finish_reason`, record reasons) or give unknown
   control values explicit fail-safe meanings. This proposal deliberately
   does neither.

## Security and privacy

- **Unknown control values still fail closed.** Enums are unchanged, so an
  unknown decision is denied (`verdict_invalid`), an unknown approval
  outcome fails the resolver, and an unknown declaration value refuses the
  declaration.
- **Unknown members never acquire control semantics.** The residual risk is
  the one stated under Option A: an older host ignores a newer restricting
  member. The interim rule and the guidance on how future revisions express
  restrictions mitigate it; negotiation resolves it.
- **Payload-free auditing is preserved.** Unknown members are not copied
  into records or the resolved declaration, so openness opens no new
  disclosure path.
- **Identity and canonicalization are unchanged.** Unknown request members
  are outside the §10.1 hash, so a sender cannot perturb context identity by
  adding members.
- **Resource bounds are unchanged.** I-JSON limits and duplicate-member
  rejection still apply at every depth.

## Backward compatibility

The change applies to the draft only. Classified under
[VERSIONING.md](../../VERSIONING.md):

- **Wire:** every document that was valid before remains valid, with the
  same meaning. Documents that were invalid *only* because of unknown
  members are now valid, and the unknown members are ignored. This changes
  observable behaviour for those inputs. For example, a response with an
  unknown envelope member now applies its verdict instead of
  `verdict_invalid`. Documents with unknown enum values are still invalid.
- **Declaration contract:** `declaration_error:unknown_field` is removed.
  Declarations that previously failed to load because of unknown keys now
  load.
- **Released 0.1** contracts and vectors are unchanged.

## SDK surface and implementation impact

- **C# (in this PR, minimal):**
  - The emitter no longer emits `JsonUnmappedMemberHandling.Disallow` or
    closed alias projections.
  - Every generated model is open, with a `[JsonExtensionData]` bag.
    Unknown members are ignored on read and re-emitted on write, which
    meets the transform SHOULD for typed round-trips.
  - The declaration loader drops the `unknown_field` step. Enum violations
    stay `invalid_field`.
  - Typed C# enums are unchanged.
- **Go, Rust, Python, TypeScript:** not migrated in this PR. They still
  reject unknown members and still emit or expect `unknown_field`. Their
  draft CTK jobs are advisory in CI and are expected to fail the rewritten
  unknown-member vectors until each SDK is migrated. Each needs to:
  - drop the closed-object checks
  - remove `unknown_field`
  - optionally preserve unknown members in transform re-serialization

  This is follow-up work per SDK.

## Conformance and tests

Rewritten draft vectors (`conformance/draft/vectors/`):

| Vector | Expected result |
| --- | --- |
| AH-CTK-102 `-runall-failed-transform-shortcircuit` | An output transform missing its required `content` (an unknown member does not stand in for it): `host_error:verdict_invalid`, and the fold short-circuits. Previously the invalid member was an unknown one. |
| AH-CTK-127 `-declaration-legacy-member-ignored` | Declaration with an unknown root member loads; the run completes. |
| AH-CTK-130 `-declaration-unknown-top-level-ignored` | Loads. |
| AH-CTK-131 `-declaration-unknown-nested-ignored` | Loads. |
| AH-CTK-135 `-declaration-legacy-surface-member-ignored` | Loads. |
| AH-CTK-172 `-response-unknown-member-ignored` | The `allow` stands; the run completes. |

Unchanged vectors that still pin the closed boundary:

- AH-CTK-132 `-declaration-refusal-invalid-enum` and AH-CTK-157
  `-declaration-refusal-on-error-invalid-value`: an enum violation is still
  `invalid_field`.
- AH-CTK-171: a `pre_tool_call` transform naming `output` lacks its
  required `tool_call` and is still `verdict_invalid`.
- AH-CTK-184: a malformed `extensions` namespace is still invalid.

Other evidence:

- `spec/scripts/schema-openness.test.mjs` (in the schema-lint CI job) checks
  three things:
  - unknown members validate on every object;
  - known member types, required members, discriminators and the
    `extensions` namespace are still enforced;
  - value sets stay closed: unknown decision, approval outcome, mode,
    `on_error`, profile, capability, `summary.reason`, `role`,
    `interception_point` and record mode are all rejected.
- `conformance/scripts/vector-schema.test.mjs` treats unmarked unknown
  members as valid responses.

**Coverage caveat:** the response schema's transform payload reuses the
request models. A structurally invalid replacement therefore fails response
validation first (`verdict_invalid`), so `host_error:transform_invalid` no
longer has a structural vector. It remains reachable through semantic checks.
