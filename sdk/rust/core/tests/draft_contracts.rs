// Copyright (c) Microsoft. All rights reserved.

use agent_hooks::contracts::draft::*;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{from_str, to_string, Value};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

const PRE_TOOL: &str =
    include_str!("../../../../spec/draft/schema/examples/AgentContext/pre-tool-call.json");

fn round_trip<T: DeserializeOwned + Serialize>(json: &str) -> Value {
    let value: T = from_str(json).unwrap();
    from_str(&to_string(&value).unwrap()).unwrap()
}

fn reject<T: DeserializeOwned>(json: &str) {
    assert!(from_str::<T>(json).is_err(), "unexpectedly accepted {json}");
}

#[test]
fn draft_schema_roots_and_paired_hook_traits() {
    fn wire<T: DeserializeOwned + Serialize>() {}
    macro_rules! roots {
        ($($root:ident),+ $(,)?) => {{
            $(wire::<$root>();)+
            assert_eq!(SCHEMA_ROOTS, &[$(stringify!($root)),+]);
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

    struct RejectingHooks;
    macro_rules! hook {
        ($trait:ident, $method:ident, $request:ty, $response:ty) => {
            #[async_trait::async_trait]
            impl $trait for RejectingHooks {
                type Error = io::Error;
                async fn $method(&self, _: $request) -> Result<$response, Self::Error> {
                    Err(io::Error::other("test signature witness"))
                }
            }
        };
    }
    hook!(
        AgentStartupHook,
        agent_startup,
        AgentStartupRequest,
        AgentStartupHookResponse
    );
    hook!(InputHook, input, InputRequest, InputHookResponse);
    hook!(
        PreModelCallHook,
        pre_model_call,
        PreModelCallRequest,
        PreModelHookResponse
    );
    hook!(
        PostModelCallHook,
        post_model_call,
        PostModelCallRequest,
        PostModelHookResponse
    );
    hook!(
        PreToolCallHook,
        pre_tool_call,
        PreToolCallRequest,
        PreToolHookResponse
    );
    hook!(
        PostToolCallHook,
        post_tool_call,
        PostToolCallRequest,
        PostToolHookResponse
    );
    hook!(OutputHook, output, OutputRequest, OutputHookResponse);
    hook!(
        AgentShutdownHook,
        agent_shutdown,
        AgentShutdownRequest,
        AgentShutdownHookResponse
    );
    hook!(
        ApprovalResolver,
        resolve,
        ApprovalRequest,
        ApprovalResolution
    );

    fn combined<T: Interceptor + ApprovalResolver>(_: &T) {}
    combined(&RejectingHooks);
}

#[test]
fn draft_surface_uses_exact_optional_boolean_tag() {
    fn declaration(surface: &str) -> String {
        format!(r#"{{"spec":"agent-hooks/draft","bindings":[],"surface":{surface}}}"#)
    }
    for (wire, present) in [
        (r#"{"capabilities":[]}"#, false),
        (r#"{"capabilities":[],"buffered_output":true}"#, true),
        (
            r#"{"exposure_bound":"one chunk","buffered_output":false}"#,
            true,
        ),
    ] {
        let output = round_trip::<HostDeclaration>(&declaration(wire));
        assert_eq!(output["surface"], from_str::<Value>(wire).unwrap());
        assert_eq!(output["surface"].get("buffered_output").is_some(), present);
    }
    for wire in [
        r#"{"buffered_output":true,"exposure_bound":"one chunk"}"#,
        r#"{"exposure_bound":"one chunk"}"#,
        r#"{"buffered_output":false}"#,
        r#"{"buffered_output":null}"#,
        r#"{"buffered_output":"true"}"#,
        r#"{"buffered_output":0}"#,
        r#"{"extra":true}"#,
        r#"{"extra":true,"buffered_output":true}"#,
        r#"{"exposure_bound":"one chunk","extra":true,"buffered_output":false}"#,
        r#"{"buffered_output":true,"\u0062uffered_output":true}"#,
    ] {
        reject::<HostDeclaration>(&declaration(wire));
    }
}

#[test]
fn draft_required_nullable_identity_and_host_liftable_deny() {
    for identity in ["null", r#""opaque:identity""#] {
        let request = format!(
            r#"{{"context_identity":{identity},"interception_point":"pre_tool_call",
                "verdict":{{"reason":"host_error:interceptor_timeout",
                            "approval":{{}},"decision":"deny",
                            "vendor.client":18446744073709551616}}}}"#
        );
        let parsed: ApprovalRequest = from_str(&request).unwrap();
        assert_eq!(
            parsed.verdict.additional["vendor.client"].as_str(),
            "18446744073709551616"
        );
        let emitted = to_string(&parsed).unwrap();
        assert!(emitted.contains(r#""reason":"host_error:interceptor_timeout""#));
        assert!(emitted.contains(&format!(r#""context_identity":{identity}"#)));
        assert!(emitted.contains(r#""approval":{}"#));
        let resolution = format!(
            r#"{{"context_identity":{identity},"verdict":{{"decision":"allow"}},"outcome":"approve"}}"#
        );
        let output = round_trip::<ApprovalResolution>(&resolution);
        assert_eq!(
            output["context_identity"],
            from_str::<Value>(identity).unwrap()
        );
    }
    reject::<ApprovalRequest>(
        r#"{"interception_point":"pre_tool_call","verdict":{"decision":"deny"}}"#,
    );
    reject::<ApprovalRequest>(
        r#"{"context_identity":false,"interception_point":"pre_tool_call","verdict":{"decision":"deny"}}"#,
    );
    for wire in [
        r#"{"outcome":"unresolved"}"#,
        r#"{"context_identity":null}"#,
        r#"{"context_identity":null,"outcome":null}"#,
        r#"{"context_identity":null,"outcome":"Unresolved"}"#,
        r#"{"context_identity":null,"outcome":"unresolved","outcome":"unresolved"}"#,
        r#"{"context_identity":null,"outcome":"unresolved","verdict":{"decision":"deny"}}"#,
        r#"{"context_identity":null,"outcome":"approve","verdict":{"decision":"deny"}}"#,
    ] {
        reject::<ApprovalResolution>(wire);
    }
}

#[test]
fn draft_presence_distinguishes_empty_false_zero_and_null() {
    let absent = round_trip::<DenyVerdict>(r#"{"decision":"deny","message":""}"#);
    assert_eq!(absent["message"], "");
    assert!(absent.get("approval").is_none());
    let empty = round_trip::<DenyVerdict>(r#"{"decision":"deny","approval":{}}"#);
    assert_eq!(empty["approval"], serde_json::json!({}));
    reject::<DenyVerdict>(r#"{"decision":"deny","approval":null}"#);

    let record = r#"{"interception_point":"pre_tool_call","mode":"enforce",
        "verdict":{"decision":"allow"},"input_identity":null,"enforced_identity":null,
        "identity_provider":null,
        "composition":{"profile":"sequential/first_deny"},"interceptors_registered":0}"#;
    for (fields, expected) in [
        ("", None),
        (r#","decided_by":null"#, Some(Value::Null)),
        (
            r#","decided_by":0,"fold_truncated":false"#,
            Some(Value::from(0)),
        ),
    ] {
        let text = format!("{}{fields}}}", record.strip_suffix('}').unwrap());
        let value: InterceptionRecord = from_str(&text).unwrap();
        assert_eq!(value.interceptors_registered.as_str(), "0");
        let output: Value = from_str(&to_string(&value).unwrap()).unwrap();
        assert_eq!(output.get("decided_by"), expected.as_ref());
        if value.fold_truncated.is_some() {
            assert_eq!(output["fold_truncated"], false);
        }
    }
    let bound = round_trip::<HostDeclaration>(
        r#"{"spec":"agent-hooks/draft","bindings":[{"id":"test","kind":"test.x","timeout_ms":null}]}"#,
    );
    assert_eq!(bound["bindings"][0].get("timeout_ms"), Some(&Value::Null));
    assert_eq!(
        from_str::<BoundedTimeoutMs>("1e3").unwrap().0.as_str(),
        "1e3"
    );
}

#[test]
fn draft_closed_projections_and_open_payloads() {
    assert_eq!(
        round_trip::<PreToolCallRequest>(PRE_TOOL)["tool_call"]["id"],
        "search-001"
    );
    let extended = PRE_TOOL.replace(
        r#""name": "search_documents","#,
        r#""name": "search_documents", "tool_extra": 9007199254740993,"#,
    );
    let open: AgentContext = from_str(&extended).unwrap();
    assert!(to_string(&open)
        .unwrap()
        .contains(r#""tool_extra":9007199254740993"#));
    reject::<PreToolCallRequest>(&extended);
    let timestamp = r#""timestamp": "2026-10-30T16:00:04Z","#;
    reject::<PreToolCallRequest>(&PRE_TOOL.replace(timestamp, ""));
    reject::<PreToolCallRequest>(&PRE_TOOL.replace(
        timestamp,
        r#""timestamp": "2026-10-30T16:00:04Z", "\u0074imestamp": "2026-10-30T16:00:04Z","#,
    ));

    let mut open: ToolCall = from_str(r#"{"id":"call","name":"read","args":{}}"#).unwrap();
    open.additional
        .insert("content_hash".into(), "true".parse().unwrap());
    assert!(
        to_string(&open).is_err(),
        "known keys cannot enter via additional"
    );
    reject::<ToolCall>(r#"{"id":"call","name":"read","args":{"x":1,"\u0078":2}}"#);
    reject::<ToolCall>(r#"{"id":"call","name":"read","args":{},"unknown":0,"unknown":1}"#);
    let response = round_trip::<InputHookResponse>(
        r#"{"verdict":{"transform":{"input":{"role":"user","content":null,"extra":false}},
           "decision":"transform"}}"#,
    );
    assert_eq!(response["verdict"]["transform"]["input"]["extra"], false);
    reject::<Input>(r#"{"role":"user"}"#);
}

#[test]
fn draft_hook_specific_verdicts_and_exact_wire_strings() {
    let transform = r#"{"verdict":{"transform":{"args":{}},"decision":"transform"}}"#;
    assert_eq!(
        round_trip::<PreToolHookResponse>(transform)["verdict"]["decision"],
        "transform"
    );
    reject::<AgentStartupHookResponse>(transform);
    reject::<AgentShutdownHookResponse>(transform);
    for wire in [
        r#"{"verdict":{"decision":"allow","extra":null}}"#,
        r#"{"verdict":{"decision":"deny","extra":null}}"#,
        r#"{"verdict":{"decision":"transform","transform":{"args":{}},"extra":null}}"#,
        r#"{"verdict":{"decision":"transform"}}"#,
        r#"{"verdict":{"decision":"allow","\u0064ecision":"deny"}}"#,
        r#"{"verdict":{"decision":false}}"#,
        r#"{"verdict":{"decision":"Allow"}}"#,
        r#"{"verdict":{"decision":"allow"},"extra":true}"#,
    ] {
        reject::<PreToolHookResponse>(wire);
    }
    let error = DeclarationErrorCode::UnknownField;
    assert_eq!(
        to_string(&error).unwrap(),
        r#""declaration_error:unknown_field""#
    );
    reject::<DeclarationErrorCode>(r#""UnknownField""#);
}

#[test]
fn draft_integer_precision_fractional_exponents_and_frames() {
    for token in [
        "0",
        "9007199254740993",
        "18446744073709551616",
        "1.0",
        "1e3",
        "-1200e-2",
        "0e-9999999999999999999",
        "1e+9999999999999999999",
    ] {
        let integer: Integer = from_str(token).unwrap();
        assert_eq!(integer.as_str(), token);
        assert_eq!(to_string(&integer).unwrap(), token);
        let json = format!(r#"{{"id":"test","kind":"test.x","timeout_ms":{token}}}"#);
        let binding: Binding = from_str(&json).unwrap();
        assert_eq!(
            binding
                .timeout_ms
                .as_ref()
                .unwrap()
                .0
                .as_ref()
                .unwrap()
                .0
                .as_str(),
            token
        );
        assert!(to_string(&binding)
            .unwrap()
            .contains(&format!(r#""timeout_ms":{token}"#)));
    }
    for token in [
        "1e-400",
        "1.0001",
        "12e-1",
        "1e-9999999999999999999",
        "null",
        "true",
        r#""1""#,
        "01",
        "1 0",
        "1.",
    ] {
        reject::<Integer>(token);
        assert!(token.parse::<Integer>().is_err());
    }
    reject::<PreToolCallRequest>(&format!("{PRE_TOOL}{{}}"));
}

#[test]
fn draft_raw_json_strings_depth_and_finite_floats() {
    let raw = r#"{"nested":["\uD83D\uDE00",18446744073709551616,"\\uD800"]}"#;
    assert_eq!(raw.parse::<Json>().unwrap().as_str(), raw);
    let text = format!(r#"{{"value":{raw},"is_error":false,"duration_ms":0.5}}"#);
    let mut result: ToolResult = from_str(&text).unwrap();
    assert_eq!(result.value.as_str(), raw);
    assert_eq!(result.duration_ms, Some(0.5));
    let encoded = to_string(&result).unwrap();
    assert!(encoded.contains(raw));
    for invalid in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        result.duration_ms = Some(invalid);
        assert!(to_string(&result).is_err());
    }
    let subnormal: ToolResult =
        from_str(r#"{"value":null,"is_error":false,"duration_ms":5e-324}"#).unwrap();
    assert_eq!(subnormal.duration_ms, Some(f64::from_bits(1)));
    for token in ["1e400", "1e-400", r#""0.5""#, "null"] {
        reject::<ToolResult>(&format!(
            r#"{{"value":null,"is_error":false,"duration_ms":{token}}}"#
        ));
    }
    for raw in [
        r#"{"nested":["\uD800"]}"#,
        r#"["\uDC00"]"#,
        r#"["\uD800\u0000"]"#,
        r#"["\q"]"#,
    ] {
        assert!(raw.parse::<Json>().is_err());
        reject::<ToolResult>(&format!(r#"{{"value":{raw},"is_error":false}}"#));
    }
    let invalid_utf8 = b"{\"is_error\":false,\"value\":[\"\xff\"]}";
    assert!(serde_json::from_slice::<ToolResult>(invalid_utf8).is_err());
    let deep = format!("{}null{}", "[".repeat(128), "]".repeat(128));
    assert!(deep.parse::<Json>().is_err());
}

#[test]
#[ignore = "explicit managed wire gate; requires AGENT_HOOKS_WIRE_OUT"]
fn draft_generated_wire_export() -> Result<(), Box<dyn std::error::Error>> {
    let directory = PathBuf::from(
        std::env::var_os("AGENT_HOOKS_WIRE_OUT")
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                io::Error::other("AGENT_HOOKS_WIRE_OUT must name the fixture directory")
            })?,
    );
    let request: PreToolCallRequest = from_str(PRE_TOOL)?;
    let allow = PreToolHookResponse {
        verdict: AllowVerdict {
            decision: LiteralAllow,
            reason: None,
            message: None,
            warnings: None,
            evidence: None,
            result_labels: None,
        }
        .into(),
        extensions: None,
    };
    let deny = PreToolHookResponse {
        verdict: DenyVerdict {
            decision: LiteralDeny,
            reason: Some("example:document_access_denied".into()),
            message: None,
            warnings: None,
            evidence: None,
            result_labels: None,
            approval: None,
        }
        .into(),
        extensions: None,
    };
    let transform = PreToolHookResponse {
        verdict: TransformVerdictPreToolHookTransform {
            decision: LiteralTransform,
            reason: None,
            message: None,
            warnings: None,
            evidence: None,
            result_labels: None,
            transform: PreToolHookTransform {
                args: JsonObject(BTreeMap::from([(
                    "collection".into(),
                    r#""public""#.parse()?,
                )])),
            },
        }
        .into(),
        extensions: None,
    };
    let manifest = [
        ("rust-request.json", serde_json::to_vec(&request)?),
        ("rust-allow.json", serde_json::to_vec(&allow)?),
        ("rust-deny.json", serde_json::to_vec(&deny)?),
        ("rust-transform.json", serde_json::to_vec(&transform)?),
    ];
    for (name, bytes) in manifest {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        options.open(directory.join(name))?.write_all(&bytes)?;
    }
    Ok(())
}
