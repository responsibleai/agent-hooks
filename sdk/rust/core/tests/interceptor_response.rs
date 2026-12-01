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
        r#"{"verdict":{"decision":"transform","transform":{"path":"$target","value":{}}}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":[]}}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":{},"id":"new"}}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":{},"args":{"x":1}}}}"#,
        r#"{"verdict":{"decision":"allow","warnings":null}}"#,
        r#"{"verdict":{"decision":"allow","warnings":[{"message":null}]}}"#,
        r#"{"verdict":{"decision":"allow","evidence":{"artefact":null}}}"#,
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
