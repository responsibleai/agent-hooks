// Copyright (c) Microsoft. All rights reserved.

// Package agenthooks implements AGENT-HOOKS-0.1: a framework-neutral agent
// lifecycle hook contract (interception points, context, verdict, host obligations).
package agenthooks

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"
)

// SpecVersion01 is the wire string of specification 0.1 (§4.1 `spec`).
const SpecVersion01 = "agent-hooks/0.1"

// SpecVersionDraft is the wire string of the draft specification,
// spec/draft/. The draft changes without notice and is never claimed;
// a cut copies it to a numbered version with a wire string of its own
// (VERSIONING.md).
const SpecVersionDraft = "agent-hooks/draft"

// SupportedSpecVersions lists the specification versions this module
// supports, oldest first; each names a spec/<entry>/ folder, and the
// last numbered entry is the newest released version (VERSIONING.md).
// None is a default: a host names the version it runs under when it
// builds a context or an emitter (SpecVersion01 or SpecVersionDraft),
// or in its declaration's `spec` member.
var SupportedSpecVersions = []string{"0.1", "draft"}

// SupportedSpecWireVersions holds the wire strings of
// SupportedSpecVersions, in the same order.
var SupportedSpecWireVersions = func() []string {
	out := make([]string, 0, len(SupportedSpecVersions))
	for _, v := range SupportedSpecVersions {
		out = append(out, "agent-hooks/"+v)
	}
	return out
}()

// IsSupportedSpecVersion reports whether wire names a specification
// version this module supports.
func IsSupportedSpecVersion(wire string) bool {
	for _, w := range SupportedSpecWireVersions {
		if w == wire {
			return true
		}
	}
	return false
}

// ErrSpecVersionUnsupported is the error RequireSpecVersion wraps for a
// wire string that names no supported specification version.
var ErrSpecVersionUnsupported = errors.New("unsupported specification version")

// RequireSpecVersion returns nil when wire names a supported
// specification version and otherwise an error naming the supported
// ones (SupportedSpecVersions).
func RequireSpecVersion(wire string) error {
	if IsSupportedSpecVersion(wire) {
		return nil
	}
	return fmt.Errorf("%w: %q is not one of %s (SupportedSpecVersions)",
		ErrSpecVersionUnsupported, wire, strings.Join(SupportedSpecWireVersions, ", "))
}

// mustSpecVersion is RequireSpecVersion for constructors that return no
// error: a version the host did not name is a programming error.
func mustSpecVersion(what, wire string) string {
	if err := RequireSpecVersion(wire); err != nil {
		panic(fmt.Sprintf("%s: spec must name the specification version the host runs under: %v", what, err))
	}
	return wire
}

// JCSSHA256 is the name of the default identity provider (§10.1, §10.2).
const JCSSHA256 = "jcs-sha256"

// ResolvedByApproval is the §10.3 `resolved_by` marker recorded when an
// approval resolution substituted for a verdict (§7.6).
const ResolvedByApproval = "approval"

// ResolvedByRejection is the §10.3 `resolved_by` marker recorded when
// the seam was consulted and did not lift the deny (reject, unresolved,
// resolver failure, or echo violation).
const ResolvedByRejection = "rejection"

// InterceptionPoint is one of the eight agent lifecycle interception points (§3).
type InterceptionPoint string

const (
	AgentStartup  InterceptionPoint = "agent_startup"
	Input         InterceptionPoint = "input"
	PreModelCall  InterceptionPoint = "pre_model_call"
	PostModelCall InterceptionPoint = "post_model_call"
	PreToolCall   InterceptionPoint = "pre_tool_call"
	PostToolCall  InterceptionPoint = "post_tool_call"
	Output        InterceptionPoint = "output"
	AgentShutdown InterceptionPoint = "agent_shutdown"
)

// TransformPermitted reports whether a transform verdict is permitted at hp
// (§3, §4.3).
func (hp InterceptionPoint) TransformPermitted() bool {
	return hp != AgentStartup && hp != AgentShutdown
}

// Decision is a verdict decision value (§5.1). Three, closed: what
// earlier drafts called `warn` is allow + warnings[]; `escalate` is
// deny + an approval block.
type Decision string

const (
	Allow     Decision = "allow"
	Deny      Decision = "deny"
	Transform Decision = "transform"
)

// Permits reports whether the action proceeds under d (§2 permit class).
func (d Decision) Permits() bool {
	return d == Allow || d == Transform
}

// EnforcementMode controls whether the host acts on verdicts (§8).
type EnforcementMode string

const (
	Enforce      EnforcementMode = "enforce"
	EvaluateOnly EnforcementMode = "evaluate_only"
)

// HostError is a reserved host_error:* reason a host synthesizes (§11).
type HostError string

const (
	ErrContextInvalid           HostError = "host_error:context_invalid"
	ErrInterceptorFailed        HostError = "host_error:interceptor_failed"
	ErrInterceptorTimeout       HostError = "host_error:interceptor_timeout"
	ErrVerdictInvalid           HostError = "host_error:verdict_invalid"
	ErrTransformInvalid         HostError = "host_error:transform_invalid"
	ErrTransformTargetForbidden HostError = "host_error:transform_target_forbidden"
	// ErrTransformConflict: §7.5 — two or more transforms against the
	// same snapshot in a parallel profile.
	ErrTransformConflict HostError = "host_error:transform_conflict"
	// ErrCompositionDisagreement: §7.5 — non-unanimous outcome under
	// parallel/unanimous.
	ErrCompositionDisagreement HostError = "host_error:composition_disagreement"
	ErrApprovalResolverFailed  HostError = "host_error:approval_resolver_failed"
	ErrApprovalUnresolved      HostError = "host_error:approval_unresolved"
	// ErrApprovalIdentityMismatch: §9 echo rule — the resolution's
	// context_identity did not match the request's byte for byte.
	ErrApprovalIdentityMismatch HostError = "host_error:approval_identity_mismatch"
	ErrAdapterUnsupported       HostError = "host_error:adapter_unsupported"
	ErrStreamingUnsupported     HostError = "host_error:streaming_unsupported"
	// ErrNoInterceptor: §7 — an enforce-mode emission with zero registered
	// interceptors fails closed rather than silently allowing everything.
	ErrNoInterceptor HostError = "host_error:no_interceptor"
)

// IsControlFailure reports whether e is one of the three interceptor
// failures that on_error covers (§6.3): the interceptor raised or
// panicked, exceeded its timeout, or returned a value that fails §5
// validation. Every other reason stays fail closed with no knob.
func (e HostError) IsControlFailure() bool {
	switch e {
	case ErrInterceptorFailed, ErrInterceptorTimeout, ErrVerdictInvalid:
		return true
	}
	return false
}

// HostWarningControlFailed is the reserved host_warning:* reason of the
// allow the host substitutes for a failing registration whose on_error
// is continue (§6.3.1, spec/draft/schema/generated/HostWarningReason.json).
// Interceptors MUST NOT emit host_warning:* reasons; the §5 gate refuses
// such a verdict as host_error:verdict_invalid.
const HostWarningControlFailed = "host_warning:control_failed"

// OnError is what a registration does when its interceptor fails
// (§6.3.1). OnErrorDeny is the default and the fail-closed posture.
// OnErrorContinue substitutes an allow carrying
// host_warning:control_failed in the failing registration's
// composition slot, records the underlying reason as
// verdicts[].substituted_for and tells the principal through the
// control failure notifier. It covers the three failures
// HostError.IsControlFailure names and nothing else: cancellation,
// context failures, transform failures, approval failures,
// no_interceptor and an explicit deny never continue.
type OnError string

const (
	OnErrorDeny     OnError = "deny"
	OnErrorContinue OnError = "continue"
)

// Validate checks the value against the closed set; the empty string
// is accepted as the default (deny).
func (o OnError) Validate() error {
	switch o {
	case "", OnErrorDeny, OnErrorContinue:
		return nil
	}
	return fmt.Errorf("unknown on_error value %q: \"deny\" or \"continue\" (see spec 6.3.1)", string(o))
}

// orDefault resolves the empty string to deny.
func (o OnError) orDefault() OnError {
	if o == "" {
		return OnErrorDeny
	}
	return o
}

// ControlFailureNotice is what the host tells the principal when a
// control failed and the action continued (§6.3.1). Payload-free: the
// registration label, the reserved reason and the host-synthesized
// message; never context or target content.
type ControlFailureNotice struct {
	// InterceptionPoint is the point of the emission; empty when the
	// context carried no parseable point.
	InterceptionPoint InterceptionPoint `json:"interception_point,omitempty"`
	// Index is the dispatch index of the failing registration
	// (verdicts[].index).
	Index int `json:"index"`
	// Binding is the registration name (a declaration binding id) or
	// interceptor-<index> for an unnamed code registration.
	Binding string `json:"binding"`
	// Reason is the underlying host_error:* reason, also recorded as
	// verdicts[].substituted_for.
	Reason HostError `json:"reason"`
	// Message is the warning message: "<binding>: <reason>; host
	// continued".
	Message string `json:"message"`
}

// ControlFailureNotifier is the host callback that tells the principal
// a control failed and the action continued (§6.3.1). In an
// interactive session the principal is the user; otherwise it is the
// agent, through the channel the host uses for host messages. The
// emitter runs it before the substitution takes effect; if it panics
// the host_error deny stands.
type ControlFailureNotifier func(ControlFailureNotice)

// TransformBody is a single $target-rooted replacement (§5.2).
type TransformBody struct {
	// Path is rooted at $target (or the deprecated $policy_target alias).
	Path  string `json:"path"`
	Value any    `json:"value"`
}

// MarshalJSON emits value only when non-nil, mirroring the core: the
// §10.3 record projection drops transform.value, and at §5.2 apply
// time an absent value is equivalent to JSON null. A plain omitempty
// tag would also drop legitimate zero values (0, "", false), which
// MUST survive the wire — hence the custom marshaller.
func (t TransformBody) MarshalJSON() ([]byte, error) {
	if t.Value == nil {
		return json.Marshal(struct {
			Path string `json:"path"`
		}{t.Path})
	}
	type wire TransformBody // no methods: avoids recursion
	return json.Marshal(wire(t))
}

// Evidence is an opaque pointer to an offline-verifiable artefact (§5.3).
type Evidence struct {
	Artefact             string            `json:"artefact,omitempty"`
	VerificationPointers map[string]string `json:"verification_pointers,omitempty"`
}

// Warning is a recorded concern that does not affect control flow (§5.1).
type Warning struct {
	Reason  string `json:"reason,omitempty"`
	Message string `json:"message,omitempty"`
}

// Verdict is the interceptor return value (§5).
type Verdict struct {
	Decision Decision `json:"decision"`
	Reason   string   `json:"reason,omitempty"`
	Message  string   `json:"message,omitempty"`
	// Warnings are recorded concerns; permitted on any decision (§5.1).
	Warnings []Warning `json:"warnings,omitempty"`
	// Approval is present only on deny: it marks the deny as liftable
	// by the approval seam (§9). MAY be empty; reserved for
	// approver-facing parameters. nil means absent.
	Approval     map[string]any `json:"approval,omitempty"`
	Transform    *TransformBody `json:"transform,omitempty"`
	Evidence     *Evidence      `json:"evidence,omitempty"`
	ResultLabels []string       `json:"result_labels,omitempty"`
}

// InterceptorResponse is the optional hosted/cross-process envelope (§5.5).
type InterceptorResponse struct {
	Verdict    Verdict        `json:"verdict"`
	Extensions map[string]any `json:"extensions,omitempty"`
}

// ParseInterceptorResponseJSON parses a bare Verdict or response envelope
// under the specification version spec names (the context's wire
// string). Raw JSON preserves duplicate-member rejection in the Rust core.
func ParseInterceptorResponseJSON(raw []byte, spec string) (InterceptorResponse, error) {
	if err := RequireSpecVersion(spec); err != nil {
		return InterceptorResponse{}, err
	}
	normalized, err := nativeNormalizeInterceptorResponse(spec, string(raw))
	if err != nil {
		return InterceptorResponse{}, err
	}
	var response InterceptorResponse
	if err := json.Unmarshal([]byte(normalized), &response); err != nil {
		return InterceptorResponse{}, err
	}
	return response, nil
}

// ParseInterceptorResponse marshals a Go value then applies the §5.5 gate
// under the specification version spec names.
func ParseInterceptorResponse(value any, spec string) (InterceptorResponse, error) {
	raw, err := json.Marshal(value)
	if err != nil {
		return InterceptorResponse{}, err
	}
	return ParseInterceptorResponseJSON(raw, spec)
}

// ToWire emits a bare Verdict when no transport metadata is present.
func (r InterceptorResponse) ToWire() any {
	if len(r.Extensions) == 0 {
		return r.Verdict
	}
	return r
}

// MarshalJSON preserves an empty-but-present approval block: `omitempty`
// cannot distinguish nil (absent) from an empty map, but a liftable deny
// is exactly a deny with an approval object that MAY be empty (§5.1).
func (v Verdict) MarshalJSON() ([]byte, error) {
	type wire Verdict // no methods: avoids MarshalJSON recursion
	if v.Approval != nil && len(v.Approval) == 0 {
		// The shallower `approval` field (no omitempty) wins over the
		// embedded one per encoding/json conflict rules.
		return json.Marshal(struct {
			wire
			Approval map[string]any `json:"approval"`
		}{wire(v), v.Approval})
	}
	return json.Marshal(wire(v))
}

// AllowVerdict is the trivial permit verdict.
var AllowVerdict = Verdict{Decision: Allow}

// Warn is constructor sugar for what earlier drafts called `warn`: an
// allow carrying one warning (§5.1).
func Warn(reason, message string) Verdict {
	return Verdict{Decision: Allow, Warnings: []Warning{{Reason: reason, Message: message}}}
}

// DenyVerdict is constructor sugar for a plain, final deny: no approval
// block, so the approval seam cannot lift it (§5.1). Named like
// AllowVerdict because Deny is the Decision constant.
func DenyVerdict(reason, message string) Verdict {
	return Verdict{Decision: Deny, Reason: reason, Message: message}
}

// Escalate is constructor sugar for what earlier drafts called
// `escalate`: a liftable deny — denied as-is unless the approval seam
// lifts it (§5.1, §9).
func Escalate(reason, message string) Verdict {
	return Verdict{Decision: Deny, Reason: reason, Message: message, Approval: map[string]any{}}
}

// HostErrorVerdict returns a host-synthesized deny verdict for a §11 failure.
func HostErrorVerdict(e HostError, msg string) Verdict {
	return Verdict{Decision: Deny, Reason: string(e), Message: msg}
}

// HostErrorLiftableVerdict returns a host-synthesized liftable deny
// (§7.5 "approval" knob value): the failure is consultable rather than
// final.
func HostErrorLiftableVerdict(e HostError, msg string) Verdict {
	v := HostErrorVerdict(e, msg)
	v.Approval = map[string]any{}
	return v
}

// IsLiftable reports whether v is a deny carrying an approval block (§5.1).
func (v Verdict) IsLiftable() bool {
	return v.Decision == Deny && v.Approval != nil
}

// Validate checks v per §5 of the specification version spec names (a
// wire string); returns a HostError on violation. The version chooses
// the reserved warning prefixes: host_error:* under every version, and
// host_warning:* as well under the draft (§11.1), where an interceptor
// that emits it spoofs a host substitution (§6.3.1). The wire gate every
// interceptor return crosses is the Rust core's (ValidateVerdict); this
// is the pure-Go mirror for hosts that want a pre-flight check without a
// core round-trip.
func (v Verdict) Validate(spec string) error {
	if err := RequireSpecVersion(spec); err != nil {
		return err
	}
	reservesWarnings := spec == SpecVersionDraft
	switch v.Decision {
	case Allow, Deny, Transform:
	default:
		return errVerdictInvalid("decision MUST be allow|deny|transform (§5.1)")
	}
	if strings.HasPrefix(v.Reason, "host_error:") {
		return errVerdictInvalid("verdict.reason MUST NOT start with 'host_error:'")
	}
	for _, w := range v.Warnings {
		if strings.HasPrefix(w.Reason, "host_error:") {
			return errVerdictInvalid("warnings[].reason MUST NOT start with 'host_error:'")
		}
		if reservesWarnings && strings.HasPrefix(w.Reason, "host_warning:") {
			return errVerdictInvalid("warnings[].reason MUST NOT start with 'host_warning:' under the draft (§11.1)")
		}
	}
	if v.Approval != nil && v.Decision != Deny {
		return errVerdictInvalid("approval block permitted only on deny (§5.1)")
	}
	if v.Decision == Transform && v.Transform == nil {
		return errVerdictInvalid("transform body REQUIRED when decision=='transform'")
	}
	if v.Decision != Transform && v.Transform != nil {
		return errVerdictInvalid("transform body FORBIDDEN when decision!='transform'")
	}
	return nil
}

type verdictError struct{ msg string }

func (e verdictError) Error() string   { return string(ErrVerdictInvalid) + ": " + e.msg }
func errVerdictInvalid(m string) error { return verdictError{m} }

// AgentContext is the wire-shaped agent context (§4): a JSON object so it
// round-trips to the schema without translation.
type AgentContext map[string]any

// InterceptionPoint extracts interception_point from ctx.
func (ctx AgentContext) InterceptionPoint() InterceptionPoint {
	hp, _ := ctx["interception_point"].(string)
	return InterceptionPoint(hp)
}

// ---- composition (§7) -------------------------------------------------------

// CompositionProfile is one of the closed set of composition profiles (§7.2).
type CompositionProfile string

const (
	SequentialFirstDeny CompositionProfile = "sequential/first_deny"
	SequentialRunAll    CompositionProfile = "sequential/run_all"
	ParallelStrictest   CompositionProfile = "parallel/strictest"
	ParallelUnanimous   CompositionProfile = "parallel/unanimous"
)

// OnApproval is the sequential/first_deny knob (§7.4): what a permit
// resolution does to the rest of the fold.
type OnApproval string

const (
	// OnApprovalStop: the resolution becomes the combined verdict; the
	// emission ends (fold_truncated: true).
	OnApprovalStop OnApproval = "stop"
	// OnApprovalResume: the resolution substitutes for the denying
	// interceptor's verdict and the fold continues.
	OnApprovalResume OnApproval = "resume"
)

// SynthesisPolicy is the "deny" | "approval" knob value (§7.5):
// synthesize a plain deny, or a liftable one and consult the seam.
type SynthesisPolicy string

const (
	SynthesizeDeny     SynthesisPolicy = "deny"
	SynthesizeApproval SynthesisPolicy = "approval"
)

// CompositionConfig is the composition profile and knobs in effect for
// one emission (§7.1, §10.3). Serialized verbatim into the record's
// `composition` block.
type CompositionConfig struct {
	Profile CompositionProfile `json:"profile"`
	// OnApproval applies to sequential/first_deny only.
	OnApproval OnApproval `json:"on_approval,omitempty"`
	// OnDisagreement applies to parallel/unanimous only.
	OnDisagreement SynthesisPolicy `json:"on_disagreement,omitempty"`
	// OnTransformConflict applies to parallel/strictest only.
	OnTransformConflict SynthesisPolicy `json:"on_transform_conflict,omitempty"`
}

// Validate checks the profile and every knob value against the closed
// §7.2 sets, so no emission can start under an undeclared profile: a
// typo'd string would otherwise dispatch under semantics the operator
// did not declare, and the record's composition block would fail
// core-side validation after interceptors (and possibly an approver)
// already ran.
func (c CompositionConfig) Validate() error {
	switch c.Profile {
	case SequentialFirstDeny, SequentialRunAll, ParallelStrictest, ParallelUnanimous:
	default:
		return fmt.Errorf("unknown composition profile %q: the profile set is closed (see spec 7.2)", c.Profile)
	}
	switch c.OnApproval {
	case "", OnApprovalStop, OnApprovalResume:
	default:
		return fmt.Errorf("unknown on_approval value %q: \"stop\" or \"resume\" (see spec 7.4)", c.OnApproval)
	}
	switch c.OnDisagreement {
	case "", SynthesizeDeny, SynthesizeApproval:
	default:
		return fmt.Errorf("unknown on_disagreement value %q: \"deny\" or \"approval\" (see spec 7.5)", c.OnDisagreement)
	}
	switch c.OnTransformConflict {
	case "", SynthesizeDeny, SynthesizeApproval:
	default:
		return fmt.Errorf("unknown on_transform_conflict value %q: \"deny\" or \"approval\" (see spec 7.5)", c.OnTransformConflict)
	}
	return nil
}

// DefaultComposition is the pre-P-003 behaviour: sequential/first_deny
// with on_approval: stop. A default, not a conformance baseline — no
// profile is mandatory (§7.2, §13.1).
func DefaultComposition() CompositionConfig {
	return CompositionConfig{Profile: SequentialFirstDeny, OnApproval: OnApprovalStop}
}

// FirstDenyComposition builds a sequential/first_deny config (§7.4).
func FirstDenyComposition(onApproval OnApproval) CompositionConfig {
	return CompositionConfig{Profile: SequentialFirstDeny, OnApproval: onApproval}
}

// RunAllComposition builds a sequential/run_all config (§7.4).
func RunAllComposition() CompositionConfig {
	return CompositionConfig{Profile: SequentialRunAll}
}

// StrictestComposition builds a parallel/strictest config (§7.5).
func StrictestComposition(onTransformConflict SynthesisPolicy) CompositionConfig {
	return CompositionConfig{Profile: ParallelStrictest, OnTransformConflict: onTransformConflict}
}

// UnanimousComposition builds a parallel/unanimous config (§7.5).
func UnanimousComposition(onDisagreement, onTransformConflict SynthesisPolicy) CompositionConfig {
	return CompositionConfig{
		Profile:             ParallelUnanimous,
		OnDisagreement:      onDisagreement,
		OnTransformConflict: onTransformConflict,
	}
}

// VerdictSummary is the payload-free per-interceptor summary on the
// record (§10.3).
type VerdictSummary struct {
	Index    int      `json:"index"`
	Decision Decision `json:"decision"`
	Reason   string   `json:"reason,omitempty"`
	// Name is the host-chosen payload-free registration identifier for
	// the interceptor at Index (§10.3).
	Name string `json:"name,omitempty"`
	// SubstitutedFor is the host_error:* reason the registration at
	// Index failed with when its on_error was continue and the host
	// substituted an allow in its slot (§6.3.1, §10.3); empty
	// otherwise.
	SubstitutedFor string `json:"substituted_for,omitempty"`
}

// ---- interception record (§10.3) --------------------------------------------

// InterceptionRecord is the host-side record of one emission (§6, §10.3).
//
// Payload-free by design: the identities (when a provider is declared)
// bind the record to the exact pre/post-composition context without
// duplicating the (possibly sensitive) payload into audit storage.
// Composition makes the record interpretable without out-of-band
// knowledge of host configuration.
// TraceContext carries the W3C Trace Context identifiers echoed onto
// the record (§10.3). Payload-free: identifiers only.
type TraceContext struct {
	TraceID *string `json:"trace_id,omitempty"`
	SpanID  *string `json:"span_id,omitempty"`
}

type InterceptionRecord struct {
	InterceptionPoint InterceptionPoint `json:"interception_point"`
	Mode              EnforcementMode   `json:"mode"`
	// Verdict is the combined verdict (§7.3), possibly host-synthesized
	// or approval-substituted.
	Verdict Verdict `json:"verdict"`
	// InputIdentity is the provider output before dispatch; nil iff
	// IdentityProvider is nil (or the provider rejected the context).
	InputIdentity *string `json:"input_identity"`
	// EnforcedIdentity is the provider output after composition completes.
	EnforcedIdentity *string `json:"enforced_identity"`
	// IdentityProvider is the declared identity provider name (§10.1).
	IdentityProvider *string `json:"identity_provider"`
	// SessionID is ctx.session.id — correlates records across a session.
	SessionID string `json:"session_id"`
	// Sequence is ctx.sequence — total order within the session (§12.2.3).
	Sequence int64 `json:"sequence"`
	// Timestamp is the RFC 3339 instant copied from ctx.timestamp
	// (§10.3); nil when the context lacked the field.
	Timestamp *string `json:"timestamp,omitempty"`
	// Trace is the W3C Trace Context correlation echoed from the
	// context's optional trace block (§4.5); nil when the context
	// carried none.
	Trace *TraceContext `json:"trace,omitempty"`
	// DecidedBy is the registration index of the interceptor whose
	// verdict won the aggregation or whose liftable deny was consulted
	// (§7.6); nil for a pure-allow combination or a host-synthesized
	// verdict.
	DecidedBy *int `json:"decided_by"`
	// Composition is the profile and knobs in effect (§7.1).
	Composition CompositionConfig `json:"composition"`
	// Declaration is the host declaration contract version the emitter
	// was built from (§7.7.8), e.g. agent-hooks-declaration/1.0.
	// Present iff the emitter was constructed from a declaration
	// document; nil for an emitter configured in code.
	Declaration *string `json:"declaration,omitempty"`
	// Verdicts is the per-interceptor summary; populated in
	// multi-verdict profiles (sequential/run_all, parallel/*).
	Verdicts []VerdictSummary `json:"verdicts,omitempty"`
	// FoldTruncated is true iff one or more registered interceptors
	// were never invoked in this emission (short-circuit, approval-stop,
	// or a failed fold-transform). Defined for the sequential profiles
	// (§7.4).
	FoldTruncated *bool `json:"fold_truncated,omitempty"`
	// ResolvedBy is the consultation outcome (§7.6, §10.3):
	// "approval" iff a permit resolution substituted; "rejection" iff
	// the seam was consulted without a lift; nil iff never consulted.
	ResolvedBy *string `json:"resolved_by,omitempty"`
	// InterceptorsRegistered is the number of interceptors registered
	// at emission time (§10.3).
	InterceptorsRegistered int `json:"interceptors_registered"`
}

// Proceeds reports whether the guarded action executes (§6, §8).
func (r InterceptionRecord) Proceeds() bool {
	return r.Mode == EvaluateOnly || r.Verdict.Decision.Permits()
}

// Interceptor is the interceptor protocol (§7).
type Interceptor interface {
	Intercept(ctx context.Context, hctx AgentContext) (Verdict, error)
}

// ManagedOutcomeKind names the typed outcomes of a ManagedInterceptor
// (§6.3.1 item 8). The wire names are those the Rust core's
// ah_managed_outcome accepts.
type ManagedOutcomeKind string

const (
	// ManagedOutcomeVerdict: the interceptor returned a verdict, which
	// crosses the §5 gate like any other.
	ManagedOutcomeVerdict ManagedOutcomeKind = "verdict"
	// ManagedOutcomeTimeout: the work exceeded the bound the
	// interceptor was handed; it cancelled and cleaned the work up
	// before reporting. Maps to host_error:interceptor_timeout and
	// follows the registration's on_error.
	ManagedOutcomeTimeout ManagedOutcomeKind = "timeout"
	// ManagedOutcomeCancelled: the work was cancelled for a reason
	// other than the bound (the host is shutting down, the caller
	// gave up). Never a timeout: maps to host_error:interceptor_failed
	// and never continues, whatever on_error says.
	ManagedOutcomeCancelled ManagedOutcomeKind = "cancelled"
	// ManagedOutcomeFailed: the work failed. Maps to
	// host_error:interceptor_failed and follows on_error. Detail is a
	// payload-free type name, never the failure text.
	ManagedOutcomeFailed ManagedOutcomeKind = "failed"
)

// ManagedOutcome is the typed result of a ManagedInterceptor call.
// Build one with ManagedVerdict, ManagedTimeout, ManagedCancelled or
// ManagedFailed; the zero value is malformed and fails closed as
// host_error:interceptor_failed.
type ManagedOutcome struct {
	Kind ManagedOutcomeKind `json:"outcome"`
	// Verdict is set for ManagedOutcomeVerdict.
	Verdict *Verdict `json:"verdict,omitempty"`
	// Detail is the optional payload-free type name for
	// ManagedOutcomeFailed.
	Detail string `json:"detail,omitempty"`
}

// ManagedVerdict wraps a verdict as a managed outcome.
func ManagedVerdict(v Verdict) ManagedOutcome {
	return ManagedOutcome{Kind: ManagedOutcomeVerdict, Verdict: &v}
}

// ManagedTimeout is the typed timeout outcome: report it only after the
// work has been cancelled and cleaned up.
func ManagedTimeout() ManagedOutcome { return ManagedOutcome{Kind: ManagedOutcomeTimeout} }

// ManagedCancelled is the typed cancelled outcome; it never continues.
func ManagedCancelled() ManagedOutcome { return ManagedOutcome{Kind: ManagedOutcomeCancelled} }

// ManagedFailed is the typed failure outcome; detail is a payload-free
// type name (fmt.Sprintf("%T", err)) or empty.
func ManagedFailed(detail string) ManagedOutcome {
	return ManagedOutcome{Kind: ManagedOutcomeFailed, Detail: detail}
}

// ManagedInterceptor is an interceptor that owns its own deadline
// (§6.3.1 item 8): one that runs external work (a process, an HTTP
// call) and must cancel and clean that work up itself. The emitter
// hands it the registration's resolved bound (the binding's timeout_ms
// from a declaration, the emitter-wide Timeout for a code
// registration, 0 for unbounded) and does not run a second timer
// around it. The interceptor MUST return within the bound; a hang here
// is not recovered. A panic is recovered as ManagedOutcomeFailed. The
// context is cancelled when the emission's caller gives up; that is a
// cancellation, not a timeout.
type ManagedInterceptor interface {
	InterceptManaged(ctx context.Context, hctx AgentContext, bound time.Duration) ManagedOutcome
}

// ApprovalOutcome is the resolver's outcome (§9).
type ApprovalOutcome string

const (
	Approve    ApprovalOutcome = "approve"
	Reject     ApprovalOutcome = "reject"
	Unresolved ApprovalOutcome = "unresolved"
)

// ApprovalRequest is what the host hands the resolver when a profile
// consults the seam (§9). ContextIdentity is nil when the identity
// provider is nil (§10.1) — the approval is then identity-unbound.
type ApprovalRequest struct {
	ContextIdentity   *string
	InterceptionPoint InterceptionPoint
	Verdict           Verdict
	Context           AgentContext
}

// ApprovalResolution is what the resolver returns (§9). ContextIdentity
// MUST echo the request's byte for byte (nil echoes as nil).
type ApprovalResolution struct {
	Outcome         ApprovalOutcome
	ContextIdentity *string
	Verdict         *Verdict
}

// ApprovalResolver is the host-registered resolver for liftable denies (§9).
type ApprovalResolver interface {
	Resolve(ctx context.Context, req ApprovalRequest) (ApprovalResolution, error)
}

// InterceptionBlocked is returned by a host when a verdict blocks the guarded action (§6).
type InterceptionBlocked struct {
	Result InterceptionRecord
}

func (e InterceptionBlocked) Error() string {
	b, _ := json.Marshal(e.Result.Verdict)
	return string(e.Result.InterceptionPoint) + " blocked: " + string(b)
}
