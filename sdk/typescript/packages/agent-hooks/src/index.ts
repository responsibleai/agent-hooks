// Copyright (c) Microsoft. All rights reserved.

/**
 * agent-hooks: framework-neutral agent lifecycle hook contract.
 * Implements AGENT-HOOKS-0.1. Lifted and adapted from
 * `policy-engine/sdk/node/src/index.ts`.
 */

import { native, AgentHooksCoreError } from "./native.js";
export { AgentHooksCoreError };

/** The wire string of specification 0.1 (§4.1 `spec`). */
export const SPEC_VERSION_0_1 = "agent-hooks/0.1";

/** The wire string of the draft specification, `spec/draft/`. The draft
 * changes without notice and is never claimed; a cut copies it to a
 * numbered version with a wire string of its own (VERSIONING.md). */
export const SPEC_VERSION_DRAFT = "agent-hooks/draft";

/** The specification versions this SDK supports, oldest first; each
 * names a `spec/<entry>/` folder, and the last numbered entry is the
 * newest released version (VERSIONING.md). None is a default: a host
 * names the version it runs under when it builds a context or an
 * emitter ({@link SPEC_VERSION_0_1} or {@link SPEC_VERSION_DRAFT}), or
 * in its declaration's `spec` member. A test pins it to the core. */
export const SUPPORTED_SPEC_VERSIONS: readonly string[] = Object.freeze(["0.1", "draft"]);

/** The wire strings of {@link SUPPORTED_SPEC_VERSIONS}, in the same order. */
export const SUPPORTED_SPEC_WIRE_VERSIONS: readonly string[] = Object.freeze(
  SUPPORTED_SPEC_VERSIONS.map((v) => `agent-hooks/${v}`),
);

/** Whether `wire` names a specification version this SDK supports. */
export function isSupportedSpecVersion(wire: unknown): wire is string {
  return typeof wire === "string" && SUPPORTED_SPEC_WIRE_VERSIONS.includes(wire);
}

/** The wire string `wire` when it names a supported specification
 * version; otherwise a `RangeError` naming the supported ones. Every
 * constructor that takes a version runs its argument through this. */
export function requireSpecVersion(wire: unknown, what = "spec"): string {
  if (isSupportedSpecVersion(wire)) return wire;
  throw new RangeError(
    `${what} must name a supported specification version, one of ${SUPPORTED_SPEC_WIRE_VERSIONS.join(", ")} (SUPPORTED_SPEC_VERSIONS); got ${JSON.stringify(wire)}`,
  );
}

/** Name of the default identity provider (§10.1, §10.2). */
export const JCS_SHA256 = "jcs-sha256";

export type JsonValue =
  | null
  | boolean
  | number
  | string
  | JsonValue[]
  | { [key: string]: JsonValue };

/** The closed set of agent lifecycle interception points (§3). */
export const InterceptionPoint = Object.freeze({
  AgentStartup: "agent_startup",
  Input: "input",
  PreModelCall: "pre_model_call",
  PostModelCall: "post_model_call",
  PreToolCall: "pre_tool_call",
  PostToolCall: "post_tool_call",
  Output: "output",
  AgentShutdown: "agent_shutdown",
} as const);
export type InterceptionPoint = (typeof InterceptionPoint)[keyof typeof InterceptionPoint];

/** Whether a `transform` verdict is permitted at `hp` (§3, §4.3). */
export function transformPermitted(hp: InterceptionPoint): boolean {
  return hp !== InterceptionPoint.AgentStartup && hp !== InterceptionPoint.AgentShutdown;
}

/** Verdict decision values (§5.1). Three, closed: `warn` is `allow` +
 * `warnings[]`; `escalate` is `deny` + an `approval` block. */
export const Decision = Object.freeze({
  Allow: "allow",
  Deny: "deny",
  Transform: "transform",
} as const);
export type Decision = (typeof Decision)[keyof typeof Decision];

/** Whether the action proceeds under `d` (§2 permit class). */
export function permits(d: Decision): boolean {
  return d === Decision.Allow || d === Decision.Transform;
}

/** Whether the host acts on verdicts (§8). */
export const EnforcementMode = Object.freeze({
  Enforce: "enforce",
  EvaluateOnly: "evaluate_only",
} as const);
export type EnforcementMode = (typeof EnforcementMode)[keyof typeof EnforcementMode];

/** Reserved `host_error:*` reasons a host synthesizes (§11). */
export const HostError = Object.freeze({
  ContextInvalid: "host_error:context_invalid",
  InterceptorFailed: "host_error:interceptor_failed",
  InterceptorTimeout: "host_error:interceptor_timeout",
  VerdictInvalid: "host_error:verdict_invalid",
  TransformInvalid: "host_error:transform_invalid",
  TransformTargetForbidden: "host_error:transform_target_forbidden",
  TransformConflict: "host_error:transform_conflict",
  CompositionDisagreement: "host_error:composition_disagreement",
  ApprovalResolverFailed: "host_error:approval_resolver_failed",
  ApprovalUnresolved: "host_error:approval_unresolved",
  ApprovalIdentityMismatch: "host_error:approval_identity_mismatch",
  AdapterUnsupported: "host_error:adapter_unsupported",
  StreamingUnsupported: "host_error:streaming_unsupported",
  NoInterceptor: "host_error:no_interceptor",
} as const);
export type HostError = (typeof HostError)[keyof typeof HostError];

/** Reserved `host_warning:*` reasons a host synthesizes (§11.1,
 * `spec/draft/schema/generated/HostWarningReason.json`). Under the draft interceptors MUST
 * NOT emit them; the §5 gate refuses such a verdict as
 * `host_error:verdict_invalid`. 0.1 reserves `host_error:*` only. */
export const HostWarning = Object.freeze({
  /** A registration whose `on_error` is `continue` failed and the host
   * substituted an allow for its slot (§6.3.1). */
  ControlFailed: "host_warning:control_failed",
} as const);
export type HostWarning = (typeof HostWarning)[keyof typeof HostWarning];

/** What a registration does when its interceptor fails (§6.3.1): the
 * interceptor raised, exceeded its timeout, or returned a value that
 * fails §5 validation. `deny` is the default and the fail-closed
 * posture. `continue` substitutes an allow carrying
 * `host_warning:control_failed` in the failing registration's slot,
 * records the underlying reason as `verdicts[].substituted_for` and
 * tells the principal. Nothing else is affected by this setting. */
export const OnError = Object.freeze({
  Deny: "deny",
  Continue: "continue",
} as const);
export type OnError = (typeof OnError)[keyof typeof OnError];

/** The three failures `on_error` covers (§6.3.1). */
export function isControlFailure(reason: string): boolean {
  return (
    reason === HostError.InterceptorFailed ||
    reason === HostError.InterceptorTimeout ||
    reason === HostError.VerdictInvalid
  );
}

/** What the host tells the principal when a control failed and the
 * action continued (§6.3.1). Payload-free: the registration label, the
 * reserved reason and the host-synthesized message, never context or
 * target content. */
export interface ControlFailureNotice {
  /** The interception point of the emission, when the context carried
   * a parseable one. */
  interception_point?: InterceptionPoint;
  /** Dispatch index of the failing registration (`verdicts[].index`). */
  index: number;
  /** The registration name (a declaration binding id) or
   * `interceptor-<index>` for an unnamed code registration. */
  binding: string;
  /** The underlying `host_error:*` reason, also recorded as
   * `verdicts[].substituted_for`. */
  reason: string;
  /** `<binding>: <reason>; host continued`. */
  message: string;
}

/** Host callback that relays a {@link ControlFailureNotice} to the
 * principal (§6.3.1): the user in an interactive session, otherwise
 * the agent through the host's own message channel. A notifier that
 * throws withdraws the continuation: the deny stands. */
export type ControlFailureNotifier = (notice: ControlFailureNotice) => void;

/** Options for {@link InterceptionEmitter.registerWithOptions} and
 * {@link InterceptionEmitter.registerManaged} (§7.7.5, §6.3.1). */
export interface RegistrationOptions {
  /** Payload-free name recorded on `verdicts[].name` (§10.3). */
  name?: string;
  /** Points the interceptor runs at; omitted binds every point. */
  at?: Iterable<InterceptionPoint>;
  /** Failure posture; `deny` when omitted. `continue` needs a
   * notifier set first ({@link InterceptionEmitter.setControlFailureNotifier}). */
  onError?: OnError;
}

/** Thrown by {@link InterceptionEmitter.registerWithOptions} and
 * {@link InterceptionEmitter.registerManaged} when a registration asks
 * for `on_error: continue` on an emitter under 0.1, which defines no
 * failure posture, or on one with no control failure notifier. Nothing
 * is registered then. */
export class RegistrationError extends Error {
  constructor(public readonly detail: string) {
    super(`registration refused: ${detail}`);
    this.name = "RegistrationError";
  }
}

/** A single `$target`-rooted replacement (§5.2). */
export interface Transform {
  /** Path rooted at `$target` (or the deprecated `$policy_target` alias). */
  path: string;
  value: JsonValue;
}

/** Opaque pointer to an offline-verifiable artefact (§5.3). */
export interface Evidence {
  artefact?: string | null;
  verification_pointers?: Record<string, string>;
}

/** A recorded concern that does not affect control flow (§5.1). */
export interface Warning {
  reason?: string | null;
  message?: string | null;
}

/** Interceptor return value (§5). */
export interface Verdict {
  decision: Decision;
  reason?: string | null;
  message?: string | null;
  /** Recorded concerns; permitted on any decision (§5.1). */
  warnings?: Warning[];
  /** Present only on `deny`: marks the deny as liftable by the approval
   * seam (§9). MAY be empty; reserved for approver-facing parameters. */
  approval?: Record<string, JsonValue>;
  transform?: Transform;
  evidence?: Evidence;
  result_labels?: string[];
}

/** Optional hosted/cross-process response envelope (§5.5). */
export interface InterceptorResponse {
  verdict: Verdict;
  extensions?: Record<string, JsonValue>;
}

/** Constructor sugar for the three-verdict vocabulary (§5.1). Merges
 * with the `Verdict` interface: `Verdict.warn(...)`, `Verdict.escalate(...)`. */
export const Verdict = Object.freeze({
  /** The trivial permit verdict. */
  allow(): Verdict {
    return { decision: Decision.Allow };
  },
  /** What earlier drafts called `warn`: an `allow` carrying one
   * warning (§5.1). */
  warn(reason?: string, message?: string): Verdict {
    return { decision: Decision.Allow, warnings: [{ reason, message }] };
  },
  /** A plain, final deny: no `approval` block, so the approval seam
   * cannot lift it (§5.1). */
  deny(reason?: string, message?: string): Verdict {
    return { decision: Decision.Deny, reason, message };
  },
  /** What earlier drafts called `escalate`: a liftable deny — denied
   * as-is unless the approval seam lifts it (§5.1, §9). */
  escalate(reason?: string, message?: string): Verdict {
    return { decision: Decision.Deny, reason, message, approval: {} };
  },
});

/** The trivial permit verdict. */
export const ALLOW: Readonly<Verdict> = Object.freeze({ decision: Decision.Allow });

/** Host-synthesized deny verdict for a §11 failure. */
export function hostErrorVerdict(err: HostError, message?: string): Verdict {
  return { decision: Decision.Deny, reason: err, message };
}

/** Host-synthesized **liftable** deny (§7.5 `"approval"` knob value):
 * the failure is consultable rather than final. */
export function hostErrorLiftable(err: HostError, message?: string): Verdict {
  return { ...hostErrorVerdict(err, message), approval: {} };
}

/** A deny carrying an `approval` block (§5.1). */
export function isLiftable(v: Verdict): boolean {
  return v.decision === Decision.Deny && v.approval != null;
}

// ---- Composition (§7) -------------------------------------------------------

/** The closed profile set (§7.2). */
export const CompositionProfile = Object.freeze({
  SequentialFirstDeny: "sequential/first_deny",
  SequentialRunAll: "sequential/run_all",
  ParallelStrictest: "parallel/strictest",
  ParallelUnanimous: "parallel/unanimous",
} as const);
export type CompositionProfile = (typeof CompositionProfile)[keyof typeof CompositionProfile];

/** `sequential/first_deny` knob (§7.4): what a permit resolution does
 * to the rest of the fold. */
export type OnApproval = "stop" | "resume";

/** `"deny" | "approval"` knob value (§7.5): synthesize a plain deny, or
 * a liftable one and consult the seam. */
export type SynthesisPolicy = "deny" | "approval";

/** The composition profile and knobs in effect for one emission
 * (§7.1, §10.3). Serialized verbatim into the record's `composition`
 * block. */
export interface CompositionConfig {
  profile: CompositionProfile;
  /** `sequential/first_deny` only. */
  on_approval?: OnApproval;
  /** `parallel/unanimous` only. */
  on_disagreement?: SynthesisPolicy;
  /** `parallel/strictest` only. */
  on_transform_conflict?: SynthesisPolicy;
}

/** Constructors for the closed profile set (§7.2). */
export const Composition = Object.freeze({
  /** The default: `sequential/first_deny` with `on_approval: stop`. A
   * default, not a conformance baseline — no profile is mandatory. */
  default(): CompositionConfig {
    return { profile: CompositionProfile.SequentialFirstDeny, on_approval: "stop" };
  },
  firstDeny(onApproval: OnApproval = "stop"): CompositionConfig {
    return { profile: CompositionProfile.SequentialFirstDeny, on_approval: onApproval };
  },
  runAll(): CompositionConfig {
    return { profile: CompositionProfile.SequentialRunAll };
  },
  strictest(onTransformConflict: SynthesisPolicy = "deny"): CompositionConfig {
    return {
      profile: CompositionProfile.ParallelStrictest,
      on_transform_conflict: onTransformConflict,
    };
  },
  unanimous(
    onDisagreement: SynthesisPolicy = "deny",
    onTransformConflict: SynthesisPolicy = "deny",
  ): CompositionConfig {
    return {
      profile: CompositionProfile.ParallelUnanimous,
      on_disagreement: onDisagreement,
      on_transform_conflict: onTransformConflict,
    };
  },
});

// ---- Identity provider (§10.1) ----------------------------------------------

/** The host-declared identity provider (§10.1):
 *
 * - `"jcs-sha256"` — the shipped default (§10.2); fail-closed I-JSON
 *   domain; in effect unless the host configures otherwise.
 * - `{name, fn}` — a host-supplied pure function. The echo and record
 *   rules (§10.1) still apply; the golden vectors do not.
 * - `null` — identity-unbound: approvals bind by correlation only;
 *   records carry `null` identities and self-describe as unbound. */
export type IdentityProvider =
  | typeof JCS_SHA256
  | { name: string; fn: (ctx: AgentContext) => string }
  | null;

/** Wire-shaped agent context (§4). Required core typed; conditional and
 * optional fields indexed. */
export interface AgentContext {
  spec: string;
  interception_point: InterceptionPoint;
  timestamp: string;
  sequence: number;
  agent: { id: string; framework: string; name?: string; version?: string };
  session: { id: string; started_at?: string; turn?: number };
  target: JsonValue;
  extensions?: Record<string, JsonValue>;
  [conditional: string]: JsonValue | undefined;
}

/** Payload-free per-interceptor summary on the record (§10.3). */
export interface VerdictSummary {
  index: number;
  decision: Decision;
  reason?: string | null;
  /** Host-chosen payload-free registration identifier (§10.3). */
  name?: string;
  /** Present iff the host substituted an allow for this registration's
   * failure under `on_error: continue` (§6.3.1, §10.3): the underlying
   * `host_error:*` reason. The entry's `decision` is then `allow` and
   * its `reason` absent. */
  substituted_for?: string;
}

/** Host-side record of one emission (§10.3).
 *
 * Payload-free by design: the identities (when a provider is declared)
 * bind the record to the exact pre/post-composition context without
 * duplicating the (possibly sensitive) payload into audit storage.
 * `composition` makes the record interpretable without out-of-band
 * knowledge of host configuration. */
export interface InterceptionRecord {
  interception_point: InterceptionPoint;
  mode: EnforcementMode;
  /** The combined verdict (§7.3), possibly host-synthesized or
   * approval-substituted. */
  verdict: Verdict;
  /** Provider output before dispatch; `null` iff `identity_provider` is
   * `null` (or the provider itself rejected the context). */
  input_identity: string | null;
  /** Provider output after composition completes. */
  enforced_identity: string | null;
  /** The declared identity provider (§10.1). */
  identity_provider: string | null;
  /** `ctx.session.id` — correlates records across a session. */
  session_id: string;
  /** `ctx.sequence` — total order within the session (§12.2.3). */
  sequence: number;
  /** RFC 3339 instant copied from `ctx.timestamp` (§10.3); absent when
   * the context lacked the field. */
  timestamp?: string;
  /** W3C Trace Context correlation echoed from the context's optional
   * `trace` block (§4.5); absent when the context carried none. */
  trace?: { trace_id?: string; span_id?: string };
  /** Registration index of the interceptor whose verdict won the
   * aggregation or whose liftable deny was consulted (§7.6); `null`
   * for a pure-allow combination or a host-synthesized verdict. */
  decided_by: number | null;
  /** The composition profile and knobs in effect (§7.1). */
  composition: CompositionConfig;
  /** The host declaration contract version the emitter was built from
   * (§7.7.8), e.g. `agent-hooks-declaration/1.0`. Present iff the
   * emitter was constructed from a declaration document; absent for
   * an emitter configured in code. */
  declaration?: string;
  /** Per-interceptor summary; populated in multi-verdict profiles
   * (`sequential/run_all`, `parallel/*`) and whenever a slot was
   * substituted under `on_error: continue` (§6.3.1). */
  verdicts?: VerdictSummary[];
  /** `true` iff one or more registered interceptors were never invoked
   * in this emission (short-circuit, approval-stop, or a failed
   * fold-transform). Defined for the sequential profiles (§7.4). */
  fold_truncated?: boolean;
  /** Consultation outcome (§7.6, §10.3): `"approval"` iff a permit
   * resolution substituted; `"rejection"` iff consulted without a
   * lift; absent iff never consulted. */
  resolved_by?: "approval" | "rejection" | null;
  /** Interceptors bound at the emitted point (§10.3, §7.7.8). */
  interceptors_registered: number;
}

/** Whether the guarded action executes (§6, §8). */
export function proceeds(r: InterceptionRecord): boolean {
  return r.mode === EnforcementMode.EvaluateOnly || permits(r.verdict.decision);
}

/** Interceptor protocol (§7). */
export interface Interceptor {
  intercept(context: AgentContext): Verdict | Promise<Verdict>;
}

/** Typed completion of a {@link ManagedInterceptor} (§6.3, timeout
 * ownership). `timeout` is reported only after the interceptor has
 * cancelled and cleaned up its external work; `cancelled` is never a
 * timeout and never continues. */
export type ManagedInterceptorOutcome =
  /** A verdict; it crosses the same §5 gate as any interceptor's. */
  | { outcome: "verdict"; verdict: Verdict }
  /** The work exceeded the resolved bound and has been cleaned up.
   * Recorded as `host_error:interceptor_timeout`; eligible for
   * `on_error: continue`. */
  | { outcome: "timeout" }
  /** The host or runtime cancelled the emission. Recorded as
   * `host_error:interceptor_failed`; never continues. */
  | { outcome: "cancelled" }
  /** The work failed. `detail` is payload-free (an error type name,
   * never content). Recorded as `host_error:interceptor_failed`;
   * eligible for `continue`. */
  | { outcome: "failed"; detail?: string };

/** An interceptor that owns external work (a child process, an HTTP
 * call) and therefore its own deadline (§6.3). The emitter does not
 * wrap it in the outer timer; it hands the interceptor the resolved
 * bound for the registration (`null` is unbounded), and the
 * interceptor MUST cancel and clean up the work before it reports
 * `timeout`. Register through {@link InterceptionEmitter.registerManaged}
 * or a {@link ManagedKindResolver}. */
export interface ManagedInterceptor {
  interceptManaged(
    context: AgentContext,
    boundMs: number | null,
  ): ManagedInterceptorOutcome | Promise<ManagedInterceptorOutcome>;
}

/** Approval seam (§9). */
export const ApprovalOutcome = Object.freeze({
  Approve: "approve",
  Reject: "reject",
  Unresolved: "unresolved",
} as const);
export type ApprovalOutcome = (typeof ApprovalOutcome)[keyof typeof ApprovalOutcome];

/** `context_identity` is `null` when the identity provider is `null`
 * (§10.1) — the approval is then identity-unbound. */
export interface ApprovalRequest {
  context_identity: string | null;
  interception_point: InterceptionPoint;
  verdict: Verdict;
  context: AgentContext;
}

/** The resolution's `context_identity` MUST echo the request's byte for
 * byte (`null` echoes as `null`, §9 echo rule). */
export interface ApprovalResolution {
  outcome: ApprovalOutcome;
  context_identity: string | null;
  verdict?: Verdict;
}

export interface ApprovalResolver {
  resolve(request: ApprovalRequest): ApprovalResolution | Promise<ApprovalResolution>;
}

// ---- Non-finite guard (§4.4, §10.2) -----------------------------------------
//
// `JSON.stringify` silently corrupts NaN/±Infinity to `null`, so every
// marshalling point below pre-scans and fails closed
// (`host_error:context_invalid`) instead of letting the corrupted value
// cross the boundary. The core never sees a non-finite number (it is
// unrepresentable in JSON), which is exactly why the guard must live on
// the JS side of the funnel.

/** Depth-first scan for non-finite numbers. Returns the dotted path of
 * the first offender, or `null` when the value is clean. */
export function findNonFinite(v: unknown, path = "$"): string | null {
  if (typeof v === "number") return Number.isFinite(v) ? null : path;
  if (Array.isArray(v)) {
    for (let i = 0; i < v.length; i++) {
      const hit = findNonFinite(v[i], `${path}[${i}]`);
      if (hit !== null) return hit;
    }
    return null;
  }
  if (v !== null && typeof v === "object") {
    for (const [k, item] of Object.entries(v)) {
      const hit = findNonFinite(item, `${path}.${k}`);
      if (hit !== null) return hit;
    }
    return null;
  }
  return null;
}

/** §4.4 remediation detail for a non-finite number at `path`. */
export function nonFiniteDetail(path: string): string {
  return `${path}: non-finite number (NaN/Infinity) is not representable in JSON; remove or string-encode it, see spec §4.4`;
}

/** Marshalling guard: `JSON.stringify` that fails closed
 * (`host_error:context_invalid`) on non-finite numbers instead of
 * silently corrupting them to `null` (§4.4). */
function marshal(v: unknown): string {
  const hit = findNonFinite(v);
  if (hit !== null) throw new AgentHooksCoreError(HostError.ContextInvalid, nonFiniteDetail(hit));
  return JSON.stringify(v);
}

// ---- Canonical JSON & context identity (§10) -------------------------------
//
// Delegates to the Rust core via napi-rs so every SDK produces
// byte-identical output. The pure-TS implementation was removed once the
// core became canonical (see sdk/rust/core/src/canonical.rs).

/** Serialize per §10.2 (RFC 8785). Implemented by the Rust core. */
export function canonicalJson(v: JsonValue): string {
  return native.canonicalJson(marshal(v));
}

/** `"sha256:" + hex(SHA-256(canonicalJson(ctx_rc)))` (§10.2). Fails
 * closed (`host_error:context_invalid` with remediation detail) on a
 * non-I-JSON projection — integrals beyond ±(2^53−1), non-finite
 * numbers. Rust core. */
export function contextIdentity(ctx: AgentContext): string {
  return native.contextIdentity(marshal(ctx));
}

/** §5: validate an interceptor's wire return value under the
 * specification version `spec` names (the context's wire string). Rust
 * core. */
export function validateVerdict(v: Verdict, spec: string): void {
  native.validateVerdict(requireSpecVersion(spec), marshal(v));
}

/** Parse a bare Verdict or §5.5 response envelope under the
 * specification version `spec` names. */
export function parseInterceptorResponse(
  value: JsonValue | string,
  spec: string,
): InterceptorResponse {
  const wire = typeof value === "string" ? value : marshal(value);
  return JSON.parse(
    native.normalizeInterceptorResponse(requireSpecVersion(spec), wire),
  ) as InterceptorResponse;
}

/** Emit a bare Verdict when the response carries no transport metadata. */
export function serializeInterceptorResponse(response: InterceptorResponse): JsonValue {
  if (response.extensions == null || Object.keys(response.extensions).length === 0) {
    return response.verdict as unknown as JsonValue;
  }
  return {
    verdict: response.verdict as unknown as JsonValue,
    extensions: response.extensions,
  };
}

/** §5.2: apply a `$target`-rooted transform. Returns a new object. Rust core. */
export function applyTransform(target: JsonValue, path: string, value: JsonValue): JsonValue {
  return JSON.parse(native.applyTransform(marshal(target), path, marshal(value)));
}

/** §7.4 fold-through: apply one transform to the context's `target` (and
 * its conditional alias) so the next interceptor sees the effect. Returns
 * the updated context. Rust core. */
export function applyTransformCtx(
  ctx: AgentContext,
  path: string,
  value: JsonValue,
): AgentContext {
  return JSON.parse(native.applyTransformCtx(marshal(ctx), path, marshal(value)));
}

/** §8 `evaluate_only`: validate a transform against the context's current
 * target without applying it. Rust core. */
export function validateTransformCtx(ctx: AgentContext, path: string, value: JsonValue): void {
  native.validateTransformCtx(marshal(ctx), path, marshal(value));
}

/** Everything {@link finalize} needs beyond the context and combined
 * verdict (§10.3). */
export interface FinalizeMeta {
  /** Provider output computed **before** dispatch; `null` when the
   * identity provider is `null` or rejected the context. */
  input_identity?: string | null;
  /** The declared provider name (§10.1). When `"jcs-sha256"`, the core
   * computes `enforced_identity` from the post-fold context itself; a
   * custom provider's host passes `enforced_identity` explicitly. */
  identity_provider?: string | null;
  /** Pre-computed post-composition identity for custom providers.
   * Ignored when `identity_provider == "jcs-sha256"`. */
  enforced_identity?: string | null;
  decided_by?: number | null;
  /** REQUIRED: the profile and knobs in effect (§7.1). */
  composition: CompositionConfig;
  /** The declaration contract version the emitter was built from
   * (§7.7.8); absent or `null` for an emitter configured in code. The
   * core never defaults it. */
  declaration?: string | null;
  /** Per-interceptor summaries (multi-verdict profiles, §10.3). */
  verdicts?: VerdictSummary[] | null;
  /** Sequential profiles (§7.4). */
  fold_truncated?: boolean | null;
  /** Consultation outcome: `"approval"` / `"rejection"` / none (§7.6). */
  resolved_by?: "approval" | "rejection" | null;
  /** Interceptors registered at emission time (§10.3). */
  interceptors_registered?: number;
}

/** §10.3: build the `InterceptionRecord` for one completed emission.
 * `meta.input_identity` MUST have been computed before interceptor
 * dispatch; transforms were already applied during the §7.4 fold. Rust
 * core. */
export function finalize(
  ctx: AgentContext,
  verdict: Verdict,
  mode: EnforcementMode,
  meta: FinalizeMeta,
): InterceptionRecord {
  return JSON.parse(
    native.finalize(
      marshal(ctx),
      marshal(verdict),
      mode,
      JSON.stringify({
        input_identity: meta.input_identity ?? null,
        identity_provider: meta.identity_provider ?? null,
        enforced_identity: meta.enforced_identity ?? null,
        decided_by: meta.decided_by ?? null,
        composition: meta.composition,
        declaration: meta.declaration ?? null,
        verdicts: meta.verdicts ?? null,
        fold_truncated: meta.fold_truncated ?? null,
        resolved_by: meta.resolved_by ?? null,
        interceptors_registered: meta.interceptors_registered ?? 0,
      }),
    ),
  );
}

/** §7.3/§7.5 aggregation for the multi-verdict profiles: severity-max
 * winner (or synthesized conflict/disagreement verdict) with the §7.3
 * metadata unions. Rust core. */
export function composeAggregate(
  composition: CompositionConfig,
  verdicts: Verdict[],
  spec: string,
): {
  combined: Verdict;
  decided_by: number | null;
  consult: boolean;
  apply_transform: boolean;
  verdicts: VerdictSummary[];
} {
  return JSON.parse(
    native.composeAggregate(requireSpecVersion(spec), JSON.stringify(composition), marshal(verdicts)),
  );
}

export { AgentContextBuilder } from "./builder.js";
export { InterceptionEmitter, EmitterSealed } from "./emitter.js";
export type { HostFailure } from "./emitter.js";
export {
  CAPABILITIES,
  DECLARATION_VERSION,
  DeclarationBuilder,
  DeclarationError,
  DeclarationErrorClass,
  HostDeclaration,
  HostRegistry,
  HostRegistryError,
  HostSurface,
  MAX_BINDINGS,
  MAX_DEPTH,
  MAX_DETAIL_LEN,
  MAX_DOCUMENT_BYTES,
  MAX_ID_LEN,
  MAX_KIND_LEN,
  MAX_TIMEOUT_MS,
  SUPPORTED_DECLARATION_VERSIONS,
  canonicalDeclaration,
  acceptedDeclarationVersions,
  currentDeclarationVersion,
  declarationVersions,
  fullKnobSupport,
  validKind,
  validReference,
} from "./declaration.js";
export type {
  BindingContext,
  BindingOptions,
  Finding,
  HostInfo,
  KindResolver,
  KnobSupport,
  ManagedKindResolver,
  RegistryNames,
  ResolvedBinding,
  ResolvedConfiguration,
  ResolvedDeclaration,
  ResolvedFailure,
  ResolvedSurface,
  TimeoutSupport,
  ToolSeamPosture,
} from "./declaration.js";

/** Raised by a host when a verdict blocks the guarded action (§6). */
/** Returned by `InterceptionEmitter.emit` on a proceeding emission:
 * the record plus the **effective** (post-composition) target the
 * guarded action MUST consume (§4.3). */
export interface EmitOutcome {
  record: InterceptionRecord;
  target: unknown;
}

export class InterceptionBlocked extends Error {
  constructor(public readonly result: InterceptionRecord) {
    super(
      `${result.interception_point} blocked: ${result.verdict.decision} (${result.verdict.reason ?? "no reason"})`,
    );
    this.name = "InterceptionBlocked";
  }
}
