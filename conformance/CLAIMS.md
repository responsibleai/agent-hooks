# Conformance claims

> **A conformance claim is not a security certification.** It attests
> that the host adapter honours the verdict contract under CTK
> conditions — a hermetic run with a mocked model and tools. It does
> not test adversarial bypass, does not assure that the production
> code path matches the harness, and says nothing about the
> interceptors registered in production. See [`SECURITY.md`](../SECURITY.md)
> and [spec §1.4](../spec/0.8/AGENT-HOOKS-0.8.md#14-trust-model-and-non-goals).

A host is **conformant** when it passes 100% of the CTK vectors
applicable to its **declared surface** (spec §13.1): its capability
subset (§3.2), the composition profiles and knob values it supports
(§7.2), and its identity provider (§10.1). There are no tiers, levels,
or baseline profiles — the claim attaches the CTK's **per-part report**
(runner results grouped by each vector's `part` tag), which
communicates *what was exercised*, not a tier name.

A claim with a non-default posture (§13.1) MUST state it (e.g.
`tool_seam_host_error: terminate` — the host terminates the turn on a
`host_error:*` deny at the tool seam, which §6.2 permits); the report's
passing vectors attest that posture's outcomes, not the default's. A
claim whose cited declaration or code registrations set
`on_error: continue` for any binding (§6.3.1) MUST state
`on_error: continue` and name the bindings, or say "document default"
when `configuration.failure.on_error` is `continue`; the claim tuple
is unchanged. A
claim with `identity_provider: null` MUST state that its records and
approvals are identity-unbound (§10.1). A claim with a host-defined
provider MUST disclose whether the provider is **content-derived**
(a pure function of the projected context, like `jcs-sha256`) or not —
approval binding and record correlation are only as strong as that
property (§10.1). A claim with
`buffered_output: false` MUST state that a `deny` at `output` cannot
retract already-streamed content (§12.1a); one whose host mediates
incrementally under the §12.1 exception MUST also state the exposure
bound its accounting discipline enforces and MUST declare
`incremental_output`, so the `streaming/incremental` vectors
(`AH-CTK-110`–`AH-CTK-113`) run against that discipline instead of
being skipped.

A claim MAY cite a host declaration document (spec §7.7). It then cites
the file whose resolved surface the CTK run used, at the claimed
commit, and that document carries an explicit `surface`. The claim
tuple is unchanged; name the file in the Notes column.

A claim names a released specification version. SDK CTK runs currently
use the version-matched `conformance/0.1/` suite. The numbered
[`conformance/0.8/`](0.8/) suite is published with the specification
and does not change the SDK test target. The separate
`conformance/draft/` suite is for repository-level draft validation and
is not an SDK conformance target yet. Every SDK runner refuses a report
that names `agent-hooks/draft` ([RUNNER.md](RUNNER.md)).

The three rows below predate per-version conformance: each ran the kit
as it stood at the commit it cites, not a test set frozen with a
specification version. Per-version test sets and claim digests are
[#184](https://github.com/responsibleai/agent-hooks/issues/184).

| Framework | Adapter version | Spec | Capabilities | Profiles | Identity provider | SDK | Report | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| reference-agent | 0.1.0 | agent-hooks/0.1 | model_calls, tool_calls, int64_json (not typescript), host_declaration | all four (§7.2), all knobs | jcs-sha256 (+ null, vector-scoped) | python, typescript, dotnet, go, rust | (CI: CTK self-test, all parts) | In-tree reference |
| [agent-control-spec](https://github.com/responsibleai/agent-control-spec) | 0.4.0-beta.1 | agent-hooks/0.1 | model_calls, tool_calls, int64_json | all four (§7.2), all knobs | jcs-sha256 (+ null, vector-scoped) | rust@0.1.0-beta.2 | [per-part report](https://github.com/responsibleai/agent-control-spec/blob/v0.4.0-beta.1/conformance/agent-hooks/REPORT.md) — 46/73 against the v0.1.0-beta.2 corpus (73 vectors, commit `064173e`), 0 failed, 27 capability-gated skips (22 host_declaration, 4 incremental_output, 1 bigint_json undeclared): 100% of applicable vectors | Policy decision runtime; engine registered as the interceptor behind a first-party harness over the production emitter loop |
| [agent-framework](https://github.com/microsoft/agent-framework) (Microsoft Agent Framework, Python) | core 1.13.0 (`4b1afd9052`, #7515) | agent-hooks/0.1 | model_calls, tool_calls, int64_json, bigint_json | all four (§7.2), all knobs | jcs-sha256 (+ null, vector-scoped) | python@0.1.0a5 (source, `4f7af78`) | [per-part report](claims/maf/REPORT.md) — 47/51 pass, 4 capability-gated skips (incremental_output undeclared): 100% of applicable vectors | Middleware bundle over the production agent loop; harness + report in [claims/maf/](claims/maf/). Declared posture `tool_seam_host_error: terminate` (§6.2's terminate clause; the 13 tool-seam `host_error:*` vectors attest that posture's outcomes). Supersedes the 33/47 cross-validation report (#66); the blocking CTK gaps were #68/#69, fixed in #72. |

## Filing and acceptance

A claim is filed as a PR adding one row to the table above. Required
artefacts, in the PR:

1. **The per-part CTK report** (runner output grouped by `part`) from
   a run against the claimed adapter version, linked or attached —
   100% pass on the declared surface, skips only from undeclared
   capabilities.
2. **Harness description**: which SDK runner, and how the harness
   wires the framework — specifically confirming it drives the
   framework's **production dispatch path** with only model/tool I/O
   mocked (a harness that re-implements dispatch attests nothing).
3. **Host declaration**, when the claim cites one: the document's path
   or URL at the claimed commit, with an explicit `surface`, and the
   `host_declaration` capability in the declared surface so the
   `declaration/*` parts appear in the report.
4. **Disclosure flags** where applicable: a non-default posture
   (`tool_seam_host_error: terminate`) → the claim states it;
   `on_error: continue` on any binding or as the document default
   (§6.3.1) → the claim states it and names the bindings or says
   "document default";
   `identity_provider: null` →
   the claim states records/approvals are identity-unbound;
   custom provider → content-derived or not; `buffered_output: false`
   → the claim states a deny at `output` cannot retract streamed
   content, plus the exposure bound and the `incremental_output`
   declaration (its report then covers the `streaming/incremental`
   part) when the host mediates incrementally under the §12.1
   exception.

Acceptance is by CODEOWNERS review (`conformance/` owner). The
reviewer checks: the report matches the declared surface tuple; the
report's vector inventory matches the spec version claimed; the
production-path confirmation is present; disclosure flags are
consistent. Where the adapter is open source, the reviewer MAY re-run
the CTK before accepting. Acceptance records the claim; it is not an
endorsement, and rows may be removed if a claim is later found not to
reproduce.
