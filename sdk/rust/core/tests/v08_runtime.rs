// Copyright (c) Microsoft. All rights reserved.

#![cfg(feature = "v08")]

use agent_hooks::v08::*;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering::SeqCst},
    Arc, Mutex,
};
use InterceptionPoint::*;

const SECRET: &str = "PRIVATE_PAYLOAD_SENTINEL";
const TS: &str = "2026-01-01T00:00:00Z";
const ALLOW: &str = r#"{"verdict":{"decision":"allow"}}"#;
const ESCALATE: &str = r#"{"verdict":{"decision":"deny","reason":"ask","approval":{"ticket":"PRIVATE_PAYLOAD_SENTINEL"}}}"#;

fn request(point: InterceptionPoint) -> Value {
    let tool = json!({"id":"tc","name":"t","args":{"x":1}});
    let mut v = match point {
        AgentStartup => json!({"agent_init":{"tools_registered":[]}}),
        Input => json!({"input":{"role":"user","content": SECRET}}),
        PreModelCall => json!({"model":{"id":"m"},"messages":[{"role":"user","content":SECRET}]}),
        PostModelCall => {
            json!({"model":{"id":"m"},"response":{"content":SECRET,"tool_calls":[],"finish_reason":"stop"}})
        }
        PreToolCall => json!({"tool_call":tool}),
        PostToolCall => json!({"tool_call":tool,"tool_result":{"value":SECRET,"is_error":false}}),
        Output => json!({"output":{"content":SECRET}}),
        AgentShutdown => json!({"summary":{"reason":"completed"}}),
    };
    v["spec"] = SPEC_VERSION.into();
    v["interception_point"] = point.as_str().into();
    v["timestamp"] = TS.into();
    v["extensions"] = json!({"example":{"hidden":SECRET}});
    v
}

fn options(name: &str) -> BindingOptions {
    BindingOptions {
        name: Some(name.into()),
        ..Default::default()
    }
}

fn failure_options(name: &str, posture: OnError) -> BindingOptions {
    BindingOptions {
        on_error: Some(posture),
        ..options(name)
    }
}

fn response(v: Value) -> String {
    json!({"verdict":v}).to_string()
}

fn bind(
    builder: HookEmitterBuilder,
    point: InterceptionPoint,
    raw: impl Into<String>,
) -> HookEmitterBuilder {
    let raw = raw.into();
    builder.on_raw(point, Default::default(), move |_| {
        std::future::ready(raw.clone())
    })
}

fn assert_record(record: &InterceptionRecord) -> Value {
    let text = serde_json::to_string(record).unwrap();
    assert!(!text.contains(SECRET), "audit leaked a payload: {text}");
    InterceptionRecord::validate_wire(&text)
        .unwrap_or_else(|e| panic!("invalid audit record {text}: {e:?}"));
    serde_json::from_str(&text).unwrap()
}

fn checked<R>(r: EmitResult<R>) -> EmitResult<R> {
    assert_record(&r.record);
    r
}

async fn run(b: HookEmitterBuilder, p: InterceptionPoint) -> RawEmitResult {
    checked(b.build().unwrap().emit_raw(&request(p).to_string()).await)
}

fn reason<R>(r: &EmitResult<R>, expected: &str) {
    assert_eq!(r.verdict.decision, Decision::Deny);
    assert_eq!(r.verdict.reason.as_deref(), Some(expected));
}

#[test]
fn identity_binds_only_the_required_projection() {
    let expected = "sha256:c8f168c6e7cb70ad8c7ca8fb172d066d7b37a1292660dfa9e16e33afaba0c041";
    let mut v = request(PreToolCall);
    assert_eq!(
        compute_context_identity(PreToolCall, &v.to_string()).unwrap(),
        expected
    );
    v["sequence"] = 91.into();
    v["agent"] = json!({"framework":"legacy"});
    v["target"] = "ignored".into();
    v["session"] = json!({"id":"s"});
    v["trace"] = json!({"trace_id":"ignored"});
    v["tool_call"]["content_hash"] = format!("sha256:{}", "0".repeat(64)).into();
    v["extensions"]["host"] = "BIG".into();
    let raw = v.to_string().replace("\"BIG\"", "18446744073709551616");
    assert_eq!(
        compute_context_identity(PreToolCall, &raw).unwrap(),
        expected
    );
    assert_ne!(
        compute_context_identity(
            PreToolCall,
            &raw.replace(TS, "2026-01-01T00:00:00.000+00:00")
        )
        .unwrap(),
        expected
    );
    assert!(compute_context_identity(Input, &raw).is_err());
    assert_eq!(JcsSha256IdentityProvider.provider_name(), "jcs-sha256");
}

#[tokio::test]
async fn projected_bigints_and_nonrepresentable_floats_fail_before_dispatch() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let emitter = HookEmitter::builder()
        .on_raw(None, Default::default(), move |_| {
            seen.fetch_add(1, SeqCst);
            std::future::ready(ALLOW)
        })
        .build()
        .unwrap();
    let mut v = request(PostModelCall);
    v["response"]["tool_calls"] = json!([{"id":"tc","name":"t","args":{"amount":"BIG"}}]);
    for token in [
        "9007199254740992",
        "18446744073709551616",
        "-18446744073709551616",
        "1e400",
        "1e-400",
    ] {
        let r = checked(
            emitter
                .emit_raw(&v.to_string().replace("\"BIG\"", token))
                .await,
        );
        reason(&r, "host_error:context_invalid");
        assert_eq!(
            r.record.interception_point,
            OpenInterceptionPoint::PostModelCall
        );
        assert_eq!(
            (r.record.input_identity, r.record.enforced_identity),
            (None, None)
        );
    }
    assert_eq!(calls.load(SeqCst), 0);
}

struct Provider {
    name: &'static str,
    fail_on: usize,
    calls: AtomicUsize,
}
impl IdentityProvider for Provider {
    fn provider_name(&self) -> &str {
        self.name
    }
    fn compute(&self, _: InterceptionPoint, _: &Json) -> Result<String, WireError> {
        if self.calls.fetch_add(1, SeqCst) == self.fail_on {
            return Err(WireError::new(SECRET));
        }
        Ok("opaque".into())
    }
}
fn provider(n: usize) -> Provider {
    Provider {
        name: "custom-1",
        fail_on: n,
        calls: AtomicUsize::new(0),
    }
}

#[tokio::test]
async fn custom_and_unbound_identities_fail_closed_at_the_right_stage() {
    for (n, decision, expected_input, expected_enforced) in [
        (0, Decision::Deny, None, None),
        (1, Decision::Deny, Some("opaque"), None),
        (2, Decision::Allow, Some("opaque"), Some("opaque")),
    ] {
        let r = run(
            bind(
                HookEmitter::builder().with_identity_provider(provider(n)),
                Input,
                ALLOW,
            ),
            Input,
        )
        .await;
        assert_eq!(r.verdict.decision, decision);
        assert_eq!(r.record.input_identity.as_deref(), expected_input);
        assert_eq!(r.record.enforced_identity.as_deref(), expected_enforced);
        assert_eq!(r.record.identity_provider.as_deref(), Some("custom-1"));
        if !r.proceeds {
            reason(&r, "host_error:context_invalid");
            assert_eq!(r.record.decided_by, Some(None));
        }
    }
    let r = run(
        bind(
            HookEmitter::builder().with_identity_provider(provider(1)),
            Input,
            response(json!({"decision":"deny","reason":"ordinary"})),
        ),
        Input,
    )
    .await;
    reason(&r, "ordinary");
    assert!(r.record.enforced_identity.is_none());
    let r = run(
        bind(
            HookEmitter::builder()
                .without_identity_provider()
                .with_approval_handler(|r| async move {
                    assert_eq!(r.context_identity, None);
                    Ok(r.approve())
                }),
            Input,
            ESCALATE,
        ),
        Input,
    )
    .await;
    assert!(r.proceeds);
    assert_eq!(
        (
            r.record.identity_provider,
            r.record.input_identity,
            r.record.enforced_identity
        ),
        (None, None, None)
    );
    for name in ["jcs-sha256", "jcs-other", "Bad", "x.y", ""] {
        assert!(HookEmitter::builder()
            .with_identity_provider(Provider {
                name,
                ..provider(0)
            })
            .build()
            .is_err());
    }
}

struct EveryHook;
macro_rules! check_points {
    ($(($hook:ident,$method:ident,$on:ident,$add:ident,$req:ident,$res:ident)),+) => {
        $(#[async_trait::async_trait]
        impl $hook for EveryHook {
            type Error = std::io::Error;
            async fn $method(&self,_:$req)->Result<$res,Self::Error>{Ok($res::allow())}
        })+
        #[tokio::test]
        async fn all_points_dispatch_via_typed_closures_explicit_hooks_interceptor_and_raw() {
            let builder = HookEmitter::builder().add_interceptor(options("all"),EveryHook)
                $(.$on(options("closure"), |_| async { $res::allow() })
                  .$add(options("single"),EveryHook))+
                .on_raw(None, options("raw"), |c| async move {
                    assert_eq!(c.request.to_value().unwrap()["interception_point"],c.point.as_str());
                    ALLOW
                });
            let emitter = builder.build().unwrap();
            $(let req: $req = serde_json::from_value(request($req::POINT)).unwrap();
                let r = checked(emitter.emit(req).await);
                assert!(r.proceeds); assert_eq!(r.record.interceptors_registered,4);
                assert_eq!(r.record.verdicts.unwrap().iter().map(|s|s.name.as_deref().unwrap()).collect::<Vec<_>>(),["all","closure","single","raw"]);)+
        }
    }
}
check_points!(
    (
        AgentStartupHook,
        agent_startup,
        on_agent_startup,
        add_agent_startup_hook,
        AgentStartupRequest,
        AgentStartupHookResponse
    ),
    (
        InputHook,
        input,
        on_input,
        add_input_hook,
        InputRequest,
        InputHookResponse
    ),
    (
        PreModelCallHook,
        pre_model_call,
        on_pre_model_call,
        add_pre_model_call_hook,
        PreModelCallRequest,
        PreModelHookResponse
    ),
    (
        PostModelCallHook,
        post_model_call,
        on_post_model_call,
        add_post_model_call_hook,
        PostModelCallRequest,
        PostModelHookResponse
    ),
    (
        PreToolCallHook,
        pre_tool_call,
        on_pre_tool_call,
        add_pre_tool_call_hook,
        PreToolCallRequest,
        PreToolHookResponse
    ),
    (
        PostToolCallHook,
        post_tool_call,
        on_post_tool_call,
        add_post_tool_call_hook,
        PostToolCallRequest,
        PostToolHookResponse
    ),
    (
        OutputHook,
        output,
        on_output,
        add_output_hook,
        OutputRequest,
        OutputHookResponse
    ),
    (
        AgentShutdownHook,
        agent_shutdown,
        on_agent_shutdown,
        add_agent_shutdown_hook,
        AgentShutdownRequest,
        AgentShutdownHookResponse
    )
);

#[tokio::test]
async fn all_six_targets_replace_whole_members_preserving_unknowns_and_nulls() {
    for (p, member, path, replacement) in [
        (
            Input,
            "input",
            "/input",
            json!({"content":SECRET,"role":"user","future":"new"}),
        ),
        (
            PreModelCall,
            "messages",
            "/messages",
            json!([{"content":SECRET,"role":"user","future":"new"}]),
        ),
        (
            PostModelCall,
            "response",
            "/response",
            json!({"content":SECRET,"finish_reason":"stop","tool_calls":[],"future":"new"}),
        ),
        (
            PreToolCall,
            "args",
            "/tool_call/args",
            json!({"future":"new","private":SECRET}),
        ),
        (PostToolCall, "value", "/tool_result/value", Value::Null),
        (
            Output,
            "output",
            "/output",
            json!({"content":SECRET,"future":"new"}),
        ),
    ] {
        let mut original = request(p);
        if original.pointer(path).unwrap().is_object() {
            original.pointer_mut(path).unwrap()["obsolete"] = true.into();
        }
        let emitter = bind(
            HookEmitter::builder(),
            p,
            response(json!({"decision":"transform","transform":{member:replacement}})),
        )
        .build()
        .unwrap();
        let r = checked(emitter.emit_raw(&original.to_string()).await);
        assert!(r.proceeds);
        assert_eq!(r.record.verdict.decision, Decision::Transform);
        let mut expected = original.clone();
        *expected.pointer_mut(path).unwrap() = replacement;
        assert_eq!(r.request.to_value().unwrap(), expected);
        assert!(assert_record(&r.record)["verdict"]
            .get("transform")
            .is_none());
        assert_eq!(r.record.decided_by, Some(Some(0)));
    }
}

#[tokio::test]
async fn sequential_transforms_fold_only_in_enforce_and_cannot_mutate_the_caller() {
    for mode in [Mode::Enforce, Mode::EvaluateOnly] {
        let enforce = mode == Mode::Enforce;
        let emitter = HookEmitter::builder()
            .with_enforcement_mode(mode)
            .on_pre_tool_call(Default::default(), |mut r| async move {
                r.tool_call
                    .args
                    .as_map_mut()
                    .insert("x".into(), 5_i64.into());
                PreToolHookResponse::transform_args(r.tool_call.args)
            })
            .on_pre_tool_call(Default::default(), move |mut r| async move {
                assert_eq!(
                    r.tool_call.args.as_map()["x"].to_value().unwrap(),
                    if enforce { 5 } else { 1 }
                );
                r.tool_call
                    .args
                    .as_map_mut()
                    .insert("x".into(), 9_i64.into());
                PreToolHookResponse::transform_args(r.tool_call.args)
            })
            .build()
            .unwrap();
        let original: PreToolCallRequest = serde_json::from_value(request(PreToolCall)).unwrap();
        let r = checked(emitter.emit(original.clone()).await);
        assert!(r.proceeds);
        assert_eq!(r.verdict.decision, Decision::Transform);
        assert_eq!(
            r.request.tool_call.args.as_map()["x"].to_value().unwrap(),
            if enforce { 9 } else { 1 }
        );
        assert_eq!(original.tool_call.args.as_map()["x"].as_raw_str(), "1");
        assert_eq!(
            r.record.input_identity == r.record.enforced_identity,
            !enforce
        );
        assert_eq!(r.record.decided_by, Some(Some(1)));
    }
}

#[tokio::test]
async fn identity_domain_failure_in_a_transform_is_postfold_not_a_gate_failure() {
    let b = bind(
        HookEmitter::builder(),
        PreToolCall,
        r#"{"verdict":{"decision":"transform","transform":{"args":{"x":18446744073709551616}}}}"#,
    );
    let r = run(b, PreToolCall).await;
    reason(&r, "host_error:context_invalid");
    assert!(r.record.input_identity.is_some());
    assert!(r.record.enforced_identity.is_none());
    assert_eq!(r.record.decided_by, Some(None));
    assert_eq!(r.record.verdicts.unwrap()[0].decision, Decision::Transform);
    assert!(r.request.as_raw_str().contains("18446744073709551616"));
}

#[tokio::test]
async fn postfold_identity_failure_keeps_continuation_warnings_but_drops_permit_labels() {
    let b = HookEmitter::builder()
        .with_identity_provider(provider(1))
        .with_on_control_failure(|_| Ok(()))
        .on_raw(
            PreToolCall,
            failure_options("flaky", OnError::Continue),
            |_| async { RawHookOutcome::Failed },
        );
    let transform = response(json!({
        "decision":"transform", "transform":{"args":{"x":2}},
        "result_labels":["transformed"], "warnings":[{"message":"from transform"}]
    }));
    let r = run(bind(b, PreToolCall, transform), PreToolCall).await;
    reason(&r, "host_error:context_invalid");
    assert!(!r.proceeds);
    assert_eq!(r.request.to_value().unwrap()["tool_call"]["args"]["x"], 2);
    assert_eq!(r.record.input_identity.as_deref(), Some("opaque"));
    assert!(r.record.enforced_identity.is_none());
    assert_eq!(r.record.decided_by, Some(None));
    let expected = json!([
        {"reason":"host_warning:control_failed","message":"flaky: host_error:interceptor_failed; host continued"},
        {"message":"from transform"}
    ]);
    assert_eq!(serde_json::to_value(&r.verdict.warnings).unwrap(), expected);
    assert_eq!(r.verdict.raw.to_value().unwrap()["warnings"], expected);
    assert_eq!(assert_record(&r.record)["verdict"]["warnings"], expected);
    assert!(r.verdict.result_labels.is_empty());
    assert!(r
        .verdict
        .raw
        .to_value()
        .unwrap()
        .get("result_labels")
        .is_none());
    assert!(r.record.verdict.result_labels.is_none());
}

#[tokio::test]
async fn gate_rejects_malformed_raw_reserved_reasons_forbidden_decisions_and_wrong_shapes() {
    for (p, s) in [
        (
            AgentStartup,
            response(json!({"decision":"transform","transform":{"input":{}}})),
        ),
        (
            AgentShutdown,
            response(json!({"decision":"transform","transform":{"args":{}}})),
        ),
        (Input, response(json!({"decision":"escalate"}))),
        (
            Input,
            response(json!({"decision":"deny","reason":"host_error:spoof"})),
        ),
        (
            Input,
            response(json!({"decision":"allow","warnings":[{"reason":"host_warning:spoof"}]})),
        ),
        (
            Input,
            response(json!({"decision":"allow","warnings":[{"reason":"host_error:spoof"}]})),
        ),
        (
            Input,
            response(json!({"decision":"transform","transform":{"args":{}}})),
        ),
        (
            Input,
            r#"{"verdict":{"decision":"allow"},"extensions":{"ns":{"x":1,"\u0078":2}}}"#.into(),
        ),
        (
            Input,
            r#"{"verdict":{"decision":"allow"},"x":1e-999}"#.into(),
        ),
        (
            Input,
            r#"{"verdict":{"decision":"allow"},"extensions":{"ns":18446744073709551616}}"#.into(),
        ),
        (
            Input,
            format!(
                "{{\"verdict\":{{\"decision\":\"allow\"}},\"x\":{}0{}}}",
                "[".repeat(127),
                "]".repeat(127)
            ),
        ),
        (Input, "{".into()),
    ] {
        let r = run(bind(HookEmitter::builder(), p, s), p).await;
        reason(&r, "host_error:verdict_invalid");
        assert_eq!(r.record.decided_by, Some(Some(0)));
    }
}

#[tokio::test]
async fn host_warning_prefix_is_allowed_on_interceptor_and_resolver_verdict_reasons() {
    let raw = response(json!({"decision":"deny","reason":"host_warning:custom"}));
    let direct = run(bind(HookEmitter::builder(), Input, raw), Input).await;
    reason(&direct, "host_warning:custom");
    let resolver = HookEmitter::builder()
        .with_approval_handler(|r| async move { Ok(r.reject("host_warning:custom")) });
    let resolved = run(bind(resolver, Input, ESCALATE), Input).await;
    reason(&resolved, "host_warning:custom");
    assert_eq!(resolved.record.resolved_by, Some(ResolvedBy::Rejection));
    assert_eq!(resolved.record.decided_by, Some(Some(0)));
}

#[tokio::test]
async fn evidence_and_extensions_use_independent_inclusive_canonical_byte_caps() {
    for (key, cap) in [("evidence", 10240), ("extensions", 65536)] {
        for extra in [0, 1] {
            let overhead = r#"{"ns":""}"#.len();
            let data = json!({"ns":"x".repeat(cap-overhead+extra)});
            let mut s = json!({"verdict":{"decision":"allow"}});
            if key == "evidence" {
                s["verdict"][key] = data;
            } else {
                s[key] = data;
            }
            let r = run(
                bind(
                    HookEmitter::builder()
                        .with_composition_profile(CompositionProfile::SequentialRunAll),
                    Input,
                    serde_json::to_string_pretty(&s).unwrap(),
                ),
                Input,
            )
            .await;
            if extra == 0 {
                assert!(r.proceeds);
                assert!(assert_record(&r.record).get("extensions").is_none());
                if key == "evidence" {
                    assert!(r.verdict.evidence.is_some());
                    assert!(r.record.verdict.evidence.unwrap().additional.is_empty());
                }
            } else {
                reason(&r, "host_error:verdict_invalid");
            }
        }
    }
}

#[tokio::test]
async fn unions_and_payload_free_record_are_separate_from_the_in_process_winner() {
    let long = "界".repeat(90);
    let first = json!({"decision":"allow","warnings":[{"reason":"w","message":long,"future":SECRET}],"result_labels":["a","z"]});
    let winner = json!({"decision":"transform","transform":{"args":{"secret":SECRET}},"message":long,
        "warnings":[{"reason":"w","message":long,"ignored":1},{"reason":"w","message":"short"}],
        "result_labels":["z","b"],"evidence":{"artefact":"urn:proof","verification_pointers":{"p":"urn:ref"},"future":SECRET},"future":SECRET});
    let mut v = request(PreToolCall);
    v["trace"] = json!({"trace_id":"abc","span_id":"def","unknown":SECRET});
    let emitter = bind(
        bind(HookEmitter::builder(), PreToolCall, response(first)),
        PreToolCall,
        response(winner),
    )
    .build()
    .unwrap();
    let r = checked(emitter.emit_raw(&v.to_string()).await);
    assert!(r.proceeds);
    assert_eq!(r.verdict.message, Some(long.clone()));
    assert!(r.verdict.raw.as_raw_str().contains(SECRET));
    assert_eq!(r.verdict.warnings.len(), 2);
    assert_eq!(r.verdict.warnings[0].message, Some(long));
    assert_eq!(r.verdict.result_labels, ["a", "z", "b"]);
    let record = assert_record(&r.record);
    assert_eq!(record["trace"], json!({"trace_id":"abc","span_id":"def"}));
    assert_eq!(
        record["verdict"]["evidence"],
        json!({"artefact":"urn:proof","verification_pointers":{"p":"urn:ref"}})
    );
    let truncated = format!("{}…", "界".repeat(84));
    assert!(truncated.len() <= 256);
    assert_eq!(record["verdict"]["message"], truncated);
    assert_eq!(record["verdict"]["warnings"][0]["message"], truncated);
}

#[tokio::test]
async fn zero_bindings_are_point_local_and_fail_closed_even_when_only_evaluating() {
    for mode in [Mode::Enforce, Mode::EvaluateOnly] {
        let b = bind(
            HookEmitter::builder()
                .with_enforcement_mode(mode.clone())
                .with_composition_profile(CompositionProfile::SequentialRunAll),
            Output,
            ALLOW,
        );
        let r = run(b, Input).await;
        reason(&r, "host_error:no_interceptor");
        assert_eq!(r.proceeds, mode == Mode::EvaluateOnly);
        assert_eq!(r.record.input_identity, r.record.enforced_identity);
        assert_eq!(r.record.interceptors_registered, 0);
        assert_eq!(r.record.verdicts, Some(vec![]));
    }
}

#[tokio::test]
async fn first_deny_preserves_lone_allow_evidence_without_naming_a_winner() {
    let projected = json!({
        "artefact": "urn:proof",
        "verification_pointers": {"p": "urn:ref"},
    });
    let mut evidence = projected.clone();
    evidence["future"] = SECRET.into();
    let builder =
        HookEmitter::builder().with_composition_profile(CompositionProfile::SequentialFirstDeny);
    let r = run(
        bind(
            builder,
            Input,
            response(json!({"decision": "allow", "evidence": evidence})),
        ),
        Input,
    )
    .await;

    assert!(r.proceeds);
    assert_eq!(r.verdict.decision, Decision::Allow);
    assert_eq!(serde_json::to_value(&r.verdict.evidence).unwrap(), evidence);
    assert_eq!(r.verdict.raw.to_value().unwrap()["evidence"], evidence);
    let record = assert_record(&r.record);
    assert_eq!(record["verdict"]["evidence"], projected);
    assert_eq!(record.get("decided_by"), Some(&Value::Null));
}

#[tokio::test]
async fn first_deny_multiple_allows_keep_label_union_without_choosing_evidence() {
    let mut builder =
        HookEmitter::builder().with_composition_profile(CompositionProfile::SequentialFirstDeny);
    for (label, artefact) in [("first", "urn:first"), ("second", "urn:second")] {
        builder = bind(
            builder,
            Input,
            response(json!({
                "decision": "allow",
                "result_labels": [label],
                "evidence": {"artefact": artefact},
            })),
        );
    }

    let r = run(builder, Input).await;
    assert!(r.proceeds);
    assert_eq!(r.verdict.decision, Decision::Allow);
    assert_eq!(r.verdict.result_labels, ["first", "second"]);
    assert!(r.verdict.evidence.is_none());
    assert!(r.record.verdict.evidence.is_none());
    assert_eq!(r.record.decided_by, Some(None));
}

#[tokio::test]
async fn first_deny_short_circuits_but_run_all_collects_warnings_and_decisive_slot() {
    for profile in [
        CompositionProfile::SequentialFirstDeny,
        CompositionProfile::SequentialRunAll,
    ] {
        let first = profile == CompositionProfile::SequentialFirstDeny;
        let mut b = HookEmitter::builder().with_composition_profile(profile);
        for s in [
            json!({"decision":"allow","result_labels":["do-not-persist"]}),
            json!({"decision":"deny","reason":"blocked"}),
            json!({"decision":"allow","warnings":[{"message":"late"}]}),
        ] {
            b = bind(b, Input, response(s));
        }
        let r = run(b, Input).await;
        reason(&r, "blocked");
        assert_eq!(r.record.decided_by, Some(Some(1)));
        assert_eq!(r.record.verdicts.unwrap().len(), if first { 2 } else { 3 });
        assert_eq!(r.record.fold_truncated.unwrap_or(false), first);
        assert!(r.verdict.result_labels.is_empty());
        assert_eq!(r.verdict.warnings.is_empty(), first);
    }
}

#[tokio::test]
async fn run_all_gates_bad_transforms_in_their_own_slots() {
    let b = bind(
        bind(
            HookEmitter::builder().with_composition_profile(CompositionProfile::SequentialRunAll),
            Output,
            response(json!({"decision":"transform","transform":{"output":{"private":SECRET}}})),
        ),
        Output,
        ALLOW,
    );
    let r = run(b, Output).await;
    reason(&r, "host_error:verdict_invalid");
    let slots = r.record.verdicts.unwrap();
    assert_eq!(
        (slots[0].decision.clone(), slots[1].decision.clone()),
        (Decision::Deny, Decision::Allow)
    );
    assert_eq!(r.record.decided_by, Some(Some(0)));
}

#[tokio::test]
async fn parallel_bindings_yield_concurrently_and_see_isolated_original_snapshots() {
    let started = Arc::new(AtomicUsize::new(0));
    let mut b =
        HookEmitter::builder().with_composition_profile(CompositionProfile::ParallelStrictest);
    for i in 0..2 {
        let count = started.clone();
        b = b.on_pre_tool_call(
            options(if i == 0 { "write" } else { "read" }),
            move |mut r| {
                let count = count.clone();
                async move {
                    count.fetch_add(1, SeqCst);
                    tokio::task::yield_now().await;
                    assert_eq!(count.load(SeqCst), 2);
                    assert_eq!(r.tool_call.args.as_map()["x"].as_raw_str(), "1");
                    r.tool_call
                        .args
                        .as_map_mut()
                        .insert("x".into(), Json::from(20 + i as i64));
                    if i == 0 {
                        PreToolHookResponse::transform_args(r.tool_call.args)
                    } else {
                        PreToolHookResponse::allow()
                    }
                }
            },
        );
    }
    let r = run(b, PreToolCall).await;
    assert!(r.proceeds);
    assert_eq!(r.request.to_value().unwrap()["tool_call"]["args"]["x"], 20);
    assert_eq!(r.record.decided_by, Some(Some(0)));
}

#[tokio::test]
async fn parallel_strictest_conflicts_regardless_of_replacement_equality() {
    for (identical, policy) in [
        (true, ConflictResolution::Deny),
        (true, ConflictResolution::Approval),
        (false, ConflictResolution::Deny),
        (false, ConflictResolution::Approval),
    ] {
        let mut b = HookEmitter::builder()
            .with_composition_profile(CompositionProfile::ParallelStrictest)
            .with_conflict_resolution(policy.clone())
            .with_approval_handler(|r| async move {
                assert_eq!(
                    r.verdict.additional["reason"].to_value()?,
                    "host_error:transform_conflict"
                );
                assert!(r.verdict.additional.contains_key("approval"));
                Ok(r.approve())
            });
        for (i, args) in [
            json!({"x":2,"content":SECRET}),
            json!({"content":SECRET,"x":if identical {2} else {3}}),
        ]
        .into_iter()
        .enumerate()
        {
            b = bind(
                b,
                PreToolCall,
                response(
                    json!({"decision":"transform","transform":{"args":args},"reason":i.to_string(),
                "warnings":[{"reason":"note"}],"result_labels":[i.to_string()]}),
                ),
            );
        }
        let r = run(b, PreToolCall).await;
        let x = &r.request.to_value().unwrap()["tool_call"]["args"]["x"];
        assert_eq!(r.verdict.warnings.len(), 1);
        assert_eq!(r.record.verdicts.unwrap().len(), 2);
        assert_eq!(x, 1);
        assert_eq!(r.record.decided_by, Some(None));
        if policy == ConflictResolution::Approval {
            assert!(r.proceeds);
            assert_eq!(r.record.resolved_by, Some(ResolvedBy::Approval));
            assert_eq!(r.verdict.result_labels, ["0", "1"]);
        } else {
            assert_eq!(
                r.verdict.reason.as_deref(),
                Some("host_error:transform_conflict")
            );
            assert!(!r.verdict.is_liftable);
            assert_eq!(r.record.resolved_by, None);
            assert!(!r.proceeds);
        }
    }
}

#[tokio::test]
async fn parallel_cancelled_slots_are_non_continuable_denies_not_automatic_winners() {
    for (profile, first, expected, winner) in [
        (
            CompositionProfile::ParallelStrictest,
            r#"{"verdict":{"decision":"deny","reason":"blocked"}}"#,
            "blocked",
            Some(0),
        ),
        (
            CompositionProfile::ParallelUnanimous,
            ALLOW,
            "host_error:composition_disagreement",
            None,
        ),
    ] {
        let b = HookEmitter::builder()
            .with_composition_profile(profile)
            .with_on_control_failure(|_| Ok(()));
        let b = bind(b, Input, first).on_raw(
            Input,
            failure_options("cancelled", OnError::Continue),
            |_| async { RawHookOutcome::Cancelled },
        );
        let r = run(b, Input).await;
        reason(&r, expected);
        assert!(!r.proceeds);
        assert_eq!(r.record.decided_by, Some(winner));
        let slot = &r.record.verdicts.as_ref().unwrap()[1];
        assert_eq!(slot.decision, Decision::Deny);
        assert_eq!(
            slot.reason.as_deref(),
            Some("host_error:interceptor_failed")
        );
        assert!(slot.substituted_for.is_none());
    }
}

#[tokio::test]
async fn parallel_unanimous_requires_every_allow_and_arbitrates_on_original_context() {
    for (second, policy) in [
        (ALLOW, ConflictResolution::Deny),
        (ESCALATE, ConflictResolution::Deny),
        (ESCALATE, ConflictResolution::Approval),
    ] {
        let b = HookEmitter::builder()
            .with_composition_profile(CompositionProfile::ParallelUnanimous)
            .with_conflict_resolution(policy.clone())
            .with_approval_handler(|r| async move { Ok(r.approve()) });
        let r = run(bind(bind(b, Input, ALLOW), Input, second), Input).await;
        if second != ALLOW && policy == ConflictResolution::Deny {
            reason(&r, "host_error:composition_disagreement");
        } else {
            assert!(r.proceeds);
        }
        assert_eq!(
            r.record.resolved_by.is_some(),
            second != ALLOW && policy == ConflictResolution::Approval
        );
        assert_eq!(r.record.composition.on_disagreement, Some(policy));
        assert!(r.record.composition.on_transform_conflict.is_none());
    }
}

struct Approver;
#[async_trait::async_trait]
impl ApprovalResolver for Approver {
    type Error = std::io::Error;
    async fn resolve(&self, r: ApprovalRequest) -> Result<ApprovalResolution, Self::Error> {
        Ok(r.approve())
    }
}

#[tokio::test]
async fn liftable_deny_requires_a_resolver_and_is_never_consulted_in_evaluate_only() {
    for (resolver, mode) in [
        (false, Mode::Enforce),
        (true, Mode::EvaluateOnly),
        (true, Mode::Enforce),
    ] {
        let mut b = HookEmitter::builder().with_enforcement_mode(mode.clone());
        if resolver {
            b = b.with_approval_resolver(Approver);
        }
        let r = run(bind(b, Input, ESCALATE), Input).await;
        if resolver && mode == Mode::Enforce {
            assert!(r.proceeds);
            assert_eq!(r.record.resolved_by, Some(ResolvedBy::Approval));
            assert_eq!(r.record.decided_by, Some(Some(0)));
        } else {
            reason(&r, "ask");
            assert!(r.verdict.is_liftable);
            assert!(r.record.resolved_by.is_none());
            assert_eq!(r.proceeds, mode == Mode::EvaluateOnly);
            assert_eq!(assert_record(&r.record)["verdict"]["approval"], json!({}));
        }
    }
}

#[tokio::test]
async fn shutdown_preserves_liftable_denies_without_consulting_or_continuing() {
    for posture in [OnError::Deny, OnError::Continue] {
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let b = HookEmitter::builder()
            .with_on_control_failure(|_| Ok(()))
            .with_approval_handler(move |r| {
                count.fetch_add(1, SeqCst);
                std::future::ready(Ok(r.approve()))
            });
        let r = run(
            b.on_raw(
                AgentShutdown,
                failure_options("shutdown", posture),
                |_| async { ESCALATE },
            ),
            AgentShutdown,
        )
        .await;
        assert_eq!(calls.load(SeqCst), 0);
        reason(&r, "ask");
        assert!(r.verdict.is_liftable);
        assert_eq!(
            r.verdict.raw.to_value().unwrap()["approval"]["ticket"],
            SECRET
        );
        assert!(!r.proceeds);
        assert_eq!(assert_record(&r.record)["verdict"]["approval"], json!({}));
        assert_eq!(r.record.decided_by, Some(Some(0)));
        assert_eq!(r.record.resolved_by, None);
        assert!(r.record.verdicts.unwrap()[0].substituted_for.is_none());
    }
}

#[tokio::test]
async fn reject_unresolved_error_and_panic_are_fail_closed_even_with_continue() {
    for (case, expected) in [
        (0, "rejected"),
        (1, "host_error:approval_unresolved"),
        (2, "host_error:approval_resolver_failed"),
        (3, "host_error:approval_resolver_failed"),
    ] {
        let b = HookEmitter::builder()
            .with_on_control_failure(|_| Ok(()))
            .with_approval_handler(move |r| async move {
                match case {
                    0 => Ok(r.reject("rejected")),
                    1 => Ok(r.unresolved()),
                    2 => Err(WireError::new("failure")),
                    _ => panic!("{SECRET}"),
                }
            });
        let r = run(
            b.on_raw(
                PreToolCall,
                failure_options("approval", OnError::Continue),
                |_| async { ESCALATE },
            ),
            PreToolCall,
        )
        .await;
        reason(&r, expected);
        assert_eq!(r.record.resolved_by, Some(ResolvedBy::Rejection));
        assert_eq!(
            r.record.decided_by,
            Some(if case == 0 { Some(0) } else { None })
        );
        assert!(r.record.verdicts.unwrap()[0].substituted_for.is_none());
    }
}

#[tokio::test]
async fn raw_resolutions_check_echo_before_shape_and_shape_before_verdict() {
    for (resolution, expected) in [
        (
            json!({"outcome":"bad"}),
            "host_error:approval_identity_mismatch",
        ),
        (
            json!({"outcome":"bad","context_identity":"wrong"}),
            "host_error:approval_identity_mismatch",
        ),
        (
            json!({"outcome":"bad","context_identity":null}),
            "host_error:approval_resolver_failed",
        ),
        (
            json!({"outcome":"unresolved","context_identity":null,"verdict":{}}),
            "host_error:approval_resolver_failed",
        ),
        (
            json!({"outcome":"approve","context_identity":null,"verdict":{"decision":"deny"}}),
            "host_error:verdict_invalid",
        ),
        (
            json!({"outcome":"approve","context_identity":null,"verdict":{"decision":"future"}}),
            "host_error:verdict_invalid",
        ),
        (
            json!({"outcome":"approve","context_identity":null,"verdict":{"decision":"transform","transform":{"args":{}}}}),
            "host_error:verdict_invalid",
        ),
        (
            json!({"outcome":"reject","context_identity":null,"verdict":{"decision":"allow"}}),
            "host_error:verdict_invalid",
        ),
        (
            json!({"outcome":"approve","context_identity":null,"verdict":{"decision":"allow","warnings":[{"reason":"host_warning:spoof"}]}}),
            "host_error:verdict_invalid",
        ),
        (
            json!({"outcome":"approve","context_identity":null,"verdict":{"decision":"allow","evidence":{"x":"x".repeat(10240)}}}),
            "host_error:verdict_invalid",
        ),
    ] {
        let b = HookEmitter::builder()
            .without_identity_provider()
            .with_raw_approval_resolver(move |_: Json| {
                std::future::ready(Json::from_value(&resolution))
            });
        let r = run(bind(b, Input, ESCALATE), Input).await;
        reason(&r, expected);
        assert_eq!(r.record.resolved_by, Some(ResolvedBy::Rejection));
    }
}

#[tokio::test]
async fn stop_skips_remaining_controls_resume_consults_each_escalation() {
    for policy in [OnApproval::Stop, OnApproval::Resume] {
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let mut b = HookEmitter::builder()
            .with_on_approval(policy.clone())
            .with_approval_handler(move |r| {
                count.fetch_add(1, SeqCst);
                std::future::ready(Ok(r.approve()))
            });
        for s in [
            ESCALATE,
            ESCALATE,
            r#"{"verdict":{"decision":"transform","transform":{"args":{"x":4}}}}"#,
        ] {
            b = bind(b, PreToolCall, s);
        }
        let r = run(b, PreToolCall).await;
        assert!(r.proceeds);
        assert_eq!(r.record.resolved_by, Some(ResolvedBy::Approval));
        let stop = policy == OnApproval::Stop;
        assert_eq!(r.record.fold_truncated, Some(stop));
        assert_eq!(calls.load(SeqCst), if stop { 1 } else { 2 });
        assert_eq!(r.record.decided_by, Some(Some(if stop { 0 } else { 2 })));
        assert_eq!(r.record.verdicts.unwrap().len(), if stop { 1 } else { 3 });
    }
}

#[tokio::test]
async fn resumed_first_deny_without_a_transform_returns_allow_with_unions_and_no_winner() {
    let b = HookEmitter::builder()
        .with_on_approval(OnApproval::Resume)
        .with_approval_handler(|r| async move {
            Ok(r.approve_with(AllowVerdict {
                reason: Some("approved".into()),
                result_labels: Some(vec!["resolver".into()]),
                ..Default::default()
            }))
        });
    let last = response(
        json!({"decision":"allow","result_labels":["last"],"warnings":[{"message":"last ran"}]}),
    );
    let r = run(bind(bind(b, Input, ESCALATE), Input, last), Input).await;
    assert!(r.proceeds);
    assert_eq!(r.verdict.decision, Decision::Allow);
    assert!(r.verdict.reason.is_none());
    assert_eq!(r.verdict.result_labels, ["resolver", "last"]);
    assert_eq!(r.verdict.warnings[0].message.as_deref(), Some("last ran"));
    assert_eq!(r.record.fold_truncated, Some(false));
    assert_eq!(r.record.resolved_by, Some(ResolvedBy::Approval));
    assert_eq!(r.record.decided_by, Some(None));
}

#[tokio::test]
async fn run_all_consults_once_for_all_liftable_and_never_for_a_plain_deny() {
    for plain in [false, true] {
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let b = HookEmitter::builder()
            .with_composition_profile(CompositionProfile::SequentialRunAll)
            .with_approval_handler(move |r| {
                count.fetch_add(1, SeqCst);
                std::future::ready(Ok(r.approve()))
            });
        let b = bind(
            bind(b, Input, ESCALATE),
            Input,
            if plain {
                r#"{"verdict":{"decision":"deny","reason":"stop"}}"#
            } else {
                ESCALATE
            },
        );
        let r = run(b, Input).await;
        assert_eq!(r.proceeds, !plain);
        assert_eq!(calls.load(SeqCst), usize::from(!plain));
        assert_eq!(r.record.decided_by, Some(Some(u64::from(plain))));
    }
}

#[tokio::test]
async fn approval_identity_binds_the_redacted_fold_not_the_enforced_context() {
    let b = HookEmitter::builder()
        .with_approval_redactor(|raw| {
            let mut v = raw.to_value()?;
            assert_eq!(v["tool_call"]["args"]["x"], 2);
            v["tool_call"]["args"]["x"] = "redacted".into();
            Json::from_value(&v)
        })
        .with_approval_handler(|r| async move {
            let presented = serde_json::to_string(r.context.as_ref().unwrap()).unwrap();
            assert!(presented.contains("redacted"));
            assert_eq!(
                r.context_identity,
                Some(compute_context_identity(PreToolCall, &presented)?)
            );
            Ok(r.approve())
        });
    let b = bind(
        bind(
            b,
            PreToolCall,
            response(json!({"decision":"transform","transform":{"args":{"x":2}}})),
        ),
        PreToolCall,
        ESCALATE,
    );
    let r = run(b, PreToolCall).await;
    assert!(r.proceeds);
    assert_eq!(r.request.to_value().unwrap()["tool_call"]["args"]["x"], 2);
    assert_eq!(
        r.record.enforced_identity,
        Some(compute_context_identity(PreToolCall, r.request.as_raw_str()).unwrap())
    );
    assert_ne!(r.record.input_identity, r.record.enforced_identity);
    let b = HookEmitter::builder()
        .with_approval_resolver(Approver)
        .with_approval_redactor(|_| panic!("{SECRET}"));
    reason(
        &run(bind(b, Input, ESCALATE), Input).await,
        "host_error:approval_resolver_failed",
    );
}

#[tokio::test]
async fn failures_continue_only_after_successful_notification_and_never_on_cancellation() {
    for (posture, notification, outcome, continued) in [
        (OnError::Deny, 1, RawHookOutcome::Failed, false),
        (OnError::Continue, 0, RawHookOutcome::Failed, false),
        (OnError::Continue, 1, RawHookOutcome::Failed, true),
        (OnError::Continue, 1, RawHookOutcome::Invalid, true),
        (OnError::Continue, 1, RawHookOutcome::TimedOut, true),
        (OnError::Continue, 1, RawHookOutcome::Cancelled, false),
        (OnError::Continue, 2, RawHookOutcome::Failed, false),
        (OnError::Continue, 3, RawHookOutcome::Failed, false),
    ] {
        let cause = match outcome {
            RawHookOutcome::Invalid => "host_error:verdict_invalid",
            RawHookOutcome::TimedOut => "host_error:interceptor_timeout",
            _ => "host_error:interceptor_failed",
        };
        let notified = Arc::new(AtomicUsize::new(0));
        let count = notified.clone();
        let expect_notice = notification != 0
            && posture == OnError::Continue
            && !matches!(outcome, RawHookOutcome::Cancelled);
        let mut b =
            HookEmitter::builder().on_raw(Input, failure_options("flaky", posture), move |_| {
                std::future::ready(outcome.clone())
            });
        if notification != 0 {
            b = b.with_on_control_failure(move |n| {
                assert_eq!(n.label, "flaky");
                assert_eq!(n.point, Input);
                assert_eq!(n.index, 0);
                assert_eq!(n.reason.as_str(), cause);
                count.fetch_add(1, SeqCst);
                match notification {
                    1 => Ok(()),
                    2 => Err(WireError::new("not delivered")),
                    _ => panic!("{SECRET}"),
                }
            });
        }
        let r = run(bind(b, Input, ALLOW), Input).await;
        assert_eq!(notified.load(SeqCst), usize::from(expect_notice));
        assert_eq!(r.proceeds, continued);
        assert_eq!(r.record.fold_truncated, Some(!continued));
        let slot = &r.record.verdicts.as_ref().unwrap()[0];
        if continued {
            assert_eq!(slot.decision, Decision::Allow);
            assert!(slot.reason.is_none());
            assert_eq!(
                slot.substituted_for.as_ref().map(SubstitutedFor::as_str),
                Some(cause)
            );
            assert_eq!(
                r.verdict.warnings[0].reason.as_deref(),
                Some("host_warning:control_failed")
            );
            assert_eq!(
                r.verdict.warnings[0].message,
                Some(format!("flaky: {cause}; host continued"))
            );
            assert_eq!(r.record.decided_by, Some(None));
        } else {
            reason(&r, cause);
            assert!(slot.substituted_for.is_none());
        }
    }
}

#[tokio::test]
async fn binding_overrides_and_panics_do_not_escape_or_leak_details() {
    let b = HookEmitter::builder()
        .with_on_control_failure(|_| Ok(()))
        .with_composition_profile(CompositionProfile::SequentialRunAll)
        .on_raw(
            Input,
            BindingOptions {
                on_error: Some(OnError::Continue),
                ..Default::default()
            },
            |_| -> std::future::Ready<String> { panic!("{SECRET}") },
        )
        .on_raw(Input, Default::default(), |_| async {
            panic!("{SECRET}");
            #[allow(unreachable_code)]
            RawHookOutcome::Failed
        })
        .with_record_sink(|_| panic!("{SECRET}"));
    let r = run(b, Input).await;
    reason(&r, "host_error:interceptor_failed");
    assert_eq!(r.record.decided_by, Some(Some(1)));
    let slots = r.record.verdicts.unwrap();
    assert_eq!(
        slots[0].substituted_for,
        Some(SubstitutedFor::InterceptorFailed)
    );
    assert_eq!(slots[1].decision, Decision::Deny);
    assert_eq!(
        r.verdict.warnings[0].message.as_deref(),
        Some("interceptor-0: host_error:interceptor_failed; host continued")
    );
}

#[tokio::test]
async fn projection_failures_use_the_same_sink_and_valid_allowlist() {
    let delivered = Arc::new(Mutex::new(Vec::new()));
    let seen = delivered.clone();
    let e = HookEmitter::builder()
        .with_composition_profile(CompositionProfile::ParallelStrictest)
        .on_input(Default::default(), |_| async { InputHookResponse::allow() })
        .with_record_sink(move |record| {
            seen.lock().unwrap().push(record.clone());
            Err(WireError::new("offline"))
        })
        .build()
        .unwrap();
    let record = e.record_host_failure(Input, Some("projection failed at input.content"), Some(TS));
    assert_eq!(assert_record(&record)["timestamp"], TS);
    assert_eq!(record.interceptors_registered, 1);
    assert_eq!(
        (record.input_identity, record.enforced_identity),
        (None, None)
    );
    assert_eq!(record.verdicts, Some(vec![]));
    let mut bad = request(Input);
    bad["timestamp"] = json!({"private":SECRET});
    bad["input"] = Value::Null;
    let r = checked(e.emit_raw(&bad.to_string()).await);
    reason(&r, "host_error:context_invalid");
    assert!(r.record.timestamp.is_none());
    assert_eq!(r.record.interceptors_registered, 1);
    let r = checked(e.emit_raw("{").await);
    assert!(!r.proceeds);
    assert_eq!(r.record.interceptors_registered, 0);
    let records = delivered.lock().unwrap();
    assert_eq!(records.len(), 3);
    for r in records.iter() {
        assert_record(r);
        assert_eq!(
            r.verdict.reason.as_deref(),
            Some("host_error:context_invalid")
        );
    }
    assert!(e.drain_buffered_records().is_empty());
}

#[tokio::test]
async fn timer_faults_are_not_interceptor_failures_and_drop_pending_work() {
    struct DropProbe(Arc<AtomicUsize>);

    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.0.fetch_add(1, SeqCst);
        }
    }

    for during_poll in [false, true] {
        let dropped = Arc::new(AtomicUsize::new(0));
        let notices = Arc::new(AtomicUsize::new(0));
        let probe = dropped.clone();
        let notice_count = notices.clone();
        let b = HookEmitter::builder()
            .with_timeout_timer(move |_| {
                assert!(during_poll, "timer construction fault");
                std::future::poll_fn(|_| panic!("timer poll fault"))
            })
            .with_on_control_failure(move |_| {
                notice_count.fetch_add(1, SeqCst);
                Ok(())
            })
            .on_raw(
                Input,
                failure_options("bounded", OnError::Continue),
                move |_| {
                    let probe = DropProbe(probe.clone());
                    async move {
                        let _probe = probe;
                        std::future::pending::<RawHookOutcome>().await
                    }
                },
            );
        let r = tokio::time::timeout(std::time::Duration::from_secs(2), run(b, Input))
            .await
            .expect("timer fault should settle the emission");
        reason(&r, "host_error:interceptor_failed");
        assert!(!r.proceeds);
        assert_eq!(
            r.record.verdict.message.as_deref(),
            Some("timeout timer failed")
        );
        assert!(r.record.verdicts.unwrap()[0].substituted_for.is_none());
        assert_eq!(notices.load(SeqCst), 0);
        assert_eq!(dropped.load(SeqCst), usize::from(during_poll));
    }
}

#[cfg(not(feature = "tokio-timeout"))]
#[tokio::test]
async fn numeric_deadlines_require_a_timer_unless_the_hook_is_managed() {
    for builder in [
        bind(
            HookEmitter::builder().with_default_timeout_ms(3),
            Input,
            ALLOW,
        ),
        HookEmitter::builder().on_raw(
            Input,
            BindingOptions {
                timeout_ms: Some(Some(3)),
                ..Default::default()
            },
            |_| async { ALLOW },
        ),
        HookEmitter::builder()
            .with_approval_timeout_ms(3)
            .with_approval_resolver(Approver),
    ] {
        assert_eq!(
            builder.build().unwrap_err().message(),
            "numeric SDK timeout requires a timeout timer"
        );
    }

    let b = HookEmitter::builder().on_managed_raw(
        Input,
        BindingOptions {
            timeout_ms: Some(Some(3)),
            ..Default::default()
        },
        |call| async move {
            assert_eq!(call.timeout_ms, Some(3));
            ALLOW
        },
    );
    assert!(run(b, Input).await.proceeds);
}

#[cfg(feature = "tokio-timeout")]
#[test]
fn tokio_runtime_without_time_denies_without_unwinding() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let b = HookEmitter::builder()
        .with_on_control_failure(|_| Ok(()))
        .on_raw(
            Input,
            failure_options("bounded", OnError::Continue),
            |_| async { ALLOW },
        );
    let r = runtime.block_on(run(b, Input));
    reason(&r, "host_error:interceptor_failed");
    assert!(!r.proceeds);
    assert_eq!(
        r.record.verdict.message.as_deref(),
        Some("timeout timer failed")
    );
    assert!(r.record.verdicts.unwrap()[0].substituted_for.is_none());
}

#[cfg(feature = "tokio-timeout")]
#[tokio::test]
async fn interceptor_deadline_honors_the_binding_override() {
    let b = HookEmitter::builder().with_default_timeout_ms(None).on_raw(
        Input,
        BindingOptions {
            timeout_ms: Some(Some(2)),
            ..Default::default()
        },
        |_| std::future::pending::<RawHookOutcome>(),
    );
    let r = run(b, Input).await;
    reason(&r, "host_error:interceptor_timeout");
    assert_eq!(r.record.decided_by, Some(Some(0)));
}

#[cfg(feature = "tokio-timeout")]
#[tokio::test]
async fn resolver_deadline_is_independent_and_not_continuable() {
    let b = HookEmitter::builder()
        .with_default_timeout_ms(None)
        .with_approval_timeout_ms(2)
        .with_on_control_failure(|_| Ok(()))
        .with_approval_handler(|_| std::future::pending());
    let r = run(
        b.on_raw(
            Input,
            failure_options("approval", OnError::Continue),
            |_| async { ESCALATE },
        ),
        Input,
    )
    .await;
    reason(&r, "host_error:approval_resolver_failed");
    assert_eq!(r.verdict.message.as_deref(), Some("timeout"));
    assert_eq!(r.record.verdict.message.as_deref(), Some("timeout"));
    assert_eq!(r.record.decided_by, Some(None));
    assert_eq!(r.record.resolved_by, Some(ResolvedBy::Rejection));
    assert!(r.verdict.warnings.is_empty());
}

#[tokio::test]
async fn approval_timer_setup_fault_keeps_the_request_denied() {
    let b = HookEmitter::builder()
        .with_default_timeout_ms(None)
        .with_approval_timeout_ms(2)
        .with_timeout_timer(|_| -> std::future::Ready<()> { panic!("no timer") })
        .with_approval_resolver(Approver);
    let r = run(bind(b, Input, ESCALATE), Input).await;
    reason(&r, "host_error:approval_resolver_failed");
    assert!(!r.proceeds);
    assert_eq!(
        r.record.verdict.message.as_deref(),
        Some("timeout timer failed")
    );
    assert_eq!(r.record.resolved_by, Some(ResolvedBy::Rejection));
}

#[tokio::test]
async fn shared_emitter_isolated_across_64_concurrent_emissions() {
    let e = Arc::new(
        HookEmitter::builder()
            .on_pre_tool_call(Default::default(), |mut r| async move {
                tokio::task::yield_now().await;
                let x = r.tool_call.args.as_map()["x"]
                    .to_value()
                    .unwrap()
                    .as_i64()
                    .unwrap();
                r.tool_call
                    .args
                    .as_map_mut()
                    .insert("x".into(), (x + 100).into());
                PreToolHookResponse::transform_args(r.tool_call.args)
            })
            .build()
            .unwrap(),
    );
    let mut jobs = Vec::new();
    for i in 0..64 {
        let e = e.clone();
        jobs.push(tokio::spawn(async move {
            let mut v = request(PreToolCall);
            v["tool_call"]["args"]["x"] = i.into();
            let r = checked(e.emit_raw(&v.to_string()).await);
            assert!(r.proceeds);
            assert_eq!(
                r.request.to_value().unwrap()["tool_call"]["args"]["x"],
                i + 100
            );
            r.record.input_identity.unwrap()
        }));
    }
    let mut identities = std::collections::HashSet::new();
    for job in jobs {
        assert!(identities.insert(job.await.unwrap()));
    }
}
#[test]
fn canonicalizer_handles_binary64_leaves_at_the_wire_depth_limit() {
    for (input, expected) in [
        ("-0.0", "0"),
        ("0.9999999999999999", "0.9999999999999999"),
        ("5e-324", "5e-324"),
        ("1e21", "1e+21"),
        ("9007199254740993.0", "9007199254740992"),
    ] {
        let raw = format!(
            "{}{input}{}",
            "[".repeat(MAX_JSON_DEPTH),
            "]".repeat(MAX_JSON_DEPTH)
        );
        let expected = format!(
            "{}{expected}{}",
            "[".repeat(MAX_JSON_DEPTH),
            "]".repeat(MAX_JSON_DEPTH)
        );
        assert_eq!(
            JsonCanonicalizer::canonicalize(&Json::from_raw_str(&raw).unwrap()).unwrap(),
            expected
        );
    }
}

#[tokio::test]
async fn parallel_transforms_conflict_for_identical_and_equivalent_wire_tokens() {
    for (a, b) in [
        (r#"{"a":1}"#, r#"{"a":1}"#),
        (
            r#"{"a":[1,"\u0061"],"b":2}"#,
            r#"{ "b":2.0, "a":[1e0,"a"] }"#,
        ),
        (r#"{"a":1.0000000000000000001}"#, r#"{"a":1.0}"#),
    ] {
        let mut builder =
            HookEmitter::builder().with_composition_profile(CompositionProfile::ParallelStrictest);
        for args in [a, b] {
            builder = bind(
                builder,
                PreToolCall,
                format!(
                    r#"{{"verdict":{{"decision":"transform","transform":{{"args":{args}}}}}}}"#
                ),
            );
        }
        let r = run(builder, PreToolCall).await;
        reason(&r, "host_error:transform_conflict");
        assert_eq!(r.record.decided_by, Some(None));
        assert_eq!(r.request.to_value().unwrap(), request(PreToolCall));
    }
}
