# P-37: Selective schema openness for descriptive metadata

- **Status:** Draft
- **Created:** 2026-12-08
- **Author(s):** Caitie McCaffrey (@CaitieM20)
- **PR:** https://github.com/CaitieM20/agent-hooks/pull/37

See the [proposal process](README.md) for decision authority and lifecycle.

## Abstract

Keep unknown enforcement instructions invalid, while allowing additive
descriptive wire metadata where ignoring it cannot implement or bypass a
protocol control. Object closure and enum closure are separate decisions.
This proposal makes the shutdown summary extensible and documents existing
open locations and their limits. It does not open verdicts, hook response
envelopes, host declarations, approval envelopes or audit records, and it
does not widen any enum.

The implementation targets the mutable draft only. It updates TypeSpec,
normative prose, generated schemas and generated C# contracts, with focused
schema-level checks. Runtime SDK migration and cross-language CTK behavior
remain follow-up work; generation alone is not an SDK compatibility claim.

## The gap (Motivation)

The current upstream draft is not globally sealed. Request roots, metadata,
array elements and replacement values already accept unknown members, while
candidate request schemas reject unknown members on required object payloads.
This catches misspelled or unsupported action parameters, but also rejects
harmless additions such as `summary.elapsed_cpu_ms`. An open response
replacement can pass response validation and then fail candidate validation.
Without an explicit classification, consumers can mistake schema acceptance
for implementation of a new feature, or discard metadata on typed round trips.

Formal emitter sealing is unrelated: a declaration-built emitter refuses
configuration changes after construction. That invariant remains unchanged.

## Goals and non-goals

Permit descriptive additions without losing known-field validation or changing
decisions, dispatch, identities or audit projections. Keep the candidate gate,
fail-closed behavior, namespace ownership and released 0.1 contracts intact.
Do not introduce a generic critical-extension mechanism, new capability,
negotiation protocol, enum fallback or multi-language SDK overhaul.

## Specification

### Recommended normative semantics

The normative rule is in [draft §4.5](../../spec/draft/AGENT-HOOKS-DRAFT.md#45-unknown-members-and-selective-openness).
The following inventory distinguishes direct-member closure from nested values.

| Location | Classification and exact effect |
| --- | --- |
| Request root, `trace`, `usage` | Already open; unknown members are descriptive, not control instructions. Preserve them on forwarding and lossless round trips. |
| Shutdown `summary` | Open for descriptive telemetry. This is the only newly accepted candidate shape. `reason` and known counter constraints stay enforced. No shutdown transforms are introduced. |
| Required candidate `agent_init`, `input`, `model`, `response`, `tool_call`, `tool_result`, `output` | Keep closed at the direct-member level. Their tool availability, attribution, dispatch or output meaning can affect enforcement. Reject additions before dispatch; reject additions from otherwise valid replacements at candidate validation. |
| `messages[]`, `response.tool_calls[]`, `tools[]` | Keep existing open element shapes, with known required members and types. These are application data, not a new metadata-only channel. |
| `model.params`, JSON content, tool arguments and result values | Keep existing application/provider-defined value domains. The schema does not establish support for arbitrary provider controls. |
| Request/response `extensions` | Keep the current namespace grammar, reserved namespaces, ownership, forwarding, metadata-only response semantics and response size limit. No `crit` mechanism. |
| Hook response envelope; allow/deny/transform verdict; transform selector | Keep closed. Unknown decisions, verdict members or transform selectors remain invalid. Replacement values retain their current open response shape, subject to the candidate gate. |
| Verdict warnings and evidence | Keep closed, despite being described as metadata: warnings enter the audit projection and evidence has its own pointer contract and limits. `verification_pointers` remains an open string-valued map. |
| Deny `approval` parameters | Keep the existing open resolver-facing object. This is not inert telemetry: required unsupported parameters must not be silently treated as satisfied. No new parameter semantics. |
| Approval request/resolution envelopes | Keep closed, including outcome-dependent shapes. The request's liftable-deny carrier remains structurally open for existing host-synthesized verdicts; semantic verdict validation still applies. Its embedded context retains context rules. |
| Entire host declaration, including informative `host` and all configuration/surface/binding objects | Keep closed, except existing `bindings[].config` and `extensions` values. Keeping the resolved document contract strict avoids partially implemented declarations or canonicalization ambiguity. Binding config is owner-defined and may control enforcement; it is not an ignore-unknown metadata bag. |
| Interception record and its trace, composition, verdict projection, warning projection and slots | Keep closed and payload-free. Do not copy unknown request metadata into the record. |

Unknown descriptive members have no Agent Hooks enforcement semantics,
including recursively nested values. An unknown `summary.policy.bypass`
does not activate a policy feature. Consumers must not promote any such value
into mode, approval, composition, capability, identity-provider selection or
execution. When data is action-bearing or a provider requires a new control,
use explicit supported contracts; do not smuggle it into an open metadata bag.

Unknown members must survive forwarding and lossless decode/re-encode as JSON
values. Explicit approval redaction remains permitted. This is not a promise
of byte-for-byte transport retention.

### Schema and wire impact

Authoritative source is **TypeSpec**, not the historical TypeScript generator.
Change `Summary` and `AgentShutdownRequest` in
[`agent-context.tsp`](../../spec/draft/schema/src/agent-context.tsp), then run
`pnpm generate`. Commit all resulting draft schema and C# contract outputs;
do not manually edit generated documents or refresh SDK schema mirrors alone.

Illustrative accepted addition:

```json
{
  "spec": "agent-hooks/draft",
  "interception_point": "agent_shutdown",
  "timestamp": "2026-12-08T16:00:00Z",
  "summary": {
    "reason": "completed",
    "elapsed_cpu_ms": 25,
    "telemetry": { "retries": 2 }
  }
}
```

Changing the reason to `paused` is still invalid. Adding an unknown direct
member to `input` is still invalid at the candidate gate. An unknown root
response member such as `bypass` remains invalid even with decision `allow`.

### Enum and unknown-field compatibility

No enum is widened. Unknown `decision`, `interception_point`, approval
`outcome`, mode, profile, capability, failure posture or control knob value is
rejected. `input.role` is security-relevant attribution and stays closed.
Although `summary.reason` is descriptive, adding custom telemetry already
solves the demonstrated gap; there is no demonstrated need to weaken its
portable lifecycle vocabulary. Already open message roles,
`response.finish_reason`, interceptor reasons and binding-kind names retain
their current contracts, including reserved reason prefixes and registered
resolver checks. Unknown enum values are never coerced to `allow` or mapped
to a success-shaped default.

### Whole replacements and identities

Section 5.1.2.4 remains full replacement, not merge patch. A forwarding SDK
preserves unknown fields; an interceptor creating a replacement must
explicitly carry the unknown application members it intends to retain.
Omitted members inside the target disappear. A host must not restore them
from the original snapshot, since that could undo intentional sanitization.
Members outside the replaced target remain unchanged. Candidate validation
continues after response validation and before any atomic commit.

The JCS required-field projection is unchanged, in particular
`summary.{reason}`. Additional summary telemetry is excluded from that hash,
as are existing optional counters. Unknown JSON inside a required arbitrary
value, such as `tool_call.args`, remains part of that required value's
preimage; object openness does not make all unknown data identity-free.
Custom identity providers still receive the raw context and may bind
additional members. Approval echo, canonicalization, record projection and
resolved-declaration hashing are unchanged.

## Rationale

### Options considered

| Option | Benefits | Costs and risks |
| --- | --- | --- |
| A. Keep all current candidate payloads closed | No runtime migration; catches typos | Rejects harmless shutdown telemetry; leaves unknown-member handling implicit |
| B. Open every object and enum | Maximum syntactic evolution | Can silently ignore controls or misinterpret decisions; weakens audit and declaration contracts |
| C. Open only demonstrated descriptive locations (recommended) | Small acceptance change, explicit safety boundary, known-value validation retained | Does not solve general action-payload evolution; requires lossless metadata handling |
| D. Generic critical-extension list | Can express must-understand semantics | Adds negotiation, dependency and failure semantics without an identified use case |

### Recommendation (for discussion)

Choose C. Keep enforcement-bearing contracts strict, retain already open
application values, and open only shutdown telemetry. Future openings require
an object-by-object argument, especially where a nested provider value affects
execution. This is a conservative recommendation, not recorded maintainer
consensus. P-183's hook-specific candidate validation and P-193's specification
version selection remain applicable; neither is superseded.

## Security and privacy

All accepted data remains subject to interoperable JSON/I-JSON constraints.
Duplicate member names must be rejected before ordinary parsing loses them,
at every depth; schema validation cannot detect duplicates after parsing.
Non-finite numbers, lone surrogates, existing size bounds and required-field
validation are not relaxed. No new automatic dereferencing is introduced.
Hosts must continue applying transport/resource bounds to untrusted input.

Unknown metadata may contain sensitive or large values. Do not put credentials
or authenticated identity claims there, log it indiscriminately, or copy it
into the payload-free audit record. Lossless forwarding increases the need
for explicit redaction at the existing approval boundary. An implementation
that interprets unknown metadata as a control violates this boundary; accepting
the data is not evidence that the feature is supported.

## Backward compatibility

This is draft-only and changes no released artifacts or conformance claims.
Existing valid instances stay valid. Older strict candidate validators can
reject new summary telemetry; producers must omit it until the receiving
draft implementation supports this revision. Existing lossy typed codecs
may accept but discard additions; acceptance alone is insufficient migration.

Under VERSIONING.md, optional descriptive fields fit the additive MINOR
category for a future numbered cut; the draft itself changes in place.
No MAJOR-listed decision, composition, required field or fail-closed semantic
changes. No declaration-contract or SDK package version is changed here.
A wire version and supported declared capabilities, not unknown-member
acceptance, select enforcement semantics. This adds no capability handshake
or new conformance capability. Draft revision binding remains follow-up #188.

## SDK surface and implementation impact

Draft source and generated contracts may advance before SDK implementations.
The generated C# contract delta is mechanical, not a runtime migration.
Do not independently copy the new schema over a runtime's packaged draft
mirror. Do not weaken released gates, mark failed checks successful, or claim
five-SDK compatibility from these schema tests.

Follow-up implementation must update Rust candidate validation and JSON
round-trip handling, the Rust-backed Python/TypeScript/Go adapters and typed
builders, and native .NET validation/converters together with their draft
mirrors. Verify preservation at raw-to-typed, FFI and typed-to-raw boundaries,
approval redaction, and sequential transform snapshots. A codec unable to
retain unknown metadata must be fixed before claiming this draft behavior;
silently discarding it is not an acceptable fallback.

No language-wide SDK API redesign is included. Declaration sealing APIs,
released-version codecs and identity algorithms are unchanged.

## Conformance and tests

The PR adds schema-level cases in `spec/scripts/schema-openness.test.mjs`
to required schema validation, not runtime SDK tests. It compiles every
draft schema and covers both sides of the boundary:

| Case | Expected result |
| --- | --- |
| Nested shutdown telemetry, trace/root additions, usage counters | Accepted by applicable candidate schemas; shutdown also by context union |
| Unknown shutdown reason, invalid known counter | Rejected |
| Unknown direct member on each action-bearing candidate payload | Rejected |
| Unknown response/verdict control, decision, approval outcome or declaration config | Rejected |
| Invalid extension namespace syntax | Rejected |
| Open input replacement carrying an unknown direct member | Response accepted, candidate rejected |

Follow-up draft CTK vectors must pin runtime pass-through and lossless
round trips, nested unknown metadata never controlling enforcement, unchanged
identity for summary telemetry, unchanged payload-free records, explicit
redaction, and whole-replacement omission versus outside-target preservation.
Run those vectors across all five SDKs before treating the behavior as
implemented. Existing released tests remain required; known draft lag remains
advisory under project policy and must be reported, not hidden.

The prototype's differential check against upstream main
`759811888b7d5b852ce1572daa06a8c40f5196c7` evaluates 540,423 instances:
44 newly accepted shutdown cases and zero narrowed cases. Generated .NET
contract round trips include the new telemetry example. The local advisory
.NET draft suite still has 54 failures, reproduced on an untouched snapshot
of that upstream revision; these conformance/approval migration gaps are not
repaired or suppressed by this proposal.
