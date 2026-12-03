---
title: Conformance
---

Conformance is a checkable claim, not a badge. A host declares its
surface, runs the Conformance Test Kit, and publishes the per-part
report. There are no tiers and no baseline profile: the single bar is
passing 100% of the vectors applicable to what you declared.

## The kit

The CTK is organized into version-matched suites: the released 0.1
corpus under `conformance/0.1/vectors/` and the draft corpus under
`conformance/draft/vectors/`. The .NET SDK supports the draft only; the
non-blocking advisory `draft-tests` job runs every draft vector against
it, including IDs also present in the released suite.
Each vector scripts a scenario against a mocked model and tools: deny
at each point, transform fold-through and write-back, approval flows
including echo-rule violations, every composition profile and knob,
fail-closed paths (interceptor crash, malformed verdict, invalid
context), and identity edge cases such as integers JSON cannot
represent faithfully. Golden identity vectors additionally pin the
default provider's exact bytes.

## Implementing a harness

Your adapter implements a small harness interface (a name, a declared
surface and a run method). The runner supplies an emitter carrying its
scripted interceptors; your harness drives your host through a scenario
with it and reports the outcome and which tools actually ran, while the
runner captures the contexts your host emitted and the records it
produced.
The interface and a reference implementation ship with the .NET SDK
(`AgentHooks.Conformance`); `conformance/HARNESS.md` in the repository is the
authoritative guide.

## Declaring a surface

A declaration states what you implement:

- interception-point capabilities (a pure tool router may omit the
  model-call points),
- value-domain capabilities (a JavaScript host cannot observe a JSON
  integer beyond 2^53 without rounding, so it cannot claim
  `int64_json`),
- the composition profiles and knob values you support,
- your identity provider.

The runner selects the applicable vectors and produces a report
grouped by part:

```text
| Part                              | Passed | Failed |
| approval_seam                     | 8      | 0      |
| composition/parallel_strictest    | 3      | 0      |
| enforcement/evaluate_only         | 1      | 0      |
| identity_provider                 | 4      | 0      |
| ...                               |        |        |
```

## Claims

A claim is the tuple (framework, adapter version, spec version,
capabilities, profiles, identity provider, SDK) plus the report,
recorded in `conformance/CLAIMS.md`. A claim with a `null` identity
provider must state that its approvals and records are identity-
unbound.

:::note[Not a certification]
A conformance claim attests that your adapter honours the verdict
contract under CTK conditions with mocked model and tools. It is
not adversarial testing, it does not prove your production code
path matches the harness, and it says nothing about the
interceptors you register. The trust model in §1.4 of the
specification is normative on this point.
:::
