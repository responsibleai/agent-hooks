// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
@baseUri("https://responsibleai.github.io/agent-hooks/schema/draft/")
namespace AgentHooks;

/**
 * An open value set (§4.5): the known values of T, or any other string a
 * later version may define. Unknown values take the fail-safe handling §4.5
 * assigns to their member.
 */
alias Open<T> = T | string;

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

/**
 * Reserved host_error reasons (§11). A host MUST use these values, and only
 * these, when it synthesizes a deny per §6.3, §5.2, §7.5, §9 or §10.3.
 * Interceptors MUST NOT emit a reason with the host_error: prefix.
 */
@jsonSchema
enum HostErrorReason {
  /**
   * The host could not construct a schema-valid request, or the jcs-sha256
   * identity provider rejected its value domain (§10.2).
   */
  ContextInvalid: "host_error:context_invalid",

  /** An interceptor raised or returned a non-JSON value. */
  InterceptorFailed: "host_error:interceptor_failed",

  /** An interceptor exceeded the host timeout. */
  InterceptorTimeout: "host_error:interceptor_timeout",

  /**
   * An interceptor returned a value that fails the matching hook response
   * schema (§5).
   */
  VerdictInvalid: "host_error:verdict_invalid",

  /** A validated whole-member replacement could not be applied (§5.1.2.4). */
  TransformInvalid: "host_error:transform_invalid",

  /**
   * Two or more transforms against the same snapshot in a parallel profile
   * (§7.5).
   */
  TransformConflict: "host_error:transform_conflict",

  /** Non-unanimous outcome under parallel/unanimous (§7.5). */
  CompositionDisagreement: "host_error:composition_disagreement",

  /** The approval resolver raised or timed out. */
  ApprovalResolverFailed: "host_error:approval_resolver_failed",

  /** The approval resolver returned outcome: unresolved. */
  ApprovalUnresolved: "host_error:approval_unresolved",

  /** The resolution's context_identity violated the echo rule (§9). */
  ApprovalIdentityMismatch: "host_error:approval_identity_mismatch",

  /** The host adapter cannot emit this interception point. */
  AdapterUnsupported: "host_error:adapter_unsupported",

  /** An enforce-mode emission with zero registered interceptors (§7). */
  NoInterceptor: "host_error:no_interceptor",

  /** The host cannot satisfy §12 for a streaming response. */
  StreamingUnsupported: "host_error:streaming_unsupported",
}

/**
 * Reserved host_warning reasons (§11.1), placed on the allow a host
 * substitutes under on_error: continue (§6.3.1). Interceptors MUST NOT emit a
 * warning reason with the host_warning: prefix; a host treats such a verdict
 * as host_error:verdict_invalid (§5).
 */
@jsonSchema
enum HostWarningReason {
  /**
   * A registration whose on_error is continue failed (raised, timed out or
   * returned an invalid verdict); the host substituted an allow in its slot and
   * continued (§6.3.1). The message names the binding and the host_error
   * reason.
   */
  ControlFailed: "host_warning:control_failed",
}

/**
 * Namespaced extensions (§4.6): any value under a key that follows the
 * namespace rule.
 */
@extension("propertyNames", #{ pattern: "^[a-z][a-z0-9_]*$" })
model Extensions is Record<unknown>;

/** An open JSON object, not an arbitrary JSON value. */
model JsonObject is Record<unknown>;
