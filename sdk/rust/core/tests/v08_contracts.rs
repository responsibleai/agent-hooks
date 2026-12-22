// Copyright (c) Microsoft. All rights reserved.

use agent_hooks::v08::*;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{from_str, to_string, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn spec08_examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/0.8/schema/examples")
}

fn canonical_decimal(token: &str) -> Option<(bool, String, Result<i128, String>)> {
    let (negative, rest) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };
    let (mantissa, exp_str) = match rest.find(['e', 'E']) {
        Some(idx) => (&rest[..idx], Some(&rest[idx + 1..])),
        None => (rest, None),
    };
    let (int_part, frac_part) = match mantissa.find('.') {
        Some(idx) => (&mantissa[..idx], &mantissa[idx + 1..]),
        None => (mantissa, ""),
    };
    let mut digits = String::with_capacity(int_part.len() + frac_part.len());
    digits.push_str(int_part);
    digits.push_str(frac_part);
    let trimmed_start = digits.trim_start_matches('0');
    if trimmed_start.is_empty() {
        return None;
    }
    let trimmed = trimmed_start.trim_end_matches('0');
    let trailing_zeros = (trimmed_start.len() - trimmed.len()) as i128;
    let delta = trailing_zeros - (frac_part.len() as i128);
    let scale = match exp_str {
        None => Ok(delta),
        Some(raw_exp) => raw_exp
            .parse::<i128>()
            .ok()
            .and_then(|exp| exp.checked_add(delta))
            .ok_or_else(|| format!("{raw_exp}:{delta}")),
    };
    Some((negative, trimmed.to_owned(), scale))
}

#[derive(Debug)]
enum RawJson {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<RawJson>),
    Object(BTreeMap<String, RawJson>),
}

impl RawJson {
    fn parse_str(text: &str) -> Self {
        let raw: Box<serde_json::value::RawValue> = from_str(text).expect("valid JSON");
        Self::parse_raw(&raw)
    }

    fn parse_raw(raw: &serde_json::value::RawValue) -> Self {
        let text = raw.get().trim();
        match text.as_bytes().first() {
            Some(b'n') => Self::Null,
            Some(b't') => Self::Bool(true),
            Some(b'f') => Self::Bool(false),
            Some(b'"') => Self::String(from_str(text).expect("valid JSON string")),
            Some(b'[') => {
                let items: Vec<Box<serde_json::value::RawValue>> =
                    from_str(text).expect("valid JSON array");
                Self::Array(items.iter().map(|item| Self::parse_raw(item)).collect())
            }
            Some(b'{') => {
                let map: BTreeMap<String, Box<serde_json::value::RawValue>> =
                    from_str(text).expect("valid JSON object");
                Self::Object(
                    map.into_iter()
                        .map(|(k, v)| (k, Self::parse_raw(&v)))
                        .collect(),
                )
            }
            Some(b'-' | b'0'..=b'9') => Self::Number(text.to_owned()),
            _ => panic!("unexpected JSON token: {text}"),
        }
    }

    fn semantically_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => canonical_decimal(a) == canonical_decimal(b),
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Array(a), Self::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.semantically_eq(y))
            }
            (Self::Object(a), Self::Object(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(k, v)| b.get(k).is_some_and(|bv| v.semantically_eq(bv)))
            }
            _ => false,
        }
    }
}

fn json_semantically_eq(left: &str, right: &str) -> bool {
    RawJson::parse_str(left).semantically_eq(&RawJson::parse_str(right))
}

fn round_trip_raw<T: DeserializeOwned + Serialize>(json: &str) -> String {
    let value: T = from_str(json).expect("valid v08 wire JSON should decode");
    to_string(&value).expect("decoded v08 contract should encode")
}

fn round_trip<T: DeserializeOwned + Serialize>(json: &str) -> Value {
    let encoded = round_trip_raw::<T>(json);
    from_str(&encoded).expect("encoded v08 contract should be valid JSON")
}

fn reject<T: DeserializeOwned>(json: &str) {
    assert!(from_str::<T>(json).is_err(), "unexpectedly accepted {json}");
}

#[test]
fn v08_schema_roots_and_spec_version_match() {
    assert_eq!(SPEC_VERSION, "agent-hooks/0.8");
    assert_eq!(PreToolCallRequest::SPEC_VERSION, "agent-hooks/0.8");
    assert_eq!(HostDeclaration::SPEC_VERSION, "agent-hooks/0.8");
    assert_eq!(
        PreToolCallRequest::INTERCEPTION_POINT,
        InterceptionPoint::PreToolCall
    );
    assert_eq!(AllowVerdict::DECISION, Decision::Allow);
    assert_eq!(DenyVerdict::DECISION, Decision::Deny);
    assert_eq!(LiftableDeny::DECISION, Decision::Deny);
    assert_eq!(PreToolTransformVerdict::DECISION, Decision::Transform);
    assert_eq!(ApproveResolution::OUTCOME, Outcome::Approve);
    assert_eq!(RejectResolution::OUTCOME, Outcome::Reject);
    assert_eq!(UnresolvedResolution::OUTCOME, Outcome::Unresolved);
    const _: () = assert!(!UnbufferedSurface::BUFFERED_OUTPUT);

    fn wire<T: DeserializeOwned + Serialize + ValidateWire>() {}
    macro_rules! roots {
        ($($root:ident),+ $(,)?) => {{
            $(
                wire::<$root>();
                assert_eq!(<$root as ValidateWire>::SCHEMA_ROOT.as_str(), stringify!($root));
                assert_eq!(SchemaRoot::from_name(stringify!($root)), Some(<$root as ValidateWire>::SCHEMA_ROOT));
            )+
            assert_eq!(SCHEMA_ROOTS, &[$(stringify!($root)),+]);
            assert_eq!(SchemaRoot::ALL.len(), SCHEMA_ROOTS.len());
        }};
    }
    roots!(
        AgentContext,
        AgentShutdownHookResponse,
        AgentShutdownRequest,
        AgentStartupHookResponse,
        AgentStartupRequest,
        ApprovalRequest,
        ApprovalResolution,
        DeclarationErrorCode,
        HostDeclaration,
        HostErrorReason,
        HostWarningReason,
        InputHookResponse,
        InputRequest,
        InterceptionPoint,
        InterceptionRecord,
        OutputHookResponse,
        OutputRequest,
        PostModelCallRequest,
        PostModelHookResponse,
        PostToolCallRequest,
        PostToolHookResponse,
        PreModelCallRequest,
        PreModelHookResponse,
        PreToolCallRequest,
        PreToolHookResponse,
    );
}

#[test]
fn v08_interception_point_lifecycle_order_and_metadata() {
    assert_eq!(
        InterceptionPoint::ALL,
        &[
            InterceptionPoint::AgentStartup,
            InterceptionPoint::Input,
            InterceptionPoint::PreModelCall,
            InterceptionPoint::PostModelCall,
            InterceptionPoint::PreToolCall,
            InterceptionPoint::PostToolCall,
            InterceptionPoint::Output,
            InterceptionPoint::AgentShutdown,
        ]
    );
    assert_eq!(InterceptionPointMetadata::ALL.len(), 8);
    for (point, meta) in InterceptionPoint::ALL
        .iter()
        .zip(InterceptionPointMetadata::ALL.iter())
    {
        assert_eq!(meta.point, *point);
        assert_eq!(meta.wire_name, point.as_str());
        assert_eq!(point.metadata(), meta);
        assert_eq!(
            InterceptionPointMetadata::from_wire_name(meta.wire_name),
            Some(meta)
        );
    }
    assert!(InterceptionPointMetadata::from_wire_name("unknown_point").is_none());

    // Transform targets per §5.
    assert_eq!(
        InterceptionPoint::AgentStartup.metadata().transform_target,
        None
    );
    assert_eq!(
        InterceptionPoint::Input.metadata().transform_target,
        Some(TransformTarget {
            member: "input",
            path: &["input"],
        })
    );
    assert_eq!(
        InterceptionPoint::PreModelCall.metadata().transform_target,
        Some(TransformTarget {
            member: "messages",
            path: &["messages"],
        })
    );
    assert_eq!(
        InterceptionPoint::PostModelCall.metadata().transform_target,
        Some(TransformTarget {
            member: "response",
            path: &["response"],
        })
    );
    assert_eq!(
        InterceptionPoint::PreToolCall.metadata().transform_target,
        Some(TransformTarget {
            member: "args",
            path: &["tool_call", "args"],
        })
    );
    assert_eq!(
        InterceptionPoint::PostToolCall.metadata().transform_target,
        Some(TransformTarget {
            member: "value",
            path: &["tool_result", "value"],
        })
    );
    assert_eq!(
        InterceptionPoint::Output.metadata().transform_target,
        Some(TransformTarget {
            member: "output",
            path: &["output"],
        })
    );
    assert_eq!(
        InterceptionPoint::AgentShutdown.metadata().transform_target,
        None
    );

    // §9 escalation eligibility: every point except agent_shutdown.
    for meta in InterceptionPointMetadata::ALL {
        assert_eq!(
            meta.allows_escalate,
            meta.point != InterceptionPoint::AgentShutdown
        );
    }

    // §10.2 jcs_required_members sorted in RFC 8785 key order.
    let pre_tool = InterceptionPoint::PreToolCall.metadata();
    assert_eq!(pre_tool.schema_root, SchemaRoot::PreToolCallRequest);
    assert_eq!(
        pre_tool.response_schema_root,
        SchemaRoot::PreToolHookResponse
    );
    assert_eq!(
        pre_tool.jcs_required_members,
        &[
            JcsRequiredMember {
                key: "interception_point",
                subfields: None,
            },
            JcsRequiredMember {
                key: "spec",
                subfields: None,
            },
            JcsRequiredMember {
                key: "timestamp",
                subfields: None,
            },
            JcsRequiredMember {
                key: "tool_call",
                subfields: Some(&["args", "id", "name"]),
            },
        ]
    );
    let post_tool = InterceptionPoint::PostToolCall.metadata();
    assert_eq!(
        post_tool.jcs_required_members,
        &[
            JcsRequiredMember {
                key: "interception_point",
                subfields: None,
            },
            JcsRequiredMember {
                key: "spec",
                subfields: None,
            },
            JcsRequiredMember {
                key: "timestamp",
                subfields: None,
            },
            JcsRequiredMember {
                key: "tool_call",
                subfields: Some(&["args", "id", "name"]),
            },
            JcsRequiredMember {
                key: "tool_result",
                subfields: Some(&["is_error", "value"]),
            },
        ]
    );
}

#[tokio::test]
async fn v08_hook_traits_interceptor_and_arc_box_forwarding() {
    struct AllowAll;

    macro_rules! impl_hook {
        ($trait:ident, $method:ident, $req:ty, $resp:ty) => {
            #[async_trait::async_trait]
            impl $trait for AllowAll {
                type Error = io::Error;
                async fn $method(&self, _: $req) -> Result<$resp, Self::Error> {
                    Ok(<$resp>::allow())
                }
            }
        };
    }

    impl_hook!(
        AgentStartupHook,
        agent_startup,
        AgentStartupRequest,
        AgentStartupHookResponse
    );
    impl_hook!(InputHook, input, InputRequest, InputHookResponse);
    impl_hook!(
        PreModelCallHook,
        pre_model_call,
        PreModelCallRequest,
        PreModelHookResponse
    );
    impl_hook!(
        PostModelCallHook,
        post_model_call,
        PostModelCallRequest,
        PostModelHookResponse
    );
    impl_hook!(
        PreToolCallHook,
        pre_tool_call,
        PreToolCallRequest,
        PreToolHookResponse
    );
    impl_hook!(
        PostToolCallHook,
        post_tool_call,
        PostToolCallRequest,
        PostToolHookResponse
    );
    impl_hook!(OutputHook, output, OutputRequest, OutputHookResponse);
    impl_hook!(
        AgentShutdownHook,
        agent_shutdown,
        AgentShutdownRequest,
        AgentShutdownHookResponse
    );

    #[async_trait::async_trait]
    impl ApprovalResolver for AllowAll {
        type Error = io::Error;
        async fn resolve(
            &self,
            request: ApprovalRequest,
        ) -> Result<ApprovalResolution, Self::Error> {
            Ok(request.approve())
        }
    }

    fn assert_interceptor<T: Interceptor + ApprovalResolver>(_: &T) {}
    let concrete = AllowAll;
    let arced = Arc::new(AllowAll);
    let boxed = Box::new(AllowAll);
    assert_interceptor(&concrete);
    assert_interceptor(&arced);
    assert_interceptor(&boxed);

    let dyn_arc: Arc<dyn PreToolCallHook<Error = io::Error>> = Arc::new(AllowAll);
    let dyn_box: Box<dyn ApprovalResolver<Error = io::Error>> = Box::new(AllowAll);

    let req = PreToolCallRequest {
        timestamp: PayloadTimestamp::new("2026-10-30T16:00:04Z").unwrap(),
        trace: None,
        extensions: None,
        tool_call: ToolCall {
            id: "tc-1".into(),
            name: "search".into(),
            args: JsonObject::new(),
            content_hash: None,
            additional: BTreeMap::new(),
        },
        additional: BTreeMap::new(),
    };
    let resp = dyn_arc.pre_tool_call(req).await.unwrap();
    assert!(matches!(resp.verdict, PreToolHookResponseVerdict::Allow(_)));

    let approval_req = ApprovalRequest {
        context_identity: Some("sha256:abc".into()),
        interception_point: OpenInterceptionPoint::from(InterceptionPoint::PreToolCall),
        verdict: LiftableDeny::default(),
        context: None,
        additional: BTreeMap::new(),
    };
    let resolution = dyn_box.resolve(approval_req).await.unwrap();
    match resolution {
        ApprovalResolution::Approve(app) => {
            assert_eq!(app.context_identity.as_deref(), Some("sha256:abc"));
        }
        other => panic!("expected Approve resolution, got {other:?}"),
    }
}

#[test]
fn v08_ergonomic_response_factories_fluent_builders_and_approval_echo() {
    let mut approval_meta = JsonObject::new();
    approval_meta.insert("ticket".into(), Json::from("INC-42"));

    let escalated = PreToolHookResponse::escalate("needs_review")
        .with_message("Operator approval required")
        .with_warning(Warning {
            reason: Some("advisory:high_risk".into()),
            message: Some("Writes to prod".into()),
            additional: BTreeMap::new(),
        })
        .with_result_label("pii:reviewed")
        .with_evidence(Evidence {
            artefact: Some("sha256:deadbeef".into()),
            verification_pointers: None,
            additional: BTreeMap::new(),
        })
        .with_approval(approval_meta)
        .with_extension("acme", Json::from(true))
        .unwrap();

    let wire = to_string(&escalated).unwrap();
    PreToolHookResponse::validate_wire(&wire).unwrap();
    let decoded: PreToolHookResponse = from_str(&wire).unwrap();
    assert_eq!(decoded, escalated);

    // All 6 whole-target transform factories produce valid wire JSON.
    let mut new_args = JsonObject::new();
    new_args.insert("limit".into(), Json::from(10u64));
    let t_pre_tool = PreToolHookResponse::transform_args(new_args).with_message("capped");
    PreToolHookResponse::validate_wire(&to_string(&t_pre_tool).unwrap()).unwrap();

    let t_post_tool = PostToolHookResponse::transform_value(Json::from("redacted"));
    PostToolHookResponse::validate_wire(&to_string(&t_post_tool).unwrap()).unwrap();

    let t_input = InputHookResponse::transform_input(Input {
        content: Json::from("sanitized"),
        role: InputRole::User,
        additional: BTreeMap::new(),
    });
    InputHookResponse::validate_wire(&to_string(&t_input).unwrap()).unwrap();

    let t_pre_model = PreModelHookResponse::transform_messages(vec![Message {
        role: "user".into(),
        content: Json::from("hi"),
        additional: BTreeMap::new(),
    }]);
    PreModelHookResponse::validate_wire(&to_string(&t_pre_model).unwrap()).unwrap();

    let t_post_model = PostModelHookResponse::transform_response(Response {
        content: Json::from("safe"),
        tool_calls: vec![],
        finish_reason: "stop".into(),
        additional: BTreeMap::new(),
    });
    PostModelHookResponse::validate_wire(&to_string(&t_post_model).unwrap()).unwrap();

    let t_output = OutputHookResponse::transform_output(Output {
        content: Json::from("clean"),
        additional: BTreeMap::new(),
    });
    OutputHookResponse::validate_wire(&to_string(&t_output).unwrap()).unwrap();

    // AgentStartup & AgentShutdown allow/deny work (AgentShutdown omits escalate).
    let startup_esc = AgentStartupHookResponse::escalate("startup_check");
    AgentStartupHookResponse::validate_wire(&to_string(&startup_esc).unwrap()).unwrap();
    let shutdown_deny = AgentShutdownHookResponse::deny("shutdown_audit").with_message("logged");
    AgentShutdownHookResponse::validate_wire(&to_string(&shutdown_deny).unwrap()).unwrap();

    // ApprovalRequest helpers echo both Some(...) and None identities byte-for-byte.
    for identity in [None, Some("sha256:0123456789abcdef".to_owned())] {
        let req = ApprovalRequest {
            context_identity: identity.clone(),
            interception_point: OpenInterceptionPoint::PreToolCall,
            verdict: LiftableDeny::default(),
            context: None,
            additional: BTreeMap::new(),
        };
        let approved = req.approve();
        ApprovalResolution::validate_wire(&to_string(&approved).unwrap()).unwrap();
        match approved {
            ApprovalResolution::Approve(r) => assert_eq!(r.context_identity, identity),
            _ => panic!("expected Approve"),
        }
        let rejected = req.reject("operator_rejected");
        ApprovalResolution::validate_wire(&to_string(&rejected).unwrap()).unwrap();
        match rejected {
            ApprovalResolution::Reject(r) => {
                assert_eq!(r.context_identity, identity);
                assert_eq!(r.verdict.reason.as_deref(), Some("operator_rejected"));
            }
            _ => panic!("expected Reject"),
        }
        let unresolved = req.unresolved();
        ApprovalResolution::validate_wire(&to_string(&unresolved).unwrap()).unwrap();
        match unresolved {
            ApprovalResolution::Unresolved(r) => assert_eq!(r.context_identity, identity),
            _ => panic!("expected Unresolved"),
        }
    }
}

#[test]
fn v08_default_models_serialize_to_schema_valid_wire_json() {
    let decl_json = to_string(&HostDeclaration::default()).unwrap();
    HostDeclaration::validate_wire(&decl_json).unwrap();
    assert_eq!(
        from_str::<Value>(&decl_json).unwrap(),
        serde_json::json!({"bindings": [], "spec": "agent-hooks/0.8"})
    );

    let approve_json = to_string(&ApprovalResolution::from(ApproveResolution::default())).unwrap();
    ApprovalResolution::validate_wire(&approve_json).unwrap();

    let reject_json = to_string(&ApprovalResolution::from(RejectResolution::default())).unwrap();
    ApprovalResolution::validate_wire(&reject_json).unwrap();

    let unresolved_json =
        to_string(&ApprovalResolution::from(UnresolvedResolution::default())).unwrap();
    ApprovalResolution::validate_wire(&unresolved_json).unwrap();
}

#[test]
fn v08_elided_literals_verified_on_decode_emitted_on_encode_and_guarded_against_additional() {
    let valid_pre_tool = r#"{
        "spec": "agent-hooks/0.8",
        "interception_point": "pre_tool_call",
        "timestamp": "2026-10-30T16:00:04Z",
        "tool_call": { "id": "tc-1", "name": "read", "args": {} }
    }"#;
    let mut parsed: PreToolCallRequest = from_str(valid_pre_tool).unwrap();
    let encoded: Value = from_str(&to_string(&parsed).unwrap()).unwrap();
    assert_eq!(encoded["spec"], "agent-hooks/0.8");
    assert_eq!(encoded["interception_point"], "pre_tool_call");

    // AgentContext wraps PreToolCallRequest directly via short variant + From impl.
    let ctx: AgentContext = parsed.clone().into();
    assert!(matches!(ctx, AgentContext::PreToolCall(_)));
    let ctx_decoded: AgentContext = from_str(valid_pre_tool).unwrap();
    assert_eq!(ctx_decoded, ctx);

    // Wrong or missing fixed literal rejected.
    reject::<PreToolCallRequest>(&valid_pre_tool.replace("agent-hooks/0.8", "agent-hooks/draft"));
    reject::<PreToolCallRequest>(&valid_pre_tool.replace(r#""spec": "agent-hooks/0.8","#, ""));
    reject::<PreToolCallRequest>(&valid_pre_tool.replace("pre_tool_call", "post_tool_call"));

    // Elided literal keys cannot be injected via `additional`.
    parsed
        .additional
        .insert("spec".into(), Json::from("agent-hooks/9.9"));
    assert!(to_string(&parsed).is_err());
    parsed.additional.clear();
    parsed
        .additional
        .insert("interception_point".into(), Json::from("output"));
    assert!(to_string(&parsed).is_err());

    let mut allow = AllowVerdict::default();
    allow
        .additional
        .insert("decision".into(), Json::from("deny"));
    assert!(to_string(&allow).is_err());

    let mut unbuf = UnbufferedSurface {
        interception_points: None,
        capabilities: None,
        profiles: None,
        exposure_bound: "one chunk".into(),
        additional: BTreeMap::new(),
    };
    unbuf
        .additional
        .insert("buffered_output".into(), Json::from(true));
    assert!(to_string(&unbuf).is_err());

    let mut unresolved = UnresolvedResolution::default();
    unresolved
        .additional
        .insert("outcome".into(), Json::from("approve"));
    assert!(to_string(&unresolved).is_err());
    unresolved.additional.clear();
    unresolved
        .additional
        .insert("verdict".into(), Json::from_raw_str("null").unwrap());
    assert!(to_string(&unresolved).is_err());
}

#[test]
fn v08_surface_preserves_buffered_output_presence_and_rejects_false_on_buffered() {
    fn declaration(surface: &str) -> String {
        format!(r#"{{"spec":"agent-hooks/0.8","bindings":[],"surface":{surface}}}"#)
    }

    for (wire, present) in [
        (r#"{"capabilities":[]}"#, false),
        (r#"{"capabilities":[],"buffered_output":true}"#, true),
        (
            r#"{"exposure_bound":"one chunk","buffered_output":false,"extra":true}"#,
            true,
        ),
        (r#"{"extra":true}"#, false),
    ] {
        let output = round_trip::<HostDeclaration>(&declaration(wire));
        assert_eq!(output["surface"], from_str::<Value>(wire).unwrap());
        assert_eq!(output["surface"].get("buffered_output").is_some(), present);
    }

    for wire in [
        r#"{"buffered_output":true,"exposure_bound":"one chunk"}"#,
        r#"{"exposure_bound":"one chunk"}"#,
        r#"{"exposure_bound":null}"#,
        r#"{"buffered_output":false}"#,
        r#"{"buffered_output":null}"#,
        r#"{"buffered_output":"true"}"#,
        r#"{"buffered_output":0}"#,
        r#"{"buffered_output":true,"\u0062uffered_output":true}"#,
    ] {
        reject::<HostDeclaration>(&declaration(wire));
    }

    reject::<BufferedSurface>(r#"{"buffered_output":false}"#);
    let invalid_buffered = BufferedSurface {
        buffered_output: Some(false),
        ..BufferedSurface::default()
    };
    assert!(to_string(&invalid_buffered).is_err());

    let mut prohibited_buffered = BufferedSurface::default();
    prohibited_buffered
        .additional
        .insert("exposure_bound".into(), Json::from("one chunk"));
    assert!(to_string(&prohibited_buffered).is_err());
}

#[test]
fn v08_integer_decoding_tristate_presence_and_strict_safe_int_helpers() {
    for (token, expected) in [
        ("1", 1u64),
        ("1.0", 1u64),
        ("1e3", 1000u64),
        ("36e5", 3_600_000u64),
        ("1200e-2", 12u64),
    ] {
        let json = format!(r#"{{"id":"test","kind":"test.x","timeout_ms":{token}}}"#);
        let binding: Binding = from_str(&json).unwrap();
        assert_eq!(
            binding.timeout_ms,
            Some(Some(BoundedTimeoutMs::new(expected).unwrap()))
        );
    }
    for token in [
        "0",
        "0e-9999999999999999999",
        "3600001",
        "-1",
        "1.5",
        "12e-1",
        "1e-400",
        "1e-9999999999999999999",
        "1e+9999999999999999999",
        "18446744073709551616",
        r#""1000""#,
        "true",
    ] {
        reject::<Binding>(&format!(
            r#"{{"id":"test","kind":"test.x","timeout_ms":{token}}}"#
        ));
    }

    let rec_base = r#"{"interception_point":"pre_tool_call","mode":"enforce",
        "verdict":{"decision":"allow"},"input_identity":null,"enforced_identity":null,
        "identity_provider":null,
        "composition":{"profile":"sequential/first_deny"},"interceptors_registered":0}"#;
    let rec_absent: InterceptionRecord = from_str(rec_base).unwrap();
    assert_eq!(rec_absent.decided_by, None);
    assert_eq!(rec_absent.interceptors_registered, 0u64);

    let rec_null: InterceptionRecord = from_str(&format!(
        "{},\"decided_by\":null}}",
        rec_base.strip_suffix('}').unwrap()
    ))
    .unwrap();
    assert_eq!(rec_null.decided_by, Some(None));
    let out_null: Value = from_str(&to_string(&rec_null).unwrap()).unwrap();
    assert_eq!(out_null.get("decided_by"), Some(&Value::Null));

    for zero_tok in ["0", "0.0", "0e-9999999999999999999"] {
        let rec_zero: InterceptionRecord = from_str(&format!(
            "{},\"decided_by\":{zero_tok}}}",
            rec_base.strip_suffix('}').unwrap()
        ))
        .unwrap();
        assert_eq!(rec_zero.decided_by, Some(Some(0u64)));
    }
    reject::<InterceptionRecord>(&format!(
        "{},\"decided_by\":-1}}",
        rec_base.strip_suffix('}').unwrap()
    ));

    let cfg_max: RecordsConfig = from_str(r#"{"max_buffered":9007199254740991}"#).unwrap();
    assert_eq!(cfg_max.max_buffered, Some(Some(9_007_199_254_740_991u64)));
    let cfg_sci: RecordsConfig = from_str(r#"{"max_buffered":1e3}"#).unwrap();
    assert_eq!(cfg_sci.max_buffered, Some(Some(1000u64)));
    let cfg_frac: RecordsConfig = from_str(r#"{"max_buffered":1.0}"#).unwrap();
    assert_eq!(cfg_frac.max_buffered, Some(Some(1u64)));
    let cfg_null: RecordsConfig = from_str(r#"{"max_buffered":null}"#).unwrap();
    assert_eq!(cfg_null.max_buffered, Some(None));
    let cfg_absent: RecordsConfig = from_str(r#"{}"#).unwrap();
    assert_eq!(cfg_absent.max_buffered, None);

    // Typed codec range enforcement on BOTH decode and encode (RecordsConfig, Binding, f64).
    reject::<RecordsConfig>(r#"{"max_buffered":0}"#);
    reject::<RecordsConfig>(r#"{"max_buffered":9007199254740992}"#);
    reject::<RecordsConfig>(r#"{"max_buffered":-1}"#);
    let invalid_cfg_zero = RecordsConfig {
        max_buffered: Some(Some(0)),
        additional: BTreeMap::new(),
    };
    assert!(to_string(&invalid_cfg_zero).is_err());
    let invalid_cfg_over = RecordsConfig {
        max_buffered: Some(Some(9_007_199_254_740_992)),
        additional: BTreeMap::new(),
    };
    assert!(to_string(&invalid_cfg_over).is_err());
    assert_eq!(to_string(&cfg_absent).unwrap(), "{}");
    assert_eq!(to_string(&cfg_null).unwrap(), r#"{"max_buffered":null}"#);
    assert_eq!(
        to_string(&cfg_max).unwrap(),
        r#"{"max_buffered":9007199254740991}"#
    );

    // BoundedTimeoutMs rejects 0 and 3600001 on decode and construction (preventing invalid encode).
    assert!(BoundedTimeoutMs::new(0).is_err());
    assert!(BoundedTimeoutMs::new(3_600_001).is_err());
    assert!(BoundedTimeoutMs::try_from(3_600_001).is_err());
    reject::<TimeoutsConfig>(r#"{"interceptor_ms":0}"#);
    reject::<TimeoutsConfig>(r#"{"interceptor_ms":3600001}"#);
    reject::<TimeoutsConfig>(r#"{"approval_resolver_ms":3600001}"#);
    let valid_binding = Binding {
        id: Reference::new("test").unwrap(),
        kind: "com.example.x".into(),
        config: None,
        at: None,
        timeout_ms: Some(Some(BoundedTimeoutMs::new(3_600_000).unwrap())),
        on_error: None,
        additional: BTreeMap::new(),
    };
    assert!(to_string(&valid_binding)
        .unwrap()
        .contains(r#""timeout_ms":3600000"#));

    // f64 @minValue(0) enforced on both decode and encode for ToolResult and Summary.
    reject::<ToolResult>(r#"{"value":null,"is_error":false,"duration_ms":-0.1}"#);
    let neg_tool = ToolResult {
        value: Json::from_raw_str("null").unwrap(),
        is_error: false,
        duration_ms: Some(-0.1),
        additional: BTreeMap::new(),
    };
    assert!(to_string(&neg_tool).is_err());

    reject::<Summary>(r#"{"reason":"completed","duration_seconds":-0.1}"#);
    reject::<Summary>(r#"{"reason":"completed","duration_seconds":1e-400}"#);
    reject::<Summary>(r#"{"reason":"completed","duration_seconds":-1e-400}"#);
    reject::<Summary>(r#"{"reason":"completed","duration_seconds":1e400}"#);
    let neg_summary = Summary {
        reason: SummaryReason::Completed,
        tool_calls: None,
        errors: None,
        duration_seconds: Some(-1.0),
        additional: BTreeMap::new(),
    };
    assert!(to_string(&neg_summary).is_err());
    let zero_summary = Summary {
        reason: SummaryReason::Completed,
        tool_calls: None,
        errors: None,
        duration_seconds: Some(0.0),
        additional: BTreeMap::new(),
    };
    assert!(to_string(&zero_summary).is_ok());

    assert_eq!(parse_strict_safe_int("0"), Ok(0));
    assert_eq!(
        parse_strict_safe_int("9007199254740991"),
        Ok(MAX_SAFE_INTEGER as i64)
    );
    assert_eq!(
        parse_strict_safe_int("-9007199254740991"),
        Ok(-(MAX_SAFE_INTEGER as i64))
    );
    for bad in [
        "9007199254740992",
        "-9007199254740992",
        "18446744073709551616",
        "1.0",
        "1e3",
        "1E3",
        "01",
        "-01",
        "+1",
        "",
    ] {
        assert!(
            parse_strict_safe_int(bad).is_err(),
            "parse_strict_safe_int should reject {bad}"
        );
    }

    assert!(check_raw_safe_integers(
        r#"{"a":9007199254740991,"b":"18446744073709551616","c":1e30}"#
    )
    .is_ok());
    assert!(check_raw_safe_integers(r#"{"config":{"id":9007199254740992}}"#).is_err());
    assert!(check_raw_safe_integers(r#"{"config":{"id":-9007199254740992}}"#).is_err());
    assert!(check_raw_safe_integers(r#"{"config":{"id":18446744073709551616}}"#).is_err());
}

#[test]
fn v08_json_raw_token_preservation_ah_ctk_091_and_helpers() {
    // AH-CTK-091: arbitrary-precision integer tokens survive verbatim through Json / JsonObject / additional.
    let raw_token = "18446744073709551616";
    let request = format!(
        r#"{{"spec":"agent-hooks/0.8","interception_point":"pre_tool_call",
            "timestamp":"2026-10-30T17:00:04+01:00",
            "tool_call":{{"id":"tc-1","name":"lookup","args":{{"bigint":{raw_token},"i64":9007199254740993}},"extra":{raw_token}}}}}"#
    );
    let parsed: PreToolCallRequest = from_str(&request).unwrap();
    assert_eq!(parsed.timestamp.as_str(), "2026-10-30T17:00:04+01:00");
    assert_eq!(parsed.tool_call.args["bigint"].as_raw_str(), raw_token);
    assert_eq!(
        parsed.tool_call.args["i64"].as_raw_str(),
        "9007199254740993"
    );
    assert_eq!(parsed.tool_call.additional["extra"].as_raw_str(), raw_token);
    let emitted = to_string(&parsed).unwrap();
    assert!(emitted.contains(r#""bigint":18446744073709551616"#));
    assert!(emitted.contains(r#""i64":9007199254740993"#));
    assert!(emitted.contains(r#""extra":18446744073709551616"#));
    assert!(emitted.contains(r#""timestamp":"2026-10-30T17:00:04+01:00""#));

    assert_eq!(Json::from(true).as_raw_str(), "true");
    assert_eq!(Json::from(-42i64).to_string(), "-42");
    assert_eq!(Json::from(42u64).as_raw_str(), "42");
    assert_eq!(Json::from("hello").as_raw_str(), r#""hello""#);
    assert_eq!(Json::from("hi".to_owned()), Json::from("hi"));
    let from_val = Json::from_value(&serde_json::json!({"k": [1, 2]})).unwrap();
    assert_eq!(
        from_val.to_value().unwrap(),
        serde_json::json!({"k": [1, 2]})
    );

    let a = Json::from_raw_str("18446744073709551616").unwrap();
    let b = Json::from_raw_str("18446744073709551617").unwrap();
    assert_ne!(a, b);
    // to_value() rejects numbers that cannot be represented losslessly as serde_json::Value.
    assert!(a.to_value().is_err());
    assert!(b.to_value().is_err());
    assert!(a.to_value_lossy().is_ok());
    assert!(Json::from_raw_str("[1, 18446744073709551616]")
        .unwrap()
        .to_value()
        .is_err());
    assert!(
        Json::from_raw_str(r#"{"nested":{"items":[0, 18446744073709551616]}}"#)
            .unwrap()
            .to_value()
            .is_err()
    );
    assert!(Json::from_raw_str("-9223372036854775809")
        .unwrap()
        .to_value()
        .is_err());
    assert!(Json::from_raw_str("9007199254740993.0")
        .unwrap()
        .to_value()
        .is_err());
    assert!(Json::from_raw_str("1e-400").unwrap().to_value().is_err());
    assert!(Json::from_raw_str("1e400").unwrap().to_value().is_err());

    // Fractional precision loss must be rejected by to_value() and allowed by to_value_lossy().
    for lossy_frac in [
        "1.0000000000000000001",
        r#"{"a":[1.0000000000000000001]}"#,
        "0.10000000000000001",
        "0.9007199254740993",
    ] {
        let token = Json::from_raw_str(lossy_frac).unwrap();
        assert!(
            token.to_value().is_err(),
            "to_value() should reject precision-losing token {lossy_frac}"
        );
        assert!(
            token.to_value_lossy().is_ok(),
            "to_value_lossy() should accept {lossy_frac}"
        );
    }

    assert!(
        RawJson::parse_str("0e170141183460469231731687303715884105728")
            .semantically_eq(&RawJson::parse_str("0"))
    );

    // Exact decimals and round-trip-faithful floats are accepted by to_value().
    assert_eq!(
        Json::from_raw_str("0.5").unwrap().to_value().unwrap(),
        serde_json::json!(0.5)
    );
    assert_eq!(
        Json::from_raw_str("1.25").unwrap().to_value().unwrap(),
        serde_json::json!(1.25)
    );
    assert_eq!(
        Json::from_raw_str("1.0").unwrap().to_value().unwrap(),
        serde_json::json!(1.0)
    );
    assert_eq!(
        Json::from_raw_str("0.1").unwrap().to_value().unwrap(),
        serde_json::json!(0.1)
    );
    assert_eq!(
        Json::from_raw_str("1.0000000000000002")
            .unwrap()
            .to_value()
            .unwrap(),
        serde_json::json!(1.0000000000000002f64)
    );
    assert!(Json::from_raw_str("-0.0").unwrap().to_value().is_ok());

    assert_eq!(
        Json::from_raw_str("18446744073709551615")
            .unwrap()
            .to_value()
            .unwrap(),
        serde_json::json!(u64::MAX)
    );
    assert_eq!(
        Json::from_raw_str("-9223372036854775808")
            .unwrap()
            .to_value()
            .unwrap(),
        serde_json::json!(i64::MIN)
    );
    assert_eq!(
        Json::from_raw_str(r#"{"quoted":"18446744073709551616","exact":9007199254740993,"f":1e3}"#)
            .unwrap()
            .to_value()
            .unwrap(),
        serde_json::json!({"quoted": "18446744073709551616", "exact": 9_007_199_254_740_993u64, "f": 1000.0})
    );
}

#[test]
fn v08_public_alias_newtypes_enforce_strict_serde_and_ergonomics() {
    fn nested_array(depth: usize) -> String {
        format!("{}null{}", "[".repeat(depth), "]".repeat(depth))
    }

    // JsonObject: strict duplicate keys, surrogates, depth limit, plus ergonomic map traits.
    reject::<JsonObject>(r#"{"a":1,"\u0061":2}"#);
    reject::<JsonObject>(&format!(r#"{{"deep":{}}}"#, nested_array(127)));
    reject::<JsonObject>(r#"{"s":"\uD800"}"#);
    let mut obj = JsonObject::new();
    obj.insert("k".into(), Json::from(1u64));
    assert_eq!(obj["k"], Json::from(1u64));
    assert_eq!(obj.as_map().len(), 1);
    assert_eq!(to_string(&obj).unwrap(), r#"{"k":1}"#);
    let mut too_deep_obj = JsonObject::new();
    too_deep_obj.insert(
        "deep".into(),
        Json::from_raw_str(&nested_array(127)).unwrap(),
    );
    assert!(to_string(&too_deep_obj).is_err());

    // Extensions: strict duplicate keys, depth limit, AND propertyNames on decode & encode.
    let ext: Extensions = from_str(r#"{"valid_ns":123}"#).unwrap();
    assert_eq!(ext["valid_ns"], Json::from(123u64));
    assert_eq!(to_string(&ext).unwrap(), r#"{"valid_ns":123}"#);
    reject::<Extensions>(r#"{"a":1,"\u0061":2}"#);
    reject::<Extensions>(r#"{"INVALID":1}"#);
    reject::<Extensions>(r#"{"bad-key":1}"#);
    reject::<Extensions>(&format!(r#"{{"deep":{}}}"#, nested_array(127)));
    let mut built_ext = Extensions::new();
    assert!(built_ext.insert("acme_1", Json::from(true)).is_ok());
    assert!(built_ext.insert("BAD-KEY", Json::from(true)).is_err());
    let mut bad_map = BTreeMap::new();
    bad_map.insert("BAD-KEY".into(), Json::from(true));
    assert!(Extensions::try_from(bad_map).is_err());
    let mut too_deep_ext = Extensions::new();
    too_deep_ext
        .insert("deep", Json::from_raw_str(&nested_array(127)).unwrap())
        .unwrap();
    assert!(to_string(&too_deep_ext).is_err());
    // with_extension validates keys immediately via Extensions::insert and cannot create invalid Extensions.
    assert!(PreToolHookResponse::allow()
        .with_extension("BAD-KEY", Json::from(1u64))
        .is_err());
    assert!(PreToolHookResponse::allow()
        .with_extension("valid_key_1", Json::from(1u64))
        .is_ok());

    // VerificationPointers: strict duplicate keys, surrogates, string values.
    let vp: VerificationPointers = from_str(r#"{"audit":"https://example.test"}"#).unwrap();
    assert_eq!(vp["audit"], "https://example.test");
    assert_eq!(
        to_string(&vp).unwrap(),
        r#"{"audit":"https://example.test"}"#
    );
    reject::<VerificationPointers>(r#"{"a":"1","\u0061":"2"}"#);
    reject::<VerificationPointers>(r#"{"a":123}"#);
    reject::<VerificationPointers>(r#"{"a":"\uD800"}"#);

    // BoundedTimeoutMs & TimeoutMs: mathematical integers and 1..=3600000 bounds.
    assert_eq!(from_str::<BoundedTimeoutMs>("1e3").unwrap(), 1000u64);
    assert_eq!(from_str::<BoundedTimeoutMs>("1.0").unwrap(), 1u64);
    assert_eq!(from_str::<BoundedTimeoutMs>("36e5").unwrap(), 3_600_000u64);
    assert_eq!(
        to_string(&BoundedTimeoutMs::new(1000).unwrap()).unwrap(),
        "1000"
    );
    reject::<BoundedTimeoutMs>("0");
    reject::<BoundedTimeoutMs>("3600001");
    reject::<BoundedTimeoutMs>("-1");
    reject::<BoundedTimeoutMs>("1.5");
    assert_eq!(from_str::<TimeoutMs>("null").unwrap(), None);
    assert_eq!(
        from_str::<TimeoutMs>("1e3").unwrap(),
        Some(BoundedTimeoutMs::new(1000).unwrap())
    );
    reject::<TimeoutMs>("0");
    reject::<TimeoutMs>("3600001");
    assert_eq!(to_string(&TimeoutMs::None).unwrap(), "null");

    // Reference: pattern enforcement on direct decode and construction.
    let r: Reference = from_str(r#""valid_ref-1""#).unwrap();
    assert_eq!(r, "valid_ref-1");
    assert_eq!(to_string(&r).unwrap(), r#""valid_ref-1""#);
    reject::<Reference>(r#""0bad""#);
    reject::<Reference>(r#""bad.ref""#);
    reject::<Reference>(r#""\uD800""#);
    assert!(Reference::new("valid_ref").is_ok());
    assert!(Reference::new("BAD").is_err());
}

#[test]
fn v08_enum_helpers_and_open_vs_closed_semantics() {
    assert_eq!(InterceptionPoint::PreToolCall.as_str(), "pre_tool_call");
    assert_eq!(
        InterceptionPoint::from_wire("pre_tool_call"),
        Some(InterceptionPoint::PreToolCall)
    );
    assert_eq!(InterceptionPoint::from_wire("future_point"), None);
    assert!(InterceptionPoint::try_from("future_point").is_err());
    assert_eq!(
        InterceptionPoint::try_from("output").unwrap(),
        InterceptionPoint::Output
    );
    assert_eq!(
        format!("{}", DeclarationErrorCode::InvalidField),
        "declaration_error:invalid_field"
    );

    let known_role = InputRole::from_wire("user");
    assert!(known_role.is_known());
    assert_eq!(known_role, InputRole::User);
    assert_eq!(known_role.as_str(), "user");

    let custom_role = InputRole::from("future_role");
    assert!(!custom_role.is_known());
    assert_eq!(custom_role, InputRole::Other("future_role".into()));
    assert_eq!(custom_role.as_str(), "future_role");
    assert_eq!(custom_role.to_string(), "future_role");

    let open_known = OpenInterceptionPoint::from(InterceptionPoint::Input);
    assert!(open_known.is_known());
    assert_eq!(open_known.as_known(), Some(InterceptionPoint::Input));
    let open_unknown = OpenInterceptionPoint::from_wire("future_point");
    assert!(!open_unknown.is_known());
    assert_eq!(open_unknown.as_known(), None);
}

#[test]
fn v08_depth_duplicate_keys_surrogates_and_floats() {
    fn nested_array(depth: usize) -> String {
        format!("{}null{}", "[".repeat(depth), "]".repeat(depth))
    }

    let mut response = PreToolHookResponse::allow();
    let at_limit = nested_array(125);
    response = response
        .with_extension("sample_depth", Json::from_raw_str(&at_limit).unwrap())
        .unwrap();
    let encoded = to_string(&response).unwrap();
    let decoded: PreToolHookResponse = from_str(&encoded).unwrap();
    assert_eq!(
        decoded.extensions.unwrap()["sample_depth"].as_raw_str(),
        at_limit
    );

    let over_limit = nested_array(126);
    let over_resp = PreToolHookResponse::allow()
        .with_extension("sample_depth", Json::from_raw_str(&over_limit).unwrap())
        .unwrap();
    assert!(to_string(&over_resp).is_err());
    let over_wire = format!(
        r#"{{"verdict":{{"decision":"allow"}},"extensions":{{"sample_depth":{over_limit}}}}}"#
    );
    reject::<PreToolHookResponse>(&over_wire);

    reject::<Json>(r#"{"count":1,"\u0063ount":2}"#);
    reject::<Json>(r#"["\uD800"]"#);
    reject::<Json>(r#"["\uDC00"]"#);
    reject::<Json>(r#"["\uD800\u0000"]"#);

    let subnormal: ToolResult =
        from_str(r#"{"value":null,"is_error":false,"duration_ms":5e-324}"#).unwrap();
    assert_eq!(subnormal.duration_ms, Some(f64::from_bits(1)));
    for token in ["1e400", "1e-400", r#""0.5""#, "null"] {
        reject::<ToolResult>(&format!(
            r#"{{"value":null,"is_error":false,"duration_ms":{token}}}"#
        ));
    }
    for invalid in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let tr = ToolResult {
            value: Json::from_raw_str("null").unwrap(),
            is_error: false,
            duration_ms: Some(invalid),
            additional: BTreeMap::new(),
        };
        assert!(to_string(&tr).is_err());
    }
}

#[test]
fn v08_all_spec_08_examples_round_trip_cleanly() {
    assert!(!json_semantically_eq(
        "9007199254740992",
        "9007199254740993"
    ));
    assert!(!json_semantically_eq(
        "18446744073709551616",
        "18446744073709551617"
    ));
    assert!(!json_semantically_eq("1.0000000000000000001", "1.0"));
    assert!(json_semantically_eq("1000", "1e3"));
    assert!(json_semantically_eq("1.25", "1.2500"));
    assert!(json_semantically_eq("-0.0", "0"));

    let examples_root = spec08_examples_dir();
    let mut count = 0usize;

    for entry in fs::read_dir(&examples_root).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        let category = dir.file_name().unwrap().to_str().unwrap();
        for file in fs::read_dir(&dir).unwrap() {
            let path = file.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let raw = fs::read_to_string(&path).unwrap();
            let actual = match category {
                "AgentContext" => {
                    let via_union = round_trip_raw::<AgentContext>(&raw);
                    assert!(
                        json_semantically_eq(&via_union, &raw),
                        "AgentContext mismatch for {}: {via_union} vs {raw}",
                        path.display()
                    );
                    let expected: Value = from_str(&raw).unwrap();
                    match expected["interception_point"].as_str().unwrap() {
                        "agent_startup" => round_trip_raw::<AgentStartupRequest>(&raw),
                        "input" => round_trip_raw::<InputRequest>(&raw),
                        "pre_model_call" => round_trip_raw::<PreModelCallRequest>(&raw),
                        "post_model_call" => round_trip_raw::<PostModelCallRequest>(&raw),
                        "pre_tool_call" => round_trip_raw::<PreToolCallRequest>(&raw),
                        "post_tool_call" => round_trip_raw::<PostToolCallRequest>(&raw),
                        "output" => round_trip_raw::<OutputRequest>(&raw),
                        "agent_shutdown" => round_trip_raw::<AgentShutdownRequest>(&raw),
                        other => panic!("unexpected interception_point {other}"),
                    }
                }
                "AgentStartupHookResponse" => round_trip_raw::<AgentStartupHookResponse>(&raw),
                "InputHookResponse" => round_trip_raw::<InputHookResponse>(&raw),
                "PreModelHookResponse" => round_trip_raw::<PreModelHookResponse>(&raw),
                "PostModelHookResponse" => round_trip_raw::<PostModelHookResponse>(&raw),
                "PreToolHookResponse" => round_trip_raw::<PreToolHookResponse>(&raw),
                "PostToolHookResponse" => round_trip_raw::<PostToolHookResponse>(&raw),
                "OutputHookResponse" => round_trip_raw::<OutputHookResponse>(&raw),
                "AgentShutdownHookResponse" => round_trip_raw::<AgentShutdownHookResponse>(&raw),
                "ApprovalRequest" => round_trip_raw::<ApprovalRequest>(&raw),
                "ApprovalResolution" => round_trip_raw::<ApprovalResolution>(&raw),
                "HostDeclaration" => round_trip_raw::<HostDeclaration>(&raw),
                "InterceptionRecord" => round_trip_raw::<InterceptionRecord>(&raw),
                "Verdict" => {
                    let stem = path.file_stem().unwrap().to_str().unwrap();
                    match stem {
                        s if s.starts_with("allow") => round_trip_raw::<AllowVerdict>(&raw),
                        s if s.starts_with("deny") => round_trip_raw::<DenyVerdict>(&raw),
                        "transform-input" => round_trip_raw::<InputTransformVerdict>(&raw),
                        "transform-messages" => round_trip_raw::<PreModelTransformVerdict>(&raw),
                        "transform-response" => round_trip_raw::<PostModelTransformVerdict>(&raw),
                        "transform-tool-args" => round_trip_raw::<PreToolTransformVerdict>(&raw),
                        "transform-tool-result" => round_trip_raw::<PostToolTransformVerdict>(&raw),
                        "transform-output" => round_trip_raw::<OutputTransformVerdict>(&raw),
                        other => panic!("unhandled verdict example {other}"),
                    }
                }
                other => panic!("unhandled example directory {other}"),
            };
            assert!(
                json_semantically_eq(&actual, &raw),
                "round-trip mismatch for {}: {actual} vs {raw}",
                path.display()
            );
            count += 1;
        }
    }

    assert_eq!(
        count, 59,
        "expected all 59 spec/0.8 example fixtures to be verified"
    );
}
