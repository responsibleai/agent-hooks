// Copyright (c) Microsoft. All rights reserved.

use agent_hooks::v08::*;
use std::fs;
use std::path::{Path, PathBuf};

fn spec08_examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/0.8/schema/examples")
}

fn assert_has_error(
    result: Result<(), Vec<ValidationError>>,
    expected_pointer: &str,
    expected_code: &str,
) {
    let errors = result.expect_err("expected validation failure");
    assert!(
        errors
            .iter()
            .any(|e| e.pointer == expected_pointer && e.code == expected_code),
        "expected error ({expected_pointer:?}, {expected_code:?}), got {errors:?}"
    );
}

#[test]
fn v08_validate_all_spec_08_example_fixtures() {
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
            if category == "Verdict" {
                let stem = path.file_stem().unwrap().to_str().unwrap();
                let wrapped = format!(r#"{{"verdict":{raw}}}"#);
                let root = match stem {
                    "transform-input" => SchemaRoot::InputHookResponse,
                    "transform-messages" => SchemaRoot::PreModelHookResponse,
                    "transform-response" => SchemaRoot::PostModelHookResponse,
                    "transform-tool-args" => SchemaRoot::PreToolHookResponse,
                    "transform-tool-result" => SchemaRoot::PostToolHookResponse,
                    "transform-output" => SchemaRoot::OutputHookResponse,
                    _ => SchemaRoot::PreToolHookResponse,
                };
                validate_wire_json(root, &wrapped)
                    .unwrap_or_else(|e| panic!("{} failed validation: {e:?}", path.display()));
            } else {
                let root = SchemaRoot::from_name(category)
                    .unwrap_or_else(|| panic!("missing SchemaRoot for {category}"));
                validate_wire_json(root, &raw)
                    .unwrap_or_else(|e| panic!("{} failed validation: {e:?}", path.display()));
                if root == SchemaRoot::AgentContext {
                    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
                    let point = InterceptionPoint::from_wire(
                        parsed["interception_point"].as_str().unwrap(),
                    )
                    .unwrap();
                    validate_wire_json(point.metadata().schema_root, &raw).unwrap_or_else(|e| {
                        panic!("{} failed point request validation: {e:?}", path.display())
                    });
                }
            }
            count += 1;
        }
    }

    assert_eq!(
        count, 59,
        "expected all 59 spec/0.8 example fixtures to validate"
    );
}

#[test]
fn v08_validate_structural_guards_duplicates_surrogates_and_depth() {
    assert_has_error(
        validate_wire_json(SchemaRoot::PreToolHookResponse, "{not json"),
        "",
        "json_syntax",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::PreToolHookResponse,
            r#"{"verdict":{"decision":"allow","\u0064ecision":"deny"}}"#,
        ),
        "",
        "duplicate_key",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::PreToolHookResponse,
            r#"{"verdict":{"decision":"allow","message":"\uD800"}}"#,
        ),
        "",
        "unicode",
    );
    let deep = format!(
        r#"{{"verdict":{{"decision":"allow"}},"extensions":{{"a":{}null{}}}}}"#,
        "[".repeat(126),
        "]".repeat(126)
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::PreToolHookResponse, &deep),
        "",
        "max_depth",
    );
}

#[test]
fn v08_validate_integer_and_float_bounds_without_precision_loss() {
    for (token, ok) in [
        ("null", true),
        ("1", true),
        ("1.0", true),
        ("36e5", true),
        ("3600000", true),
        ("0", false),
        ("-5", false),
        ("3600001", false),
        ("1.000000000000000000000000001", false),
        ("1e1000000000", false),
    ] {
        let json = format!(
            r#"{{"spec":"agent-hooks/0.8","bindings":[],"configuration":{{"timeouts":{{"interceptor_ms":{token}}}}}}}"#
        );
        assert_eq!(
            validate_wire_json(SchemaRoot::HostDeclaration, &json).is_ok(),
            ok,
            "unexpected timeout_ms validation for {token}"
        );
    }

    let huge = "9".repeat(100_000);
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            &format!(
                r#"{{"spec":"agent-hooks/0.8","bindings":[],"configuration":{{"timeouts":{{"interceptor_ms":{huge}}}}}}}"#
            ),
        ),
        "/configuration/timeouts/interceptor_ms",
        "maximum",
    );

    for (token, expected_err) in [
        ("null", None),
        ("1", None),
        ("9007199254740991", None),
        ("0", Some("minimum")),
        ("-1", Some("minimum")),
        ("9007199254740992", Some("maximum")),
        ("1.5", Some("type")),
    ] {
        let json = format!(
            r#"{{"spec":"agent-hooks/0.8","bindings":[],"configuration":{{"records":{{"max_buffered":{token}}}}}}}"#
        );
        let res = validate_wire_json(SchemaRoot::HostDeclaration, &json);
        match expected_err {
            None => assert!(res.is_ok(), "max_buffered={token} should pass, got {res:?}"),
            Some(code) => assert_has_error(res, "/configuration/records/max_buffered", code),
        }
    }

    let rec_prefix = r#"{"interception_point":"pre_tool_call","mode":"enforce","verdict":{"decision":"allow"},"input_identity":null,"enforced_identity":null,"identity_provider":null,"composition":{"profile":"sequential/first_deny"},"interceptors_registered":1"#;
    assert!(validate_wire_json(
        SchemaRoot::InterceptionRecord,
        &format!(r#"{rec_prefix},"decided_by":0}}"#)
    )
    .is_ok());
    assert!(validate_wire_json(
        SchemaRoot::InterceptionRecord,
        &format!(r#"{rec_prefix},"decided_by":null}}"#)
    )
    .is_ok());
    assert_has_error(
        validate_wire_json(
            SchemaRoot::InterceptionRecord,
            &format!(r#"{rec_prefix},"decided_by":-1}}"#),
        ),
        "/decided_by",
        "minimum",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::InterceptionRecord,
            &format!(r#"{rec_prefix},"decided_by":0.5}}"#),
        ),
        "/decided_by",
        "type",
    );

    let post_tool = |dur: &str| {
        format!(
            r#"{{"spec":"agent-hooks/0.8","interception_point":"post_tool_call","timestamp":"2026-10-30T16:00:04Z","tool_call":{{"id":"1","name":"t","args":{{}}}},"tool_result":{{"value":null,"is_error":false,"duration_ms":{dur}}}}}"#
        )
    };
    assert!(validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("0")).is_ok());
    assert!(validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("-0.0")).is_ok());
    assert!(validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("5e-324")).is_ok());
    assert!(validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("1e-400")).is_ok());
    assert!(validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("1e400")).is_ok());
    assert_has_error(
        validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("-0.0001")),
        "/tool_result/duration_ms",
        "minimum",
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("-1e-400")),
        "/tool_result/duration_ms",
        "minimum",
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool("-1e400")),
        "/tool_result/duration_ms",
        "minimum",
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::PostToolCallRequest, &post_tool(r#""1e-400""#)),
        "/tool_result/duration_ms",
        "type",
    );

    // Raw schema validation on duration_seconds uses exact decimal representation
    // rather than f64 representability (1e-400 > 0 passes; -1e-400 < 0 fails with minimum).
    let shutdown = |dur: &str| {
        format!(
            r#"{{"spec":"agent-hooks/0.8","interception_point":"agent_shutdown","timestamp":"2026-10-30T16:00:04Z","summary":{{"reason":"completed","duration_seconds":{dur}}}}}"#
        )
    };
    assert!(validate_wire_json(SchemaRoot::AgentShutdownRequest, &shutdown("0")).is_ok());
    assert!(validate_wire_json(SchemaRoot::AgentShutdownRequest, &shutdown("1e-400")).is_ok());
    assert!(validate_wire_json(SchemaRoot::AgentShutdownRequest, &shutdown("1e400")).is_ok());
    assert_has_error(
        validate_wire_json(SchemaRoot::AgentShutdownRequest, &shutdown("-1e-400")),
        "/summary/duration_seconds",
        "minimum",
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::AgentShutdownRequest, &shutdown("-1e400")),
        "/summary/duration_seconds",
        "minimum",
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::AgentShutdownRequest, &shutdown("true")),
        "/summary/duration_seconds",
        "type",
    );
}

#[test]
fn v08_validate_unicode_lengths_and_array_constraints() {
    let ok_64 = "\u{1F600}".repeat(64);
    let bad_65 = "\u{1F600}".repeat(65);
    assert!(validate_wire_json(
        SchemaRoot::HostDeclaration,
        &format!(
            r#"{{"spec":"agent-hooks/0.8","bindings":[],"host":{{"name":"host","version":"{ok_64}"}}}}"#
        )
    )
    .is_ok());
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            &format!(
                r#"{{"spec":"agent-hooks/0.8","bindings":[],"host":{{"name":"host","version":"{bad_65}"}}}}"#
            ),
        ),
        "/host/version",
        "maxLength",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"host":{"name":"host","version":""}}"#,
        ),
        "/host/version",
        "minLength",
    );

    assert_has_error(
        validate_wire_json(
            SchemaRoot::PreToolCallRequest,
            r#"{"spec":"agent-hooks/0.8","interception_point":"pre_tool_call","timestamp":"2026-10-30T16:00:04Z","tool_call":{"id":"","name":"x","args":{}}}"#,
        ),
        "/tool_call/id",
        "minLength",
    );

    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"surface":{"interception_points":["agent_startup","input","output"]}}"#,
        ),
        "/surface/interception_points",
        "minItems",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"surface":{"interception_points":["a","b","c","d","e","f","g","h","i"]}}"#,
        ),
        "/surface/interception_points",
        "maxItems",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"surface":{"interception_points":["agent_startup","input","\u0069nput","agent_shutdown"]}}"#,
        ),
        "/surface/interception_points",
        "uniqueItems",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"surface":{"capabilities":["future_cap","future_cap"]}}"#,
        ),
        "/surface/capabilities",
        "uniqueItems",
    );
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"com.example.x","at":[]}]}"#,
        ),
        "/bindings/0/at",
        "minItems",
    );
}

#[test]
fn v08_validate_rfc3339_timestamps() {
    for (ts, expected_ok) in [
        ("2024-02-29t23:59:59.123456789z", true),
        ("2026-01-01T00:00:00+14:00", true),
        ("2026-01-01T00:00:00+23:59", true),
        ("2026-01-01T00:00:00-00:00", true),
        ("2000-02-29T00:00:00Z", true),
        ("1998-12-31T23:59:60Z", true),
        ("1999-01-01T00:59:60+01:00", true),
        ("1990-12-31T15:59:60-08:00", true),
        ("2015-06-30T23:59:60Z", true),
        ("2016-12-31T23:59:60Z", true),
        ("2017-01-01T00:59:60+01:00", true),
        // Non-endpoint month ends and pre-1972 leap seconds must be rejected.
        ("2001-02-28T23:59:60Z", false),
        ("2024-01-31T23:59:60Z", false),
        ("2024-03-31T23:59:60Z", false),
        ("1971-12-31T23:59:60Z", false),
        ("2024-01-15T23:59:60Z", false),
        ("1990-12-31T12:00:60Z", false),
        // Space separator and colon-less numeric offset must be rejected.
        ("2026-01-01 00:00:00Z", false),
        ("2026-01-01T00:00:00+0530", false),
        ("2026-01-01T00:00:00-0530", false),
        ("2026-02-29T00:00:00Z", false),
        ("1900-02-29T00:00:00Z", false),
        ("2026-01-01T24:00:00Z", false),
        ("2026-01-01T00:00:00+24:00", false),
        ("2026-01-01T00:00:00", false),
        ("2026-01-01T00:00:00.Z", false),
        ("2026-01-01T00:00:00Z\\n", false),
    ] {
        let json = format!(
            r#"{{"spec":"agent-hooks/0.8","interception_point":"output","timestamp":"{ts}","output":{{"content":"ok"}}}}"#
        );
        let res = validate_wire_json(SchemaRoot::OutputRequest, &json);
        if expected_ok {
            assert!(res.is_ok(), "timestamp {ts} should be valid, got {res:?}");
            assert!(is_valid_rfc3339_datetime(ts));
            assert!(PayloadTimestamp::new(ts).is_ok());
        } else {
            assert_has_error(res, "/timestamp", "format");
            if !ts.contains("\\n") {
                assert!(!is_valid_rfc3339_datetime(ts));
                assert!(PayloadTimestamp::new(ts).is_err());
            }
        }
    }
}

#[test]
fn v08_validate_all_ten_patterns_and_extensions_key_non_leakage() {
    // 1. ^(?!host_error:).*
    assert!(validate_wire_json(
        SchemaRoot::PreToolHookResponse,
        r#"{"verdict":{"decision":"deny","reason":"custom\nline2"}}"#
    )
    .is_ok());
    assert!(validate_wire_json(
        SchemaRoot::PreToolHookResponse,
        r#"{"verdict":{"decision":"deny","reason":"host_warning:allowed_here"}}"#
    )
    .is_ok());
    assert_has_error(
        validate_wire_json(
            SchemaRoot::PreToolHookResponse,
            r#"{"verdict":{"decision":"deny","reason":"host_error:timeout"}}"#,
        ),
        "/verdict/reason",
        "pattern",
    );

    // 2. ^(?!host_error:|host_warning:).*
    assert!(validate_wire_json(
        SchemaRoot::PreToolHookResponse,
        r#"{"verdict":{"decision":"allow","warnings":[{"reason":"ok\nmultiline"}]}}"#
    )
    .is_ok());
    for bad in ["host_error:x", "host_warning:control_failed"] {
        assert_has_error(
            validate_wire_json(
                SchemaRoot::PreToolHookResponse,
                &format!(
                    r#"{{"verdict":{{"decision":"allow","warnings":[{{"reason":"{bad}"}}]}}}}"#
                ),
            ),
            "/verdict/warnings/0/reason",
            "pattern",
        );
    }

    // 3. ^(jcs-sha256|(?!jcs)[a-z][a-z0-9_-]*)$
    let make_rec = |prov: &str| {
        format!(
            r#"{{"interception_point":"input","mode":"enforce","verdict":{{"decision":"allow"}},"input_identity":"id","enforced_identity":"id","identity_provider":"{prov}","composition":{{"profile":"sequential/first_deny"}},"interceptors_registered":1}}"#
        )
    };
    assert!(validate_wire_json(SchemaRoot::InterceptionRecord, &make_rec("jcs-sha256")).is_ok());
    assert!(
        validate_wire_json(SchemaRoot::InterceptionRecord, &make_rec("hmac-sha256-k1")).is_ok()
    );
    assert!(validate_wire_json(SchemaRoot::InterceptionRecord, &make_rec(&"a".repeat(80))).is_ok());
    for bad in ["jcs", "jcsfoo", "jcs-sha256\\n", "0bad"] {
        assert_has_error(
            validate_wire_json(SchemaRoot::InterceptionRecord, &make_rec(bad)),
            "/identity_provider",
            "pattern",
        );
    }

    // 4. ^(jcs-sha256|(?!jcs)[a-z][a-z0-9_-]{0,63})$
    let make_cfg_prov = |prov: &str| {
        format!(
            r#"{{"spec":"agent-hooks/0.8","bindings":[],"configuration":{{"identity_provider":"{prov}"}}}}"#
        )
    };
    assert!(validate_wire_json(SchemaRoot::HostDeclaration, &make_cfg_prov("jcs-sha256")).is_ok());
    assert!(
        validate_wire_json(SchemaRoot::HostDeclaration, &make_cfg_prov(&"a".repeat(64))).is_ok()
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::HostDeclaration, &make_cfg_prov(&"a".repeat(65))),
        "/configuration/identity_provider",
        "pattern",
    );
    assert_has_error(
        validate_wire_json(SchemaRoot::HostDeclaration, &make_cfg_prov("jcsfoo")),
        "/configuration/identity_provider",
        "pattern",
    );

    // 5. ^[a-z0-9][a-z0-9._-]{0,63}$
    assert!(validate_wire_json(
        SchemaRoot::HostDeclaration,
        r#"{"spec":"agent-hooks/0.8","bindings":[],"id":"0decl.v1_a-b"}"#
    )
    .is_ok());
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"id":".leading-dot"}"#,
        ),
        "/id",
        "pattern",
    );

    // 6. ^[a-z0-9_-]{1,64}$
    assert!(validate_wire_json(
        SchemaRoot::HostDeclaration,
        r#"{"spec":"agent-hooks/0.8","bindings":[],"host":{"name":"host_1-a"}}"#
    )
    .is_ok());
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"host":{"name":"host.with.dot"}}"#,
        ),
        "/host/name",
        "pattern",
    );

    // 7. ^[a-z][a-z0-9_-]*(\.[a-z][a-z0-9_-]*)+$
    assert!(validate_wire_json(
        SchemaRoot::HostDeclaration,
        r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"b1","kind":"com.example.egress-v2"}]}"#
    )
    .is_ok());
    for bad in ["nodot", "a..b", "a.", ".a", "a.0b"] {
        assert_has_error(
            validate_wire_json(
                SchemaRoot::HostDeclaration,
                &format!(
                    r#"{{"spec":"agent-hooks/0.8","bindings":[{{"id":"b1","kind":"{bad}"}}]}}"#
                ),
            ),
            "/bindings/0/kind",
            "pattern",
        );
    }

    // 8. ^[a-z][a-z0-9_-]{0,63}$
    assert!(validate_wire_json(
        SchemaRoot::HostDeclaration,
        r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a_1-2","kind":"com.example.x"}]}"#
    )
    .is_ok());
    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"0bad","kind":"com.example.x"}]}"#,
        ),
        "/bindings/0/id",
        "pattern",
    );

    // 9. ^[a-z][a-z0-9_]*$ (Extensions propertyNames — MUST NOT echo invalid key!)
    assert!(validate_wire_json(
        SchemaRoot::PreToolHookResponse,
        r#"{"verdict":{"decision":"allow"},"extensions":{"valid_ns_1":123}}"#
    )
    .is_ok());
    let ext_err = validate_wire_json(
        SchemaRoot::PreToolHookResponse,
        r#"{"verdict":{"decision":"allow"},"extensions":{"secret-key\n":"secret-value"}}"#,
    )
    .unwrap_err();
    assert_eq!(ext_err.len(), 1);
    assert_eq!(ext_err[0].pointer, "/extensions");
    assert_eq!(ext_err[0].code, "propertyNames");
    assert!(!ext_err[0].to_string().contains("secret"));

    // 10. ^sha256:[0-9a-f]{64}$
    let good_hash = format!("sha256:{}", "a".repeat(64));
    assert!(validate_wire_json(
        SchemaRoot::PreToolCallRequest,
        &format!(
            r#"{{"spec":"agent-hooks/0.8","interception_point":"pre_tool_call","timestamp":"2026-10-30T16:00:04Z","tool_call":{{"id":"1","name":"t","args":{{}},"content_hash":"{good_hash}"}}}}"#
        )
    )
    .is_ok());
    assert_has_error(
        validate_wire_json(
            SchemaRoot::PreToolCallRequest,
            &format!(
                r#"{{"spec":"agent-hooks/0.8","interception_point":"pre_tool_call","timestamp":"2026-10-30T16:00:04Z","tool_call":{{"id":"1","name":"t","args":{{}},"content_hash":"{good_hash}\n"}}}}"#
            ),
        ),
        "/tool_call/content_hash",
        "pattern",
    );
}

#[test]
fn v08_validate_not_prohibitions_and_interception_record_all_of() {
    assert_has_error(
        validate_wire_json(
            SchemaRoot::ApprovalResolution,
            r#"{"context_identity":null,"outcome":"unresolved","verdict":null}"#,
        ),
        "/verdict",
        "not",
    );

    assert_has_error(
        validate_wire_json(
            SchemaRoot::HostDeclaration,
            r#"{"spec":"agent-hooks/0.8","bindings":[],"surface":{"buffered_output":true,"exposure_bound":null}}"#,
        ),
        "/surface/exposure_bound",
        "not",
    );

    for profile in [
        "sequential/run_all",
        "parallel/strictest",
        "parallel/unanimous",
    ] {
        assert_has_error(
            validate_wire_json(
                SchemaRoot::InterceptionRecord,
                &format!(
                    r#"{{"interception_point":"pre_tool_call","mode":"enforce","verdict":{{"decision":"allow"}},"input_identity":null,"enforced_identity":null,"identity_provider":null,"composition":{{"profile":"{profile}"}},"interceptors_registered":1}}"#
                ),
            ),
            "/verdicts",
            "required",
        );
    }

    let bad_identities = r#"{"interception_point":"pre_tool_call","mode":"enforce","verdict":{"decision":"allow"},"input_identity":"sha256:abc","enforced_identity":"sha256:def","identity_provider":null,"composition":{"profile":"sequential/first_deny"},"interceptors_registered":1}"#;
    let errs = validate_wire_json(SchemaRoot::InterceptionRecord, bad_identities).unwrap_err();
    assert!(errs
        .iter()
        .any(|e| e.pointer == "/input_identity" && e.code == "const"));
    assert!(errs
        .iter()
        .any(|e| e.pointer == "/enforced_identity" && e.code == "const"));
}

#[test]
fn v08_sanitize_pointer_walks_schema_graph_without_leaking_untrusted_keys() {
    assert_eq!(
        sanitize_pointer(
            SchemaRoot::PreToolCallRequest,
            "/tool_call/args/secret_api_key"
        ),
        "/tool_call/args"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::PreToolCallRequest, "/tool_call/args/name"),
        "/tool_call/args"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::PreToolCallRequest, "/tool_call/content_hash"),
        "/tool_call/content_hash"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::PreToolCallRequest, "/tool_call/id/extra"),
        "/tool_call/id"
    );

    assert_eq!(
        sanitize_pointer(
            SchemaRoot::PreToolCallRequest,
            "/extensions/secret_ns/token"
        ),
        "/extensions"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "/bindings/0/config/password"),
        "/bindings/0/config"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "/bindings/0/kind"),
        "/bindings/0/kind"
    );
    assert_eq!(
        sanitize_pointer(
            SchemaRoot::PreModelCallRequest,
            "/messages/2/content/secret"
        ),
        "/messages/2/content"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::PreModelCallRequest, "/messages/2/role"),
        "/messages/2/role"
    );
    assert_eq!(
        sanitize_pointer(
            SchemaRoot::InterceptionRecord,
            "/verdict/evidence/verification_pointers/secret"
        ),
        "/verdict/evidence/verification_pointers"
    );

    assert_eq!(
        sanitize_pointer(
            SchemaRoot::HostDeclaration,
            "/surface/profiles/sequential~1first_deny/on_approval/0"
        ),
        "/surface/profiles/sequential~1first_deny/on_approval/0"
    );

    assert_eq!(
        sanitize_pointer(SchemaRoot::AgentContext, "/tool_call/name"),
        "/tool_call/name"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::ApprovalResolution, "/verdict/warnings/0/reason"),
        "/verdict/warnings/0/reason"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::ApprovalResolution, "/verdict"),
        "/verdict"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "/surface/exposure_bound"),
        "/surface/exposure_bound"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "/bindings/01/kind"),
        "/bindings"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "/bindings/not_idx/kind"),
        "/bindings"
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "/unknown_root/bindings"),
        ""
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "no_leading_slash"),
        ""
    );
    assert_eq!(
        sanitize_pointer(SchemaRoot::HostDeclaration, "/surface/~2bad"),
        "/surface"
    );
}

#[test]
fn v08_validate_never_leaks_dynamic_map_keys_in_errors() {
    // Non-string value under verification_pointers must never leak the dynamic key
    // into ValidationError.pointer or Display output.
    let bad_resp = r#"{
        "verdict": {
            "decision": "allow",
            "evidence": {
                "verification_pointers": {
                    "secret_user_key": 123
                }
            }
        }
    }"#;
    let resp_errs = validate_wire_json(SchemaRoot::PreToolHookResponse, bad_resp).unwrap_err();
    assert!(!resp_errs.is_empty());
    assert!(resp_errs
        .iter()
        .any(|e| e.pointer == "/verdict/evidence/verification_pointers" && e.code == "type"));
    for err in &resp_errs {
        assert!(
            !err.pointer.contains("secret_user_key"),
            "leaked pointer: {err:?}"
        );
        assert!(
            !err.to_string().contains("secret_user_key"),
            "leaked Display: {err}"
        );
    }

    let bad_record = r#"{
        "interception_point": "pre_tool_call",
        "mode": "enforce",
        "verdict": {
            "decision": "allow",
            "evidence": {
                "verification_pointers": {
                    "secret_user_key": ["not-a-string"]
                }
            }
        },
        "input_identity": null,
        "enforced_identity": null,
        "identity_provider": null,
        "composition": { "profile": "sequential/first_deny" },
        "interceptors_registered": 1
    }"#;
    let rec_errs = validate_wire_json(SchemaRoot::InterceptionRecord, bad_record).unwrap_err();
    assert!(!rec_errs.is_empty());
    assert!(rec_errs
        .iter()
        .any(|e| e.pointer == "/verdict/evidence/verification_pointers" && e.code == "type"));
    for err in &rec_errs {
        assert!(
            !err.pointer.contains("secret_user_key"),
            "leaked pointer: {err:?}"
        );
        assert!(
            !err.to_string().contains("secret_user_key"),
            "leaked Display: {err}"
        );
    }
}

#[test]
fn v08_validate_wire_checked_from_and_to_wire_json() {
    // Valid payload round-trips through checked entry points.
    let valid_resp = PreToolHookResponse::deny("policy:blocked").with_message("nope");
    let wire = valid_resp.to_wire_json().expect("valid wire JSON");
    let decoded = PreToolHookResponse::from_wire_json(&wire).expect("checked decode");
    assert_eq!(decoded, valid_resp);

    // Manually constructed struct violating @pattern is rejected by to_wire_json.
    let bad_reason = PreToolHookResponse::deny("host_error:spoofed");
    match bad_reason.to_wire_json().unwrap_err() {
        WireJsonError::InvalidWire(errs) => {
            assert!(errs
                .iter()
                .any(|e| e.pointer == "/verdict/reason" && e.code == "pattern"));
        }
        other => panic!("expected InvalidWire, got {other:?}"),
    }

    // Bad RFC 3339 timestamp rejected by from_wire_json (and by PayloadTimestamp::new).
    let bad_ts_json = r#"{"spec":"agent-hooks/0.8","interception_point":"agent_startup","timestamp":"not-a-timestamp","agent_init":{"name":"demo"}}"#;
    match AgentStartupRequest::from_wire_json(bad_ts_json).unwrap_err() {
        WireJsonError::InvalidWire(errs) => {
            assert!(errs
                .iter()
                .any(|e| e.pointer == "/timestamp" && e.code == "format"));
        }
        other => panic!("expected InvalidWire, got {other:?}"),
    }
    assert!(PayloadTimestamp::new("not-a-timestamp").is_err());

    // Violated InterceptionRecord allOf rejected by both from_wire_json and to_wire_json.
    let bad_all_of = r#"{"interception_point":"pre_tool_call","mode":"enforce","verdict":{"decision":"allow"},"input_identity":null,"enforced_identity":null,"identity_provider":null,"composition":{"profile":"parallel/strictest"},"interceptors_registered":1}"#;
    assert!(matches!(
        InterceptionRecord::from_wire_json(bad_all_of),
        Err(WireJsonError::InvalidWire(errs)) if errs.iter().any(|e| e.pointer == "/verdicts" && e.code == "required")
    ));
    let bad_record_struct: InterceptionRecord =
        serde_json::from_str(bad_all_of).expect("structural codec decodes");
    assert!(matches!(
        bad_record_struct.to_wire_json(),
        Err(WireJsonError::InvalidWire(errs)) if errs.iter().any(|e| e.pointer == "/verdicts" && e.code == "required")
    ));

    // Schema-valid number that underflows f64 returns WireJsonError::Codec on from_wire_json.
    let underflow = r#"{"spec":"agent-hooks/0.8","interception_point":"agent_shutdown","timestamp":"2026-10-30T16:00:04Z","summary":{"reason":"completed","duration_seconds":1e-400}}"#;
    assert!(matches!(
        AgentShutdownRequest::from_wire_json(underflow),
        Err(WireJsonError::Codec(_))
    ));

    // WireJsonError Display never leaks dynamic map keys.
    let bad_map = r#"{"verdict":{"decision":"allow"},"extensions":{"secret-key":"secret-val"}}"#;
    let err = PreToolHookResponse::from_wire_json(bad_map).unwrap_err();
    assert!(!err.to_string().contains("secret-key"));
    assert!(!err.to_string().contains("secret-val"));
}
