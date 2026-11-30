// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
@baseUri("https://responsibleai.github.io/agent-hooks/schema/draft/")
namespace AgentHooks;

/** Enforcement modes (§8). */
enum Mode {
  Enforce: "enforce",
  EvaluateOnly: "evaluate_only",
}

/** Composition profiles (§7.1), in §7.2 table order. */
enum CompositionProfile {
  SequentialFirstDeny: "sequential/first_deny",
  SequentialRunAll: "sequential/run_all",
  ParallelStrictest: "parallel/strictest",
  ParallelUnanimous: "parallel/unanimous",
}

/** Values of the on_approval knob (§7.2). */
enum OnApproval {
  Stop: "stop",
  Resume: "resume",
}

/** Values of the on_disagreement and on_transform_conflict knobs (§7.2). */
enum ConflictResolution {
  Deny: "deny",
  Approval: "approval",
}

/** Host-synthesized deny reasons (§11). */
@jsonSchema
enum HostErrorReason {
  ContextInvalid: "host_error:context_invalid",
  InterceptorFailed: "host_error:interceptor_failed",
  InterceptorTimeout: "host_error:interceptor_timeout",
  VerdictInvalid: "host_error:verdict_invalid",
  TransformInvalid: "host_error:transform_invalid",
  TransformConflict: "host_error:transform_conflict",
  CompositionDisagreement: "host_error:composition_disagreement",
  ApprovalResolverFailed: "host_error:approval_resolver_failed",
  ApprovalUnresolved: "host_error:approval_unresolved",
  ApprovalIdentityMismatch: "host_error:approval_identity_mismatch",
  AdapterUnsupported: "host_error:adapter_unsupported",
  NoInterceptor: "host_error:no_interceptor",
  StreamingUnsupported: "host_error:streaming_unsupported",
}

/**
 * Namespaced extensions (§4.6): any value under a key that follows the
 * namespace rule.
 */
@extension("propertyNames", #{ pattern: "^[a-z][a-z0-9_]*$" })
model Extensions is Record<unknown>;

/** An open JSON object, not an arbitrary JSON value. */
model JsonObject is Record<unknown>;
