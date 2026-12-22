// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
namespace AgentHooks;

/**
 * The liftable deny being consulted: an interceptor's (passes §5) or the
 * host-synthesized §7.5 shape, whose reason is a
 * reserved host_error:* string that §5 forbids interceptors to emit — so this
 * member is validated against the §5 schema only when its reason is not
 * host_error:*.
 */
model LiftableDeny {
  decision: Decision.Deny;
  ...Record<unknown>;
}

// Example: [request](../examples/ApprovalRequest/collection-access.json)
/** What the host hands the resolver (§9). */
@jsonSchema
@summary("Agent Hooks approval request")
model ApprovalRequest {
  /** Identity of the context as presented for approval, including any redaction; null without a provider (§9, §10.1). */
  context_identity: string | null;
  interception_point: OpenInterceptionPoint;
  verdict: LiftableDeny;

  /** The AgentContext as presented to the resolver. MAY be redacted per host policy. */
  context?: AgentContext;
}

/** How a consultation ended (§9). */
enum Outcome {
  Approve: "approve",
  Reject: "reject",
  Unresolved: "unresolved",
}

model ResolutionBase {
  /**
   * MUST equal the request's context_identity byte for byte (echo rule, §9);
   * null echoes as null.
   */
  context_identity: string | null;
}

// Example: [approve](../examples/ApprovalResolution/approve-allow.json)
/** approve: the resolver lifts the deny with an allow verdict. */
model ApproveResolution {
  ...ResolutionBase;
  outcome: Outcome.Approve;
  verdict: AllowVerdict;
}

// Example: [reject](../examples/ApprovalResolution/reject.json)
/** reject: the resolver keeps a deny. */
model RejectResolution {
  ...ResolutionBase;
  outcome: Outcome.Reject;
  verdict: DenyVerdict;
}

// Example: [unresolved](../examples/ApprovalResolution/unresolved.json)
/**
 * unresolved: no decision; the deny stands and no verdict is carried.
 * A `verdict` member, even null, is invalid here despite openness (§4.5).
 */
@extension("not", #{ required: #["verdict"] })
model UnresolvedResolution {
  ...ResolutionBase;
  outcome: Outcome.Unresolved;
}

/** What the resolver returns (§9). */
@jsonSchema
@summary("Agent Hooks approval resolution")
union ApprovalResolution {
  ApproveResolution,
  RejectResolution,
  UnresolvedResolution,
}
