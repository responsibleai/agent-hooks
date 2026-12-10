// Copyright (c) Microsoft. All rights reserved.

use agent_hooks::contracts::draft::*;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{from_str, to_string, Value};
use std::io;

mod common;

fn round_trip<T: DeserializeOwned + Serialize>(json: &str) -> Value {
    let value: T = from_str(json).unwrap();
    from_str(&to_string(&value).unwrap()).unwrap()
}

fn reject<T: DeserializeOwned>(json: &str) {
    assert!(from_str::<T>(json).is_err(), "unexpectedly accepted {json}");
}

#[test]
fn draft_only_codec_schema_roots_and_paired_hook_traits() {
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
fn draft_only_codec_surface_uses_exact_optional_boolean_tag() {
    fn declaration(surface: &str) -> String {
        format!(r#"{{"spec":"agent-hooks/draft","bindings":[],"surface":{surface}}}"#)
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
    let mut buffered: BufferedSurface = from_str(r#"{"buffered_output":true}"#).unwrap();
    buffered
        .additional
        .insert("exposure_bound".into(), "null".parse().unwrap());
    assert!(to_string(&buffered).is_err());
}

#[test]
fn draft_only_codec_required_nullable_identity_and_host_liftable_deny() {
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
    let unresolved = r#"{"context_identity":null,"outcome":"unresolved","extra":true}"#;
    assert_eq!(round_trip::<ApprovalResolution>(unresolved)["extra"], true);
    let mut resolution: UnresolvedResolution = from_str(unresolved).unwrap();
    resolution
        .additional
        .insert("verdict".into(), "null".parse().unwrap());
    assert!(to_string(&resolution).is_err());
    for wire in [
        r#"{"outcome":"unresolved"}"#,
        r#"{"context_identity":null}"#,
        r#"{"context_identity":null,"outcome":null}"#,
        r#"{"context_identity":null,"outcome":"Unresolved"}"#,
        r#"{"context_identity":null,"outcome":"unresolved","outcome":"unresolved"}"#,
        r#"{"context_identity":null,"outcome":"unresolved","verdict":null}"#,
        r#"{"context_identity":null,"outcome":"unresolved","verdict":{"decision":"deny"}}"#,
        r#"{"context_identity":null,"outcome":"approve","verdict":{"decision":"deny"}}"#,
    ] {
        reject::<ApprovalResolution>(wire);
    }
}

#[test]
fn draft_only_codec_presence_distinguishes_empty_false_zero_and_null() {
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
fn draft_only_pre_tool_fixture_preserves_open_members_and_validates_the_selector() {
    let pre_tool = common::spec_file(
        agent_hooks::SpecVersion::Draft,
        "schema/examples/AgentContext/pre-tool-call.json",
    );
    assert_eq!(
        round_trip::<PreToolCallRequest>(&pre_tool)["tool_call"]["id"],
        "search-001"
    );
    let extended = pre_tool.replace(
        r#""name": "search_documents","#,
        r#""name": "search_documents", "tool_extra": 9007199254740993,"#,
    );
    let open: AgentContext = from_str(&extended).unwrap();
    assert!(to_string(&open)
        .unwrap()
        .contains(r#""tool_extra":9007199254740993"#));
    let request: PreToolCallRequest = from_str(&extended).unwrap();
    assert_eq!(
        request.tool_call.additional["tool_extra"].as_str(),
        "9007199254740993"
    );
    assert!(to_string(&request)
        .unwrap()
        .contains(r#""tool_extra":9007199254740993"#));
    let unknown_point = pre_tool.replace(r#""pre_tool_call""#, r#""future_point""#);
    reject::<AgentContext>(&unknown_point);
    reject::<PreToolCallRequest>(&unknown_point);
    let timestamp = r#""timestamp": "2026-10-30T16:00:04Z","#;
    let original_spelling = "2026-10-30T17:00:04+01:00";
    let offset = pre_tool.replace(
        timestamp,
        &format!(r#""timestamp": "{original_spelling}","#),
    );
    let typed: PreToolCallRequest = from_str(&offset).unwrap();
    assert_eq!(typed.timestamp.0, original_spelling);
    assert_eq!(
        round_trip::<PreToolCallRequest>(&offset)["timestamp"],
        original_spelling,
    );
    reject::<PreToolCallRequest>(&pre_tool.replace(timestamp, ""));
    reject::<PreToolCallRequest>(&pre_tool.replace(
        timestamp,
        r#""timestamp": "2026-10-30T16:00:04Z", "\u0074imestamp": "2026-10-30T16:00:04Z","#,
    ));
    reject::<PreToolCallRequest>(&format!("{pre_tool}{{}}"));
}

#[test]
fn draft_only_codec_open_models_preserve_transform_members() {
    let mut open: ToolCall = from_str(r#"{"id":"call","name":"read","args":{}}"#).unwrap();
    open.additional
        .insert("content_hash".into(), "true".parse().unwrap());
    assert!(
        to_string(&open).is_err(),
        "known keys cannot enter via additional"
    );
    reject::<ToolCall>(r#"{"id":"call","name":"read","args":{"x":1,"\u0078":2}}"#);
    reject::<ToolCall>(r#"{"id":"call","name":"read","args":{},"unknown":0,"unknown":1}"#);
    let response = r#"{"envelope_extra":true,"verdict":{"decision":"transform","verdict_extra":null,
        "transform":{"wrapper_extra":0,"input":{"role":"future_role","content":null,"extra":false}}}}"#;
    assert_eq!(
        round_trip::<InputHookResponse>(response),
        from_str::<Value>(response).unwrap()
    );
    reject::<Input>(r#"{"role":"user"}"#);
}

#[test]
fn draft_only_codec_open_value_sets_preserve_unknown_strings() {
    assert_eq!(from_str::<InputRole>(r#""user""#).unwrap(), InputRole::User);
    let role = from_str::<InputRole>(r#""future_role""#).unwrap();
    assert_eq!(role, InputRole::Other("future_role".into()));
    assert_eq!(to_string(&role).unwrap(), r#""future_role""#);

    assert_eq!(
        from_str::<OpenInterceptionPoint>(r#""pre_tool_call""#).unwrap(),
        OpenInterceptionPoint::PreToolCall
    );
    let point = from_str::<OpenInterceptionPoint>(r#""future_point""#).unwrap();
    assert_eq!(point, OpenInterceptionPoint::Other("future_point".into()));
    assert_eq!(to_string(&point).unwrap(), r#""future_point""#);
    reject::<InterceptionPoint>(r#""future_point""#);
    reject::<InputRole>("1");
    reject::<OpenInterceptionPoint>("null");
}

#[test]
fn draft_only_codec_hook_specific_verdicts_and_exact_wire_strings() {
    let transform = r#"{"verdict":{"transform":{"args":{}},"decision":"transform"}}"#;
    assert_eq!(
        round_trip::<PreToolHookResponse>(transform)["verdict"]["decision"],
        "transform"
    );
    reject::<AgentStartupHookResponse>(transform);
    reject::<AgentShutdownHookResponse>(transform);
    for wire in [
        r#"{"verdict":{"decision":"transform"}}"#,
        r#"{"verdict":{"decision":"allow","\u0064ecision":"deny"}}"#,
        r#"{"verdict":{"decision":false}}"#,
        r#"{"verdict":{"decision":"Allow"}}"#,
        r#"{"verdict":{"decision":"future_decision"}}"#,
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
fn draft_only_codec_integer_precision_fractional_exponents() {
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
}

#[test]
fn draft_only_codec_raw_json_strings_depth_and_finite_floats() {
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
    let deep = nested_json_array(128);
    assert!(deep.parse::<Json>().is_err());
}

fn nested_json_array(depth: usize) -> String {
    format!("{}null{}", "[".repeat(depth), "]".repeat(depth))
}

#[test]
fn draft_only_codec_counts_opaque_json_depth_in_the_whole_response() {
    let mut response: PreToolHookResponse =
        from_str(r#"{"verdict":{"decision":"allow"}}"#).unwrap();
    let at_limit = nested_json_array(125);
    response.extensions = Some(Extensions(
        [("sample_depth".into(), at_limit.parse().unwrap())].into(),
    ));
    let encoded = to_string(&response).unwrap();
    let decoded: PreToolHookResponse = from_str(&encoded).unwrap();
    assert_eq!(
        decoded.extensions.unwrap().0["sample_depth"].as_str(),
        at_limit
    );

    let over_limit = nested_json_array(126);
    response
        .extensions
        .as_mut()
        .unwrap()
        .0
        .insert("sample_depth".into(), over_limit.parse().unwrap());
    let wire = format!(
        r#"{{"verdict":{{"decision":"allow"}},"extensions":{{"sample_depth":{over_limit}}}}}"#
    );
    let message = "draft contract JSON recursion limit exceeded";
    assert!(from_str::<PreToolHookResponse>(&wire)
        .unwrap_err()
        .to_string()
        .contains(message));
    assert_eq!(to_string(&response).unwrap_err().to_string(), message);
}

#[test]
fn draft_only_codec_counts_array_depth_but_not_the_flattened_map() {
    let mut request: PreModelCallRequest = from_str(concat!(
        r#"{"spec":"agent-hooks/draft","interception_point":"pre_model_call","#,
        r#""timestamp":"2026-10-30T16:00:04Z","model":{"id":"sample"},"messages":[{"role":"user","content":null}]}"#
    ))
    .unwrap();
    let at_limit = nested_json_array(124);
    request.messages[0]
        .additional
        .insert("sample".into(), at_limit.parse().unwrap());
    let decoded: PreModelCallRequest = from_str(&to_string(&request).unwrap()).unwrap();
    assert_eq!(decoded.messages[0].additional["sample"].as_str(), at_limit);

    request.messages[0]
        .additional
        .insert("sample".into(), nested_json_array(125).parse().unwrap());
    assert_eq!(
        to_string(&request).unwrap_err().to_string(),
        "draft contract JSON recursion limit exceeded"
    );
}

#[test]
fn draft_only_codec_requires_unique_keys_in_opaque_json() {
    let duplicate = r#"{"items":[{"count":1,"\u0063ount":2}]}"#;
    assert_eq!(
        duplicate.parse::<Json>().unwrap_err().to_string(),
        "duplicate draft contract field"
    );
    reject::<Json>(duplicate);
    for response in [
        format!(r#"{{"verdict":{{"decision":"allow"}},"extensions":{{"sample":{duplicate}}}}}"#),
        format!(
            r#"{{"verdict":{{"decision":"transform","transform":{{"args":{{"sample":{duplicate}}}}}}}}}"#
        ),
    ] {
        let error = from_str::<PreToolHookResponse>(&response).unwrap_err();
        assert!(error.to_string().contains("duplicate draft contract field"));
    }

    let distinct = r#"{"items":[{"count":18446744073709551616},{"count":1e400}],"label":"count:"}"#;
    assert_eq!(distinct.parse::<Json>().unwrap().as_str(), distinct);
    let response =
        format!(r#"{{"verdict":{{"decision":"allow"}},"extensions":{{"sample":{distinct}}}}}"#);
    let response = from_str::<PreToolHookResponse>(&response).unwrap();
    assert!(to_string(&response).unwrap().contains(distinct));
}
