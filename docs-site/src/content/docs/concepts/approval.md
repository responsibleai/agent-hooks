---
title: The approval seam
---

A liftable deny (a `deny` carrying an `approval` block) may be lifted
by a host-registered approval resolver. The composition profile decides
when the seam is consulted; the seam itself has a deliberately small
contract.

The host hands the resolver a request:

```json
{
  "context_identity": "sha256:3be2d78f...",
  "interception_point": "pre_tool_call",
  "verdict": { "decision": "deny", "reason": "transfer_requires_approval", "approval": {} },
  "context": { "...": "may be redacted per host policy" }
}
```

The resolver returns `approve`, `reject`, or `unresolved`. An approval
carries `allow` in the draft; in 0.1 it may instead carry a
`transform`. A rejection carries a deny, and an unresolved decision
fails closed as `host_error:approval_unresolved`.

Two rules make the seam safe:

1. **The echo rule.** The resolution's `context_identity` must equal
   the request's byte for byte. A mismatch is rejected as
   `host_error:approval_identity_mismatch`.
2. **Escalation-time binding.** The identity in the request is computed
   from the context as presented to the resolver, after any transforms
   that folded earlier in the dispatch. A content-derived
   [identity provider](identity.md) binds the fields it hashes, not
   necessarily every field shown to the approver.

If the host also registers an approval redactor, the request's context
is redacted before the resolver sees it, and the identity is computed
from the redacted form. The default provider hashes only its required-field
projection, excluding optional envelope fields and removed values. Correlate
decisions with their host operations and bind any other decision-critical fields
separately or with a custom provider.

A host with no resolver enforces liftable denies as plain denies. The
seam is never consulted at `agent_shutdown` (there is nothing left to
approve) or in `evaluate_only` mode.
