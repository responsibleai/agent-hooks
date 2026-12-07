// Copyright (c) Microsoft. All rights reserved.

using TypeSpec.JsonSchema;

@baseUri("https://responsibleai.github.io/agent-hooks/schema/draft/conformance/")
namespace AgentHooks.Conformance;

/**
 * Language-agnostic conformance test case for the draft specification (AGENT-HOOKS-DRAFT §13.2). Scripted interceptors return the complete per-hook response envelope {verdict, extensions?} (§5), validated against the <Hook>HookResponse schema selected by the rule's interception point; recorded requests are validated against the matching <Hook>Request schema. Verdicts use the three-decision vocabulary (§5.1): an escalation is a deny with an approval block; a warning is an allow with a warnings[] entry. Non-finite floats (NaN/Infinity) and lone surrogates cannot be expressed in a JSON vector file; those guards are pinned by per-SDK unit tests instead (§4.4).
 */
@summary("Agent Hooks — CTK vector")
@jsonSchema
@extension(
  "oneOf",
  #[
    #{ required: #["interceptor_script"] },
    #{ required: #["interceptor_scripts"] }
  ]
)
@extension(
  "allOf",
  #[
    #{
      `if`: #{
        required: #["host_declaration"],
        not: #{
          properties: #{ host_declaration_invalid: #{ `const`: true } },
          required: #["host_declaration_invalid"],
        },
      },
      then: #{
        properties: #{
          host_declaration: #{
            $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/HostDeclaration.json",
            description: "Draft declarations select the schema with `spec` alone (§7.7.3, §7.7.6).",
          },
        },
      },
    }
  ]
)
model `vectors.schema` {
  ...Record<never>;

  @pattern("^AH-CTK-[0-9]{3}(-[a-z0-9-]+)?$")
  id: string;

  title: string;

  /** Section of AGENT-HOOKS-DRAFT this vector verifies. */
  spec_clause: string;

  /**
   * The first specification version whose test set ships this vector. Absent means the vector is part of the released set, which the gating runs use against the newest released version. `draft` marks a vector of the working test set for the next version: it runs under agent-hooks/draft only, and a harness under a released version skips it with the reason "draft-only vector; see #188".
   */
  introduced_in?: IntroducedIn;

  /** Enforcement mode the harness MUST set for this run (§8). */
  mode?: AgentHooks.Mode = AgentHooks.Mode.Enforce;

  capabilities?: Capability[] = #[];
  scenario: Scenario;
  interceptor_script?: InterceptorRule[];
  approval_script?: ApprovalRule[] = #[];
  expect: Expect;

  /**
   * Multi-interceptor form (§7.1 fold-through): one rule list per registered interceptor, in registration order. Mutually exclusive with interceptor_script. An empty array registers zero interceptors.
   */
  interceptor_scripts?: InterceptorRule[][];

  /**
   * Composition profile the harness MUST declare for this run (§7.2). Absent means sequential/first_deny with on_approval: stop.
   */
  composition?: {
    ...Record<never>;
    profile: AgentHooks.CompositionProfile;
    on_approval?: AgentHooks.OnApproval;
    on_disagreement?: AgentHooks.ConflictResolution;
    on_transform_conflict?: AgentHooks.ConflictResolution;
  };

  /**
   * Identity provider the harness MUST declare (§10.1). Absent means jcs-sha256; null means identity-unbound; "ctk-fault" means a custom provider named ctk-fault that fails on every compute (pins the §10.1 provider-failure rule). Other custom providers are functions and not vector-expressible.
   */
  identity_provider?: "jcs-sha256" | "ctk-fault" | null;

  /**
   * Declared-surface tag (§13.1): grouping runner results by part is the conformance report (e.g. composition/parallel_strictest, approval_seam, identity_provider).
   */
  part?: string;

  /**
   * §9 redaction seam: the harness MUST register an approval redactor (registered name ctk-redact) that replaces the value at each listed dotted path of the request (the same path grammar as match and expect.interceptions[].context, e.g. tool_call.args.amount) with the string "[redacted]" in the context it places in the ApprovalRequest. The request identity is computed over the redacted context. Paths name request members; the legacy $target/$policy_target roots are not part of the draft (§5.1.2.4).
   */
  redact_for_approval?: RedactionPath[];

  /**
   * §7.7.9: the host declaration document under test. The harness MUST build its emitter from this document and the CTK registry (kind ctk.scripted, a standard interceptor the emitter wraps in its own timer, and kind ctk.managed, the same scripted interceptor registered through the managed-interceptor path of spec 7 so it owns its deadline and reports a typed outcome; both take config {"script": i} selecting interceptor_scripts[i]; identity provider ctk-fault, approval resolver ctk-scripted, redactor ctk-redact) through the loader, and report the load outcome in RunRecord.load. Draft documents validate against the spec-only host-declaration schema unless host_declaration_invalid is true.
   */
  host_declaration?: Record<unknown>;

  /**
   * True on a refusal vector whose document deliberately breaks the host-declaration JSON schema (a reserved version, a missing version, an unknown member, an enum violation), so schema-lint does not validate it against that schema. The loader's refusal class is still pinned by expect.load.
   */
  host_declaration_invalid?: boolean = false;
}

/**
 * int64_json marks vectors whose JSON carries integers beyond 2^53 (within i64/u64): a JavaScript harness cannot even load such a file without silent rounding (JSON.parse), so it omits the capability and skips. bigint_json marks vectors carrying integers beyond u64/i64, which additionally exceed serde_json's integer range — only harness languages whose JSON layer preserves raw numeric tokens (Python int, Go json.Number, .NET JsonNode) can claim it. buffered_output is declaration-only (§12.1a): it appears in a host's declared surface and claim, never as a vector requirement — the CTK's mocked I/O cannot exercise streaming egress. incremental_output marks the streaming/incremental vector part (§12.1 exception): the host declares buffered_output: false, mediates post_model_call incrementally with watermark-gated release (declared exposure bound: none), and its harness can drive a chunked mock stream (scenario respond.stream) and report released_output and persisted content. A host that buffers (buffered_output: true, the default) does not declare it and skips these vectors. host_declaration marks the declaration parts (§7.7.9): the host builds its emitter from the host declaration document the vector carries, through the loader, and surfaces refusal as a load outcome.
 */
enum Capability {
  model_calls,
  tool_calls,
  parallel_tool_calls,
  streaming,
  multi_turn,
  int64_json,
  bigint_json,
  buffered_output,
  incremental_output,
  host_declaration,
}

@pattern("^[a-z_]+(\\.[A-Za-z0-9_-]+|\\[[0-9]+\\])*$")
scalar RedactionPath extends string;

model Scenario {
  ...Record<never>;
  input: AgentHooks.Input;
  tools?: {
    name: string;
    schema?: Record<unknown>;
    behavior: {
      when_args?: Record<unknown>;
      `return`: unknown;
      is_error?: boolean = false;
    }[];
  }[] = #[];
  model_script?: {
    respond: {
      /**
       * Chunked delivery of this response for an incremental_output host (§12.1 exception): the mock model delivers these chunks in order, each chunk boundary closes one evaluated segment, and the host emits one post_model_call per segment over the assembled prefix through that chunk (response.content is the prefix; response.finish_reason is "incremental" for a non-final segment and this respond's finish_reason for the final one). The chunk concatenation MUST equal content. Ignored by buffered hosts, which never run a vector carrying incremental_output.
       */
      @minItems(1)
      stream?: string[];

      /**
       * The mock stream terminates abnormally after delivering the listed chunks: the final chunk is a partial segment no emission covers and the scripted finish_reason never arrives. The host has residue no emission evaluated and MUST fail closed per §12.1 exception item 3 — a post_model_call over the full delivered assembly with response.finish_reason "stream_incomplete" and a deny self-verdict host_error:streaming_unsupported — withholding and not persisting the residue. Only meaningful with stream.
       */
      stream_truncated?: boolean = false;

      content: unknown;
      tool_calls: {
        id: string;
        name: string;
        args: AgentHooks.JsonObject;
      }[];
      finish_reason: string;
    };
  }[] = #[];
}

@extension("oneOf", #[#{ required: #["return"] }, #{ required: #["fault"] }])
@extension("dependentRequired", #{ return_invalid: #["return"] })
@extension(
  "allOf",
  #[
    #{
      `if`: #{
        required: #["at"],
        properties: #{ at: #{ `const`: "agent_startup" } },
      },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/AgentStartupHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/AgentStartupHookResponse.json",
            },
          },
        },
      },
    },
    #{
      `if`: #{ required: #["at"], properties: #{ at: #{ `const`: "input" } } },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/InputHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/InputHookResponse.json",
            },
          },
        },
      },
    },
    #{
      `if`: #{
        required: #["at"],
        properties: #{ at: #{ `const`: "pre_model_call" } },
      },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PreModelHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PreModelHookResponse.json",
            },
          },
        },
      },
    },
    #{
      `if`: #{
        required: #["at"],
        properties: #{ at: #{ `const`: "post_model_call" } },
      },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PostModelHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PostModelHookResponse.json",
            },
          },
        },
      },
    },
    #{
      `if`: #{
        required: #["at"],
        properties: #{ at: #{ `const`: "pre_tool_call" } },
      },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PreToolHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PreToolHookResponse.json",
            },
          },
        },
      },
    },
    #{
      `if`: #{
        required: #["at"],
        properties: #{ at: #{ `const`: "post_tool_call" } },
      },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PostToolHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/PostToolHookResponse.json",
            },
          },
        },
      },
    },
    #{
      `if`: #{ required: #["at"], properties: #{ at: #{ `const`: "output" } } },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/OutputHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/OutputHookResponse.json",
            },
          },
        },
      },
    },
    #{
      `if`: #{
        required: #["at"],
        properties: #{ at: #{ `const`: "agent_shutdown" } },
      },
      then: #{
        `if`: #{
          required: #["return_invalid"],
          properties: #{ return_invalid: #{ `const`: true } },
        },
        then: #{
          properties: #{
            `return`: #{
              not: #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/AgentShutdownHookResponse.json",
              },
            },
          },
        },
        `else`: #{
          properties: #{
            `return`: #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/AgentShutdownHookResponse.json",
            },
          },
        },
      },
    }
  ]
)
model InterceptorRule {
  ...Record<never>;

  at: AgentHooks.InterceptionPoint;

  /** Dotted-path -> expected-value predicates against the request (<Hook>Request). All must match. */
  match?: Record<unknown>;

  /** The complete hook response (§5): {verdict, extensions?}. Validated against the <Hook>HookResponse schema for the rule's `at`. Transforms replace a whole member ({input}, {messages}, {response}, {args}, {value}, {output}); agent_startup and agent_shutdown admit no transform. The scripted interceptor returns this value verbatim, including extensions. */
  `return`?: {};

  /**
   * Fault injection: 'raise' makes the scripted interceptor raise/throw natively (exercises §6.3 host_error:interceptor_failed); 'malformed_verdict' returns a response that fails its per-hook response schema ({"verdict": {"decision": "transform"}}, a transform with no replacement; exercises host_error:verdict_invalid); 'mutate' makes the wrapper mutate the received context in-place and return allow (exercises §7 copy isolation, TM-05); 'hang' makes the scripted interceptor not return before the binding's timeout (exercises §6.3 host_error:interceptor_timeout; the vector sets a small timeout_ms on the binding; under kind ctk.scripted the emitter's own timer must fire, and the wrapper returns allow once the timeout plus a grace period has passed so a host that does not bound execution fails the vector instead of hanging it; under kind ctk.managed the interceptor waits out the bound it was handed, cleans up and reports the typed timeout outcome of §7); 'cancel' is defined only for kind ctk.managed: the managed scripted interceptor reports the typed cancelled outcome at the matched point (exercises the rule that cancellation is deny host_error:interceptor_failed and never continues, §6.3.1). Mutually exclusive with 'return'.
   */
  fault?: InterceptorFault;

  /**
   * True on a negative vector whose scripted `return` deliberately fails the per-hook response schema for `at`. The vector schema then requires `return` not to validate against that schema. The host reports host_error:verdict_invalid and applies the binding's error posture (§5, §6.3). Only meaningful with return.
   */
  return_invalid?: boolean = false;
}

model ApprovalRule {
  ...Record<never>;
  match?: Record<unknown>;

  @extension("oneOf", #[#{ required: #["outcome"] }, #{ required: #["fault"] }])
  @extension(
    "if",
    #{ required: #["verdict_invalid"], properties: #{ verdict_invalid: #{ `const`: true } } }
  )
  @extension(
    "then",
    #{
      required: #["verdict"],
      properties: #{
        verdict: #{
          not: #{
            anyOf: #[
              #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/ApprovalResolution.json#/$defs/AllowVerdict",
              },
              #{
                $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/ApprovalResolution.json#/$defs/DenyVerdict",
              }
            ],
          },
        },
      },
    }
  )
  @extension(
    "else",
    #{
      properties: #{
        verdict: #{
          anyOf: #[
            #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/ApprovalResolution.json#/$defs/AllowVerdict",
            },
            #{
              $ref: "https://responsibleai.github.io/agent-hooks/schema/draft/ApprovalResolution.json#/$defs/DenyVerdict",
            }
          ],
        },
      },
    }
  )
  resolve: {
    outcome?: AgentHooks.Outcome;

    /** The resolution verdict (§9): an allow for approve or a deny for reject, validated against the generated ApprovalResolution verdict shapes unless verdict_invalid is true. */
    verdict?: {};

    /**
     * Fault injection: the scripted resolver raises/throws natively (exercises §6.3/§9 host_error:approval_resolver_failed). Mutually exclusive with 'outcome'.
     */
    fault?: ResolverFault;

    /**
     * Return this context_identity instead of echoing the request's (violates the §9 echo rule; exercises host_error:approval_identity_mismatch).
     */
    identity_override?: string;

    /**
     * §9 redaction pinning: the scripted resolver recomputes the jcs-sha256 identity from the request context it actually received and echoes that, so a host that computed the request identity over a different (unredacted) context fails the echo rule. Overrides identity_override.
     */
    echo_recomputed?: boolean;

    /**
     * True on a negative vector whose resolution verdict deliberately fails both the allow and deny verdict shapes (e.g. a transform), pinning §9 resolution validation step 3 (host_error:verdict_invalid).
     */
    verdict_invalid?: boolean = false;
  };
}

@extension(
  "anyOf",
  #[
    #{ required: #["interceptions", "run_outcome"] },
    #{
      required: #["load"],
      properties: #{
        load: #{
          type: "object",
          required: #["outcome"],
          properties: #{ outcome: #{ `const`: "refused" } },
        },
      },
    }
  ]
)
model Expect {
  ...Record<never>;
  interceptions?: {
    interception_point: AgentHooks.InterceptionPoint;

    /** Dotted-path -> expected-value assertions against the recorded request. Paths name request members (e.g. tool_call.args.url); the draft has no target alias, sequence, or session members. */
    context?: Record<unknown>;

    /** When true (the default), validate the recorded request against the <Hook>Request schema for its interception_point, not only the AgentContext union. */
    context_must_validate?: boolean = true;

    /**
     * Substrings that MUST appear somewhere in the serialization of the recorded AgentContext — shape-agnostic: pins that content surfaced to this interception point in SOME form (e.g. a deny reason surfaced to the model per §6.2) without prescribing message layout or payload format. Needles should avoid characters JSON escapes (quotes, backslashes, control characters).
     */
    context_must_contain?: string[];

    /**
     * Substrings that MUST NOT appear anywhere in the serialization of the recorded AgentContext — pins non-incorporation (§6.1): a discarded result must not surface here in any form. Same needle caveat as context_must_contain.
     */
    context_must_not_contain?: string[];
  }[];
  sequence_strict?: boolean = true;

  interceptions_absent?: AgentHooks.InterceptionPoint[];

  tool_invocations?: {
    name: string;
    args: AgentHooks.JsonObject;
  }[];
  tool_not_invoked?: string[];

  /**
   * Substrings that MUST each appear in at least one entry of RunRecord.host_messages, the host messages the harness reports the host delivered to the principal during the run, in order (§6.3.1 principal notification: a continuation must name the binding and the host_error:* reason and say the action continued). Same needle caveat as context_must_contain. A vector that omits it asserts nothing about host messages.
   */
  host_messages_must_contain?: string[];

  final_output?: unknown;

  /**
   * Caller-visible content the host actually egressed, in order, by the end of the run (streaming/incremental part only). Asserted against RunRecord.released_output, which the harness of an incremental_output host MUST report. Distinct from final_output: a stream denied mid-way returns no final output, yet the prefix released under covering verdicts had already reached the caller and is pinned here.
   */
  released_output?: unknown;

  /**
   * Substrings that MUST NOT appear anywhere in the serialization of RunRecord.persisted — the harness-reported durable incorporations the host made for this session (conversation history, session stores; §6.1, §12.1 exception item 4). A host that persists nothing reports an empty value and passes vacuously, which is the always-safe §6.1 posture; the assertion pins that withheld or unevaluated stream content never became durable.
   */
  persisted_must_not_contain?: string[];

  /**
   * The run outcome for a host with the spec-default posture. When run_outcome_by_posture is present, this MUST equal its outcomes entry for the default posture value (the engine enforces the equality), so pre-posture runners resolve the same expectation for default-posture hosts.
   */
  run_outcome?: RunOutcome;

  /**
   * Posture-conditional run outcome, for behavior the spec permits either way (§6.2). The runner forwards the harness's declared posture and the engine selects the single outcome that declared surface must produce — each (vector, declared surface) pair stays single-valued, so a pass never means "one of several outcomes happened".
   */
  run_outcome_by_posture?: {
    ...Record<never>;

    /**
     * The declared host posture (§13.1) that selects the expected outcome. tool_seam_host_error: what the host does with the run after a host_error:* deny at pre_tool_call/post_tool_call — "continue" (the §6.2 default: surface a tool error to the model and keep the loop going) or "terminate" (the host's own semantics terminate the turn, which §6.2 explicitly permits).
     */
    posture: OutcomePosture;

    outcomes: {
      ...Record<never>;
      continue: RunOutcome;
      terminate: RunOutcome;
    };
  };

  /**
   * Assert input_identity == enforced_identity for all interception points (false to assert they differ at some interception point).
   */
  identities_equal?: boolean;

  /**
   * §7.7.9: the expected load outcome for a vector carrying host_declaration. With outcome refused the vector has no run: interceptions and run_outcome are absent, and the engine asserts that no record and no interception exists.
   */
  load?: {
    ...Record<never>;
    outcome: LoadOutcome;

    /** The refusal class the loader MUST report (§7.7.6); meaningful with outcome refused. */
    class?: AgentHooks.DeclarationErrorCode;

    /**
     * Pin that the value, JSON text, file and builder construction paths resolved the document to one canonical form (§7.7.7). The runner proves this on every declaration vector; a divergence always fails.
     */
    paths_equivalent?: boolean;
  };

  /** Forward-scan-ordered record assertions, matched by interception_point. */
  records?: {
    ...Record<never>;

    interception_point: AgentHooks.InterceptionPoint;

    /**
     * Dotted-path -> expected-value assertions against the wire-shaped InterceptionRecord (§10.3): verdict.*, composition.*, verdicts[i].* (including verdicts[i].substituted_for, §6.3.1), verdict.warnings[i].*, fold_truncated, resolved_by, identity_provider, input_identity/enforced_identity (null for the null provider). A path may name declaration (§7.7.8).
     */
    assert?: Record<unknown>;

    /**
     * Dotted paths that MUST NOT resolve on the matched record (e.g. verdict.transform.value under the §10.3 payload-free projection).
     */
    absent?: string[];

    /**
     * Dotted paths that MUST resolve on the matched record without pinning the value (e.g. timestamp, whose value is host-dynamic).
     */
    present?: string[];
  }[];
}

/** Specification versions a vector may name in introduced_in; extend when a version is released. */
enum IntroducedIn {
  V0_1: "0.1",
  Draft: "draft",
}

enum InterceptorFault {
  Raise: "raise",
  MalformedVerdict: "malformed_verdict",
  Mutate: "mutate",
  Hang: "hang",
  Cancel: "cancel",
}

enum ResolverFault {
  Raise: "raise",
}

enum RunOutcome {
  Completed: "completed",
  Blocked: "blocked",
  Error: "error",
}

enum OutcomePosture {
  ToolSeamHostError: "tool_seam_host_error",
}

enum LoadOutcome {
  Accepted: "accepted",
  Refused: "refused",
}

