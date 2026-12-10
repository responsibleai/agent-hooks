// Copyright (c) Microsoft. All rights reserved.

use agent_hooks::{ffi_surface, HostError, InterceptorResponse};
use agent_hooks::{SpecVersion, SPEC_VERSION_0_1};
use serde_json::{json, Value};

const PRE_TOOL_TRANSFORM: &str =
    include_str!("../../../../spec/draft/schema/examples/PreToolHookResponse/transform.json");

#[tokio::test]
async fn draft_pre_tool_replacement_goes_through_the_emitter() {
    use agent_hooks::{
        draft_pre_tool_verdict_from_json, AgentContext, AgentContextBuilder, EnforcementMode,
        InterceptionEmitter, InterceptionPoint, Interceptor, Verdict,
    };

    struct Control;
    #[async_trait::async_trait]
    impl Interceptor for Control {
        async fn intercept(&self, ctx: &AgentContext) -> Verdict {
            draft_pre_tool_verdict_from_json(ctx, PRE_TOOL_TRANSFORM).unwrap()
        }
    }

    let original = json!({"query":"original", "not_preserved":true});
    let replacement = json!({"query":"document retention policy", "collection":"public"});
    for (mode, expected) in [
        (EnforcementMode::Enforce, &replacement),
        (EnforcementMode::EvaluateOnly, &original),
    ] {
        let mut emitter = InterceptionEmitter::new(SpecVersion::Draft, mode, None);
        emitter.register_at(
            Box::new(Control),
            None,
            Some([InterceptionPoint::PreToolCall].into()),
        );
        let mut ctx = AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
            .pre_tool_call("call", "search", original.clone());
        let outcome = emitter.emit(&mut ctx).await.unwrap();
        assert_eq!(
            outcome.record.verdict.decision,
            agent_hooks::Decision::Transform
        );
        assert_eq!(&outcome.target, expected);
        assert_eq!(
            ctx["tool_call"],
            json!({"id":"call","name":"search","args":expected})
        );
    }
}

#[test]
fn draft_pre_tool_decoder_is_bound_to_its_contract() {
    use agent_hooks::{draft_pre_tool_verdict_from_json, AgentContextBuilder, Decision};

    let mut builder = AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session");
    let ctx = builder.pre_tool_call("call", "search", json!({}));
    for (raw, decision) in [
        (
            include_str!("../../../../spec/draft/schema/examples/PreToolHookResponse/allow.json"),
            Decision::Allow,
        ),
        (
            include_str!("../../../../spec/draft/schema/examples/PreToolHookResponse/deny.json"),
            Decision::Deny,
        ),
    ] {
        assert_eq!(
            draft_pre_tool_verdict_from_json(&ctx, raw)
                .unwrap()
                .decision,
            decision
        );
    }
    for raw in [
        include_str!("../../../../spec/draft/schema/examples/PreModelHookResponse/transform.json"),
        r#"{"decision":"allow"}"#,
        r#"{"verdict":{"decision":"unknown"}}"#,
        r#"{"verdict":{"decision":"transform"}}"#,
        r#"{"verdict":{"decision":"transform","transform":null}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"path":"$target","value":{}}}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":[]}}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":null}}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":{},"args":{"x":1}}}}"#,
        r#"{"verdict":{"decision":"deny","approval":null}}"#,
        r#"{"verdict":{"decision":"allow","warnings":null}}"#,
        r#"{"verdict":{"decision":"allow","warnings":[{"message":null}]}}"#,
        r#"{"verdict":{"decision":"allow","evidence":{"artefact":null}}}"#,
        r#"{"verdict":{"decision":"allow","evidence":{"verification_pointers":null}}}"#,
        r#"{"verdict":{"decision":"allow"},"extensions":null}"#,
        r#"{"verdict":{"decision":"allow"},"extensions":{"Bad-Name":{}}}"#,
    ] {
        assert_eq!(
            draft_pre_tool_verdict_from_json(&ctx, raw).unwrap_err().0,
            HostError::VerdictInvalid,
            "{raw}"
        );
    }
    for other in [
        builder.output(json!("text")),
        AgentContextBuilder::new(SpecVersion::V0_1, "agent", "test", "session").pre_tool_call(
            "call",
            "search",
            json!({}),
        ),
    ] {
        assert_eq!(
            draft_pre_tool_verdict_from_json(&other, PRE_TOOL_TRANSFORM)
                .unwrap_err()
                .0,
            HostError::ContextInvalid
        );
    }
}

#[test]
fn draft_pre_tool_provider_metadata_rejects_reserved_namespaces() {
    let ctx = agent_hooks::AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({}));
    for (namespace, allowed) in [
        ("agent_hooks", false),
        ("acs", false),
        ("ctk", false),
        ("aacs", true),
    ] {
        let response =
            json!({"verdict":{"decision":"allow"},"extensions":{namespace:{"receipt":"id"}}});
        let result = agent_hooks::draft_pre_tool_verdict_from_json(&ctx, &response.to_string());
        if allowed {
            assert_eq!(result.unwrap().decision, agent_hooks::Decision::Allow);
        } else {
            assert_eq!(result.unwrap_err().0, HostError::VerdictInvalid);
        }
    }
}

#[test]
fn draft_pre_tool_checks_the_received_evidence_size() {
    let ctx = agent_hooks::AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({}));
    let mut evidence = json!({"artefact":"","verification_pointers":{}});
    let padding = agent_hooks::EVIDENCE_MAX_BYTES - agent_hooks::canonical_json(&evidence).len();
    for extra in [0, 1] {
        evidence["artefact"] = json!("x".repeat(padding + extra));
        let response = json!({"verdict":{"decision":"allow","evidence":evidence}});
        let result = agent_hooks::draft_pre_tool_verdict_from_json(&ctx, &response.to_string());
        if extra == 0 {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().0, HostError::VerdictInvalid);
        }
    }
    let oversized_unknown = json!({
        "verdict": {
            "decision": "allow",
            "evidence": {"artefact": "sha256:00", "future": "x".repeat(agent_hooks::EVIDENCE_MAX_BYTES)}
        }
    });
    assert_eq!(
        agent_hooks::draft_pre_tool_verdict_from_json(&ctx, &oversized_unknown.to_string())
            .unwrap_err()
            .0,
        HostError::VerdictInvalid
    );

    // Rounding the number down by one ULP would shorten its canonical spelling.
    let mut evidence = json!({"future": 52.314008204106244, "artefact": ""});
    let padding =
        agent_hooks::EVIDENCE_MAX_BYTES + 1 - agent_hooks::canonical_json(&evidence).len();
    evidence["artefact"] = json!("x".repeat(padding));
    let raw = json!({"verdict":{"decision":"allow","evidence":evidence}});
    assert_eq!(
        agent_hooks::draft_pre_tool_verdict_from_json(&ctx, &raw.to_string())
            .unwrap_err()
            .0,
        HostError::VerdictInvalid
    );
}

#[test]
fn draft_pre_tool_distinguishes_numbers_from_objects() {
    let ctx = agent_hooks::AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({}));
    let decode = |args: &str| {
        let text =
            format!(r#"{{"verdict":{{"decision":"transform","transform":{{"args":{args}}}}}}}"#);
        agent_hooks::draft_pre_tool_verdict_from_json(&ctx, &text)
    };
    assert_eq!(decode("1.5").unwrap_err().0, HostError::VerdictInvalid);
    let args = decode(r#"{"rate":1.5,"data":{"$serde_json::private::Number":"42"}}"#)
        .unwrap()
        .transform
        .unwrap()
        .value;
    assert_eq!(args["rate"].as_f64(), Some(1.5));
    assert_eq!(args["data"]["$serde_json::private::Number"], "42");
    assert!(decode(r#"{"rate":1e400}"#).is_err());
}

#[test]
fn draft_pre_tool_preserves_binary64_replacements() {
    let ctx = agent_hooks::AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({}));
    let raw = r#"{"verdict":{"decision":"transform","transform":{"args":{"latitude":52.314008204106244}}}}"#;
    let verdict = agent_hooks::draft_pre_tool_verdict_from_json(&ctx, raw).unwrap();
    assert_eq!(
        verdict.transform.unwrap().value["latitude"].as_f64(),
        Some(52.314008204106244)
    );
}

#[test]
fn draft_pre_tool_never_rounds_integer_tokens() {
    let ctx = agent_hooks::AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({}));
    for id in ["18446744073709551617", "-9223372036854775809"] {
        let raw = format!(
            r#"{{"verdict":{{"decision":"transform","transform":{{"args":{{"ids":[{id}]}}}}}}}}"#
        );
        assert_eq!(
            agent_hooks::draft_pre_tool_verdict_from_json(&ctx, &raw)
                .unwrap_err()
                .0,
            HostError::VerdictInvalid
        );
    }
    let raw = r#"{"verdict":{"decision":"transform","transform":{"args":{"id":18446744073709551615,"quoted":"18446744073709551617"}}}}"#;
    let v = agent_hooks::draft_pre_tool_verdict_from_json(&ctx, raw).unwrap();
    let args = v.transform.unwrap().value;
    assert_eq!(args["id"].as_u64(), Some(u64::MAX));
    assert_eq!(args["quoted"], "18446744073709551617");
}

#[tokio::test]
async fn draft_pre_tool_ignores_unknown_members_per_open_schema() {
    use agent_hooks::{
        draft_pre_tool_verdict_from_json, AgentContext, AgentContextBuilder, Decision,
        EnforcementMode, InterceptionEmitter, InterceptionPoint, Interceptor, Verdict,
    };

    let ctx = AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({"query": "orig"}));

    // §4.5, §5, §5.1: unknown members on the envelope, verdict, warning and
    // evidence are ignored, including members defined for other decisions.
    let allow_raw = r#"{
        "verdict": {
            "decision": "allow",
            "scope": "session",
            "future": null,
            "approval": {"ticket": "ignored"},
            "transform": {"args": {"query": "ignored"}},
            "warnings": [{"reason": "w", "message": "m", "future": null, "extra": "dropped"}],
            "evidence": {"artefact": "sha256:00", "future": null, "extra": "dropped"}
        },
        "ctk_unknown_member": true
    }"#;
    let allow = draft_pre_tool_verdict_from_json(&ctx, allow_raw).unwrap();
    assert_eq!(allow.decision, Decision::Allow);
    assert!(allow.approval.is_none());
    assert!(allow.transform.is_none());
    assert_eq!(allow.warnings.len(), 1);
    assert_eq!(allow.warnings[0].reason.as_deref(), Some("w"));
    assert_eq!(
        allow.evidence.as_ref().and_then(|e| e.artefact.as_deref()),
        Some("sha256:00")
    );
    let recorded = serde_json::to_string(&allow).unwrap();
    assert!(!recorded.contains("dropped"));
    assert!(!recorded.contains("ignored"));

    // Deny keeps its approval block and ignores unknown/other-decision members.
    let deny = draft_pre_tool_verdict_from_json(
        &ctx,
        r#"{"verdict":{"decision":"deny","approval":{"note":null},"transform":{"args":{}}}}"#,
    )
    .unwrap();
    assert_eq!(deny.decision, Decision::Deny);
    assert!(deny.is_liftable());
    assert!(deny.transform.is_none());

    // Transform keeps only args and ignores unknown siblings and other-decision
    // members; the emitter preserves unknown tool_call members outside args (§4.5).
    struct TransformControl;
    #[async_trait::async_trait]
    impl Interceptor for TransformControl {
        async fn intercept(&self, ctx: &AgentContext) -> Verdict {
            draft_pre_tool_verdict_from_json(
                ctx,
                r#"{
                    "verdict": {
                        "decision": "transform",
                        "approval": {"ignored": true},
                        "transform": {"args": {"query": "safe"}, "id": "ignored", "future": null}
                    },
                    "future_root": {"ok": 1}
                }"#,
            )
            .unwrap()
        }
    }

    let mut emitter = InterceptionEmitter::new(SpecVersion::Draft, EnforcementMode::Enforce, None);
    emitter.register_at(
        Box::new(TransformControl),
        None,
        Some([InterceptionPoint::PreToolCall].into()),
    );
    let mut emit_ctx = AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({"query": "orig", "dropped": true}));
    emit_ctx["tool_call"]["provider_meta"] = json!({"origin": "mock"});
    let outcome = emitter.emit(&mut emit_ctx).await.unwrap();
    assert_eq!(outcome.record.verdict.decision, Decision::Transform);
    assert_eq!(outcome.target, json!({"query": "safe"}));
    assert_eq!(
        emit_ctx["tool_call"],
        json!({
            "id": "call",
            "name": "search",
            "args": {"query": "safe"},
            "provider_meta": {"origin": "mock"}
        })
    );
}

#[tokio::test]
async fn draft_pre_tool_enforces_i_json_on_non_replacement_members() {
    use agent_hooks::{
        draft_pre_tool_verdict_from_json, AgentContext, AgentContextBuilder, EnforcementMode,
        InterceptionEmitter, InterceptionPoint, Interceptor, Verdict,
    };

    let ctx = AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({}));
    for raw in [
        r#"{"verdict":{"decision":"allow"},"future":{"n":9007199254740992}}"#,
        r#"{"verdict":{"decision":"allow"},"future":-9007199254740992}"#,
        r#"{"verdict":{"decision":"allow","future":9007199254740992}}"#,
        r#"{"verdict":{"decision":"allow","warnings":[{"reason":"w","future":9007199254740992}]}}"#,
        r#"{"verdict":{"decision":"allow","evidence":{"artefact":"a","future":9007199254740992}}}"#,
        r#"{"verdict":{"decision":"allow","transform":{"args":{"n":9007199254740992}}}}"#,
        r#"{"verdict":{"decision":"deny","approval":{"n":9007199254740992}}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":{},"future":9007199254740992}}}"#,
        r#"{"verdict":{"decision":"allow"},"future":{"a":1,"a":2}}"#,
    ] {
        assert_eq!(
            draft_pre_tool_verdict_from_json(&ctx, raw).unwrap_err().0,
            HostError::VerdictInvalid,
            "{raw}"
        );
    }
    assert!(draft_pre_tool_verdict_from_json(
        &ctx,
        r#"{"verdict":{"decision":"allow"},"pos":9007199254740991,"neg":-9007199254740991}"#
    )
    .is_ok());

    // Only the transform replacement args defers the 2^53 identity domain check
    // to finalize (host_error:context_invalid under jcs-sha256).
    struct BigIntTransform;
    #[async_trait::async_trait]
    impl Interceptor for BigIntTransform {
        async fn intercept(&self, ctx: &AgentContext) -> Verdict {
            draft_pre_tool_verdict_from_json(
                ctx,
                r#"{"verdict":{"decision":"transform","transform":{"args":{"n":9007199254740992}}}}"#,
            )
            .unwrap()
        }
    }

    let mut emitter = InterceptionEmitter::new(SpecVersion::Draft, EnforcementMode::Enforce, None);
    emitter.register_at(
        Box::new(BigIntTransform),
        None,
        Some([InterceptionPoint::PreToolCall].into()),
    );
    let mut emit_ctx = AgentContextBuilder::new(SpecVersion::Draft, "agent", "test", "session")
        .pre_tool_call("call", "search", json!({}));
    let blocked = emitter.emit(&mut emit_ctx).await.unwrap_err();
    assert_eq!(
        blocked.record.verdict.reason.as_deref(),
        Some("host_error:context_invalid")
    );
}

#[test]
fn shared_interceptor_response_fixtures() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../conformance/golden/interceptor-response.json"
    ))
    .unwrap();
    for case in fixture["valid"].as_array().unwrap() {
        let parsed =
            InterceptorResponse::from_json(case["input"].as_str().unwrap(), SpecVersion::V0_1)
                .unwrap();
        assert_eq!(
            parsed.to_envelope_value(),
            serde_json::from_str::<Value>(case["normalized"].as_str().unwrap()).unwrap(),
            "{}",
            case["name"]
        );
    }
    for case in fixture["invalid"].as_array().unwrap() {
        let error = ffi_surface::normalize_interceptor_response(
            SPEC_VERSION_0_1,
            case["input"].as_str().unwrap(),
        )
        .unwrap_err();
        assert_eq!(
            error.0,
            fixture["invalid_error"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
    for case in fixture["metadata_bounds"].as_array().unwrap() {
        let mut input = json!({
            "verdict": {"decision": "allow"},
            "extensions": {"provider": {"receipt": {
                "p": "x".repeat(case["padding"].as_u64().unwrap() as usize)
            }}}
        });
        if case["second_provider"].as_bool().unwrap() {
            input["extensions"]["second"] = json!({});
        }
        let bytes = agent_hooks::canonical_json(&input["extensions"]).len();
        assert_eq!(bytes, case["bytes"].as_u64().unwrap() as usize);
        let result = InterceptorResponse::from_json(&input.to_string(), SpecVersion::V0_1);
        assert_eq!(
            result.is_ok(),
            case["valid"].as_bool().unwrap(),
            "{}",
            case["name"]
        );
        if let Err((error, _)) = result {
            assert_eq!(error, HostError::VerdictInvalid);
        }
    }
}

#[test]
fn strict_and_response_gates_agree_on_invalid_bare_verdicts() {
    for input in [
        r#"{"decision":"allow","foo":1}"#,
        r#"{"decision":"allow","decision":"deny"}"#,
        r#"{"decision":"allow","evidence":{"unexpected":true}}"#,
        r#"{"decision":"allow","warnings":[{"unexpected":true}]}"#,
        r#"{"decision":"transform","transform":{"path":"$target","extra":true}}"#,
        r#"{"decision":"#,
    ] {
        assert_eq!(
            ffi_surface::validate_verdict(SPEC_VERSION_0_1, input)
                .unwrap_err()
                .0,
            ffi_surface::normalize_interceptor_response(SPEC_VERSION_0_1, input)
                .unwrap_err()
                .0
        );
    }
}

#[test]
fn parsed_metadata_rejects_unsafe_integers_and_excessive_depth() {
    let value = json!({
        "verdict": {"decision": "allow"},
        "extensions": {"provider": {"receipt": {"n": 9_007_199_254_740_993_u64}}}
    });
    assert_eq!(
        InterceptorResponse::from_wire(&value, SpecVersion::V0_1)
            .unwrap_err()
            .0,
        HostError::VerdictInvalid
    );
    let mut receipt = Value::Null;
    for _ in 0..200 {
        receipt = json!({"nested": receipt});
    }
    let value =
        json!({"verdict": {"decision": "allow"}, "extensions": {"provider": {"receipt": receipt}}});
    assert_eq!(
        InterceptorResponse::from_wire(&value, SpecVersion::V0_1)
            .unwrap_err()
            .0,
        HostError::VerdictInvalid
    );
}

#[test]
fn rejected_member_names_do_not_amplify_error_details() {
    let key = "x".repeat(1_000_000);
    for input in [
        json!({"verdict": {"decision": "allow"}, &key: null}),
        json!({"verdict": {"decision": "allow"}, "extensions": {&key: null}}),
    ] {
        let (_, detail) = InterceptorResponse::from_wire(&input, SpecVersion::V0_1).unwrap_err();
        assert!(detail.len() < 256);
    }
    let input = format!(r#"{{"decision":"allow","{key}":1,"{key}":2}}"#);
    assert!(
        InterceptorResponse::from_json(&input, SpecVersion::V0_1)
            .unwrap_err()
            .1
            .len()
            < 256
    );
}
