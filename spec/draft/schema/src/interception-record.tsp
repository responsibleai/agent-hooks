// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
namespace AgentHooks;

/** Presence only; members are stripped by the projection. */
model ApprovalPresence {
}

/** Warning metadata retained in a payload-free record projection. */
model WarningProjection {
  reason?: string;
  message?: string;
}

/**
 * A payload-free projection of the combined verdict (§10.3): transform
 * details are omitted, approval members stripped, messages truncated to
 * 256 UTF-8 bytes.
 * warnings[].reason may carry host_warning:control_failed (§6.3.1, §11.1).
 */
model VerdictProjection {
  decision: Decision;
  /**
   * Known host-synthesized values are listed by HostErrorReason (§11);
   * interceptor-defined reasons remain open strings.
   */
  reason?: string;
  message?: string;
  warnings?: WarningProjection[];
  evidence?: Evidence;
  result_labels?: string[];
  approval?: ApprovalPresence;
}

/** Payload-free W3C Trace Context correlation identifiers (§4.1, §10.3). */
model Trace {
  /** Hexadecimal identifier of the distributed trace. */
  trace_id?: string;
  /** Hexadecimal identifier of the span. */
  span_id?: string;
}

/** The host_error reasons a continue posture may substitute for (§6.3.1). */
union SubstitutedFor {
  InterceptorFailed: "host_error:interceptor_failed",
  InterceptorTimeout: "host_error:interceptor_timeout",
  VerdictInvalid: "host_error:verdict_invalid",
  string,
}

/** Payload-free summary of one interceptor's verdict (§10.3). */
model VerdictSlot {

  @minValue(0)
  index: safeint;

  decision: Decision;
  reason?: string;

  /** Host-chosen payload-free registration identifier for the interceptor at index (§10.3). */
  name?: string;

  /**
   * Present iff this slot's verdict is the allow the host substituted under
   * on_error: continue (§6.3.1): the host_error reason the §6.3 deny would have
   * carried. The entry's decision is allow and reason is absent.
   */
  substituted_for?: SubstitutedFor;
}

/** Consultation outcomes a record names (§7.6). */
union ResolvedBy {
  Approval: "approval",
  Rejection: "rejection",
  string,
}

// Example: [allow](../examples/InterceptionRecord/allow.json)
// Example: [approved transform](../examples/InterceptionRecord/approved-transform.json)
// Example: [continued timeout](../examples/InterceptionRecord/continued-after-timeout.json)
/**
 * Host-side record of one emission (§10.3). Payload-free:
 * identities (when a provider is declared) bind the record to the exact
 * pre/post-composition context; decided_by provides attribution; composition
 * makes the record interpretable without out-of-band host configuration.
 *
 * Two rules relate members and cannot be typed, so they are written as JSON
 * Schema in the allOf extension below and copied through by the emitter: verdicts
 * is REQUIRED under the multi-verdict profiles (§7.4), and the identities are
 * null when identity_provider is null (§10.3).
 */
@summary("Agent Hooks — interception record")
@extension(
  "allOf",
  #[
    #{
      `if`: #{
        properties: #{
          composition: #{
            type: "object",
            properties: #{
              profile: #{
                `enum`: #[
                  "sequential/run_all",
                  "parallel/strictest",
                  "parallel/unanimous"
                ],
              },
            },
          },
        },
      },
      then: #{ required: #["verdicts"] },
    },
    #{
      description: "§10.3: identities are null when identity_provider is null.",
      `if`: #{ properties: #{ identity_provider: #{ `const`: null } } },
      then: #{
        properties: #{
          input_identity: #{ `const`: null },
          enforced_identity: #{ `const`: null },
        },
      },
    }
  ]
)
@jsonSchema
model InterceptionRecord {
  interception_point: OpenInterceptionPoint;
  mode: Mode;
  verdict: VerdictProjection;

  /** Provider output before dispatch. Null iff the provider is null or the emission was rejected before dispatch (§10.3). */
  input_identity: string | null;

  /** Provider output after composition (post-fold in sequential profiles). Equals input_identity if no transform was applied or mode is evaluate_only. */
  enforced_identity: string | null;

  /**
   * The declared identity provider (§10.1): "jcs-sha256", a host-defined id
   * (name rules enforced: ^[a-z][a-z0-9_-]*$ and never a jcs prefix), or null
   * (identity-unbound).
   */
  @pattern("^(jcs-sha256|(?!jcs)[a-z][a-z0-9_-]*)$")
  identity_provider: string | null;

  /**
   * OPTIONAL. The context's RFC 3339 UTC timestamp as an instant (§10.3); absent
   * when the context lacked the field. This is the event time for audit sinks.
   */
  timestamp?: utcDateTime;

  /**
   * OPTIONAL. W3C Trace Context identifiers echoed from the context's optional
   * trace block (§4.1, §10.3); absent when the context carried neither member.
   * Lets audit sinks join the record to the host's distributed trace.
   */
  trace?: Trace;

  /**
   * Registration index of the interceptor whose verdict won aggregation or whose
   * liftable deny was consulted (§7.6). A §6.3 failure deny carries the failing
   * interceptor's index. Null for pure allow, transform-application failures,
   * and profile-synthesized verdicts (§10.3).
   */
  @minValue(0)
  decided_by?: safeint | null;

  /** Profile and resolved values of exactly the knobs it consults (§7.2, §10.3). */
  composition: {
    profile: CompositionProfile;
    on_approval?: OnApproval;
    on_disagreement?: ConflictResolution;
    on_transform_conflict?: ConflictResolution;
  };

  /**
   * Payload-free per-interceptor summary. REQUIRED in multi-verdict profiles
   * (sequential/run_all, parallel/*) and whenever any slot carries
   * substituted_for (§6.3.1); otherwise OPTIONAL in sequential/first_deny.
   */
  verdicts?: VerdictSlot[];

  /**
   * true iff one or more registered interceptors were never invoked in this
   * emission (short-circuit, approval-stop, or a failed fold-transform). Defined
   * for the sequential profiles (§7.4).
   */
  fold_truncated?: boolean;

  /**
   * Consultation outcome (§7.6, §10.3): "approval" iff a permit resolution
   * substituted for a verdict; "rejection" iff the seam was consulted and did not
   * lift the deny; absent iff never consulted.
   */
  resolved_by?: ResolvedBy;

  /** Number of interceptors registered for this point at emission time (§7.7.5, §10.3). */
  @minValue(0)
  interceptors_registered: safeint;
}
