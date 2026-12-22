// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;
namespace AgentHooks;

/** Grammar of a registered name: provider, resolver, redactor or binding id. */
@pattern("^[a-z][a-z0-9_-]{0,63}$")
scalar Reference extends string;

@minValue(1)
@maxValue(3600000)
scalar BoundedTimeoutMs extends safeint;

/** A bound in milliseconds; null is unbounded. */
union TimeoutMs {
  BoundedTimeoutMs,
  null,
}

/**
 * The conformance capability vocabulary (§13.1, conformance/draft/schema/generated/vectors.schema.json)
 * less buffered_output, which is the boolean surface member, plus
 * host_declaration.
 */
union Capability {
  ModelCalls: "model_calls",
  ToolCalls: "tool_calls",
  ParallelToolCalls: "parallel_tool_calls",
  Streaming: "streaming",
  MultiTurn: "multi_turn",
  Int64Json: "int64_json",
  BigintJson: "bigint_json",
  IncrementalOutput: "incremental_output",
  HostDeclaration: "host_declaration",
  string,
}

/** The tool-seam posture a host implements (§13.1). */
union ToolSeamHostError {
  Continue: "continue",
  Terminate: "terminate",
  string,
}

/** The failure posture (§6.3.1). */
union OnError {
  Deny: "deny",
  Continue: "continue",
  string,
}

/**
 * The declaration_error classes a loader reports when it refuses a host
 * declaration document (§7.7.6). Unknown members are ignored, never refused
 * (§4.5), so no class names them. A refusal is a construction error,
 * never a verdict: no emitter exists yet, so there is no record or §11 reason
 * to carry it. Members are listed in pipeline order; a loader reports exactly
 * one class per document, the first step that fails.
 */
@jsonSchema
enum DeclarationErrorCode {
  /**
   * Step 1. The path is not a regular file, exceeds 1 MiB, is not strict UTF-8,
   * starts with a byte-order mark, or an I/O error occurred.
   */
  Unreadable: "declaration_error:unreadable",

  /**
   * Step 2. The text is not one JSON object, holds a duplicate key, nests
   * deeper than 32 levels, exceeds 1 MiB, or (value path) carries a non-finite
   * number.
   */
  Malformed: "declaration_error:malformed",

  /**
   * Step 3. spec is missing, names no specification version the loader
   * supports, or is a malformed value. The error names the supported set.
   */
  SpecUnsupported: "declaration_error:spec_unsupported",

  /**
   * Retained in the code set. The draft loading pipeline (§7.7.6) does not
   * produce it: an unknown member is ignored (§4.5), not refused.
   */
  UnknownField: "declaration_error:unknown_field",

  /**
   * Step 4. A known member has the wrong type, a pattern or range violation, or breaks a required-iff rule; or an integer
   * token anywhere in the document, config values included, lies outside the
   * I-JSON safe range (magnitude above 2^53 - 1), so the resolved form could
   * not canonicalise.
   */
  InvalidField: "declaration_error:invalid_field",

  /**
   * Step 5. An internal consistency rule failed: the §3.2 floor, the omission
   * pairs, a knob the profile does not consult, a composition outside the
   * declared surface, incremental_output without buffered_output: false or
   * model_calls, a binding at a point outside the surface, or a duplicate
   * binding id.
   */
  Inconsistent: "declaration_error:inconsistent",

  /**
   * Step 6. The surface or configuration names a point, capability, profile,
   * knob value, posture, unbuffered output or numeric timeout the host's code
   * cannot honour, including a value this version does not define where §4.5
   * gives it no fail-safe fallback.
   */
  SurfaceUnsupported: "declaration_error:surface_unsupported",

  /**
   * Step 7. The identity provider, approval resolver or approval redactor the
   * document names is not registered.
   */
  ReferenceUnresolved: "declaration_error:reference_unresolved",

  /** Step 8. A binding names a kind with no registered resolver. */
  KindUnknown: "declaration_error:kind_unknown",

  /**
   * Step 9. A kind resolver returned an error, raised, panicked, or returned
   * something that is not an interceptor.
   */
  BindingRejected: "declaration_error:binding_rejected",
}

/** OPTIONAL and informative; never checked against code. */
model Host {

  /** Lowercase host identifier, 1 to 64 characters. */
  @pattern("^[a-z0-9_-]{1,64}$")
  name: string;

  @minLength(1)
  @maxLength(64)
  version?: string;
}

/**
 * §7.2. A knob the declared profile does not consult is refused, never cleared;
 * a consulted knob left unset takes the §7.2 default.
 */
model CompositionConfig {

  profile?: CompositionProfile = CompositionProfile.SequentialFirstDeny;

  /** Consulted by sequential/first_deny only. Defaults to stop; refused under other profiles (§7.7.3). */
  on_approval?: OnApproval;

  /** Consulted by parallel/unanimous only. Defaults to deny. */
  on_disagreement?: ConflictResolution;

  /** Consulted by parallel/strictest only. Defaults to deny. */
  on_transform_conflict?: ConflictResolution;
}

model ApprovalConfig {

  /**
   * §9. A registered approval resolver by reference, or null (the default):
   * liftable denies stay denies.
   */
  @pattern("^[a-z][a-z0-9_-]{0,63}$")
  resolver?: string | null;

  /** §9 redaction seam. A registered approval redactor by reference, or null (the default). */
  @pattern("^[a-z][a-z0-9_-]{0,63}$")
  redactor?: string | null;
}

model PostureConfig {

  /** §13.1. Must equal the posture the host's code implements. */
  tool_seam_host_error?: ToolSeamHostError = ToolSeamHostError.Continue;
}

model TimeoutsConfig {

  /** §7 interceptor bound; default 5000. null means unbounded and must be written out. */
  interceptor_ms?: TimeoutMs;

  /** §9 resolver bound; defaults to the value of interceptor_ms. */
  approval_resolver_ms?: TimeoutMs;
}

model RecordsConfig {

  /**
   * In-memory record buffer bound; null (the default) is unbounded. The maximum
   * is 2^53 - 1 so the resolved document always canonicalises (§10.2).
   */
  @minValue(1)
  @maxValue(9007199254740991)
  max_buffered?: safeint | null;
}

model FailureConfig {

  /**
   * §6.3.1. The document default every binding's on_error inherits. deny keeps
   * the §6.3 substituted deny; continue substitutes an allow carrying
   * host_warning:control_failed and records the cause in substituted_for.
   */
  on_error?: OnError = OnError.Deny;
}

/**
 * Host configuration (§7.1). Every member is OPTIONAL; defaults are the values
 * the specification already names and fail closed.
 */
model Configuration {

  /** §8. */
  mode?: Mode = Mode.Enforce;

  composition?: CompositionConfig;

  /**
   * §10.1: "jcs-sha256" (the default), a registered custom provider name
   * (^[a-z][a-z0-9_-]{0,63}$, never a jcs prefix), or null (identity-unbound).
   */
  @pattern("^(jcs-sha256|(?!jcs)[a-z][a-z0-9_-]{0,63})$")
  identity_provider?: string | null;

  approval?: ApprovalConfig;
  posture?: PostureConfig;
  timeouts?: TimeoutsConfig;
  records?: RecordsConfig;
  failure?: FailureConfig;
}

model FirstDenySupport {

  @uniqueItems
  @minItems(1)
  on_approval?: OnApproval[];
}

model RunAllSupport {
}

model StrictestSupport {

  @uniqueItems
  @minItems(1)
  on_transform_conflict?: ConflictResolution[];
}

model UnanimousSupport {

  @uniqueItems
  @minItems(1)
  on_disagreement?: ConflictResolution[];
}

/**
 * Profiles and the knob values supported under each (§13.1). Only the knobs a
 * profile consults may appear; an absent knob member means the §7.2 default
 * value only.
 */
model ProfileSupport {

  `sequential/first_deny`?: FirstDenySupport;
  `sequential/run_all`?: RunAllSupport;
  `parallel/strictest`?: StrictestSupport;
  `parallel/unanimous`?: UnanimousSupport;
}

/** Omitted members inherit the host's own surface (§7.7.4). */
model SurfaceBase {
  /**
   * Points the host emits; always includes agent_startup, input, output and
   * agent_shutdown (§3.2), and omits the model or tool points only in pairs.
   */
  @uniqueItems
  @minItems(4)
  @maxItems(8)
  interception_points?: OpenInterceptionPoint[];

  @uniqueItems
  capabilities?: Capability[];

  profiles?: ProfileSupport;
}

/**
 * The surface of a host that buffers output (§12.1a), the default:
 * exposure_bound is absent. An exposure_bound member is invalid here despite
 * openness (§4.5, §7.7.4).
 */
@extension("not", #{ required: #["exposure_bound"] })
model BufferedSurface {
  ...SurfaceBase;

  /** §12.1a. false must be declared explicitly and requires exposure_bound. */
  buffered_output?: true = true;
}

/**
 * The surface of a host that streams output (§12.1a): buffered_output is
 * written as false and exposure_bound is present.
 */
model UnbufferedSurface {
  ...SurfaceBase;

  /** §12.1a. false must be declared explicitly and requires exposure_bound. */
  buffered_output: false;

  /** §12.1a. Present iff buffered_output is false. */
  @minLength(1)
  @maxLength(512)
  exposure_bound: string;
}

/** The declared surface (§13.1) in file form, by output posture. */
union Surface {
  BufferedSurface,
  UnbufferedSurface,
}

/** One interceptor binding (§7.7.5). */
model Binding {

  /** Unique in the array; stamped on verdicts[].name (§10.3). */
  id: Reference;

  /**
   * A lookup key into the host's kind registry and nothing more: never a path,
   * class name, URL or module the loader interprets. At least one dot, so every
   * kind carries a namespace the host controls. The first segments agent_hooks
   * and ctk are reserved. This specification defines no kinds.
   */
  @pattern("^[a-z][a-z0-9_-]*(\\.[a-z][a-z0-9_-]*)+$")
  @maxLength(128)
  kind: string;

  /**
   * Kind-specific; handed to the kind resolver unchanged. The loader interprets
   * none of it; its one check here is the document-wide integer bound of §7.7.6
   * (no integer token above 2^53 - 1, so the resolved form canonicalises).
   * Default {}.
   */
  config?: unknown;

  /**
   * Points this binding runs at, each in the surface. Default: every surface
   * point.
   */
  @uniqueItems
  @minItems(1)
  at?: OpenInterceptionPoint[];

  /** Per-binding bound. Default: configuration.timeouts.interceptor_ms; null is unbounded. */
  timeout_ms?: TimeoutMs;

  /**
   * §6.3.1 failure posture for this binding: what the host does when the
   * interceptor raises, times out or returns an invalid verdict. Default:
   * configuration.failure.on_error.
   */
  on_error?: OnError;
}

// Example: [document policy](../examples/HostDeclaration/document-policy.json)
// Example: [default failure posture](../examples/HostDeclaration/default-failure-posture.json)
// Example: [failure posture](../examples/HostDeclaration/failure-posture.json)
// Example: [streaming](../examples/HostDeclaration/streaming-document-policy.json)
/**
 * A host declaration document (§7.7): one JSON object that
 * fixes a host's configuration (§7.1, §8, §10.1, §13.1), its declared surface
 * (§13.1) and its interceptor bindings. The document's spec member selects
 * its format and behavior; this file describes agent-hooks/draft. Every object is
 * open: a loader ignores members this version does not define (§4.5), and they
 * never enter the resolved form. Value sets are open too; §4.5 gives each
 * unknown value its fail-safe meaning. This schema
 * is self-contained so a settings validator can use it alone. Rules it cannot
 * express (knob consistency, the §3.2 floor, surface against the host's code,
 * registered names) live in the loader (§7.7.6).
 */
@summary("Agent Hooks — host declaration document (agent-hooks/draft)")
@jsonSchema
model HostDeclaration {

  /** Defaults to the specification's host configuration defaults (§7.7.3). */
  configuration?: Configuration;

  /**
   * Ordered: array order is dispatch order. REQUIRED, so an empty-deny host
   * (zero bindings) is written down rather than arrived at by omission. Binding
   * ids are unique.
   */
  @maxItems(256)
  bindings: Binding[];

  /** Ignored by the loader; kept for editors. */
  $schema?: string;

  /**
   * REQUIRED. The specification version the document is written for
   * (§7.7.3, §7.7.6): this version's wire string. A document written for a
   * released version names that version's own string instead, and is
   * read by that version's rules.
   */
  spec: "agent-hooks/draft";

  /** OPTIONAL. An operator label for logs. Never stamped on records. */
  @pattern("^[a-z0-9][a-z0-9._-]{0,63}$")
  id?: string;

  host?: Host;

  /**
   * The declared surface (§13.1) in file form. OPTIONAL: when absent the host's
   * own code surface applies. Every stated member must be a subset of what the
   * host's code reports; a document a conformance claim cites carries this block
   * explicitly.
   */
  surface?: Surface;

  /**
   * Host-specific extras, kept verbatim and never read by the loader. Defaults
   * to an empty object. The loader checks the §4.4 key grammar; the namespace
   * reservations bind the writer, not the loader (§7.7.3).
   */
  extensions?: Extensions;
}
