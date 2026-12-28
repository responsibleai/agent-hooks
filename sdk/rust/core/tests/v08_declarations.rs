// Copyright (c) Microsoft. All rights reserved.

use agent_hooks::v08::*;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const SECRET_KEY: &str = "super_secret_config_key_sentinel";
const SECRET_VAL: &str = "TOP_SECRET_CREDENTIAL_VALUE_987654";
const TS: &str = "2026-01-01T00:00:00Z";
const ALLOW_RAW: &str = r#"{"verdict":{"decision":"allow"}}"#;

static NEXT_DIR_ID: AtomicUsize = AtomicUsize::new(0);

/// Scoped scratch directory inside `sdk/rust/target` (never `/tmp`), cleaned on Drop.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(label: &str) -> Self {
        let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/v08-declaration-tests")
            .join(format!("{label}-{}-{id}", std::process::id()));
        fs::create_dir_all(&dir).expect("create scratch dir");
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn spec08_examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../spec/0.8/schema/examples/HostDeclaration")
}

fn ctk_vectors_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../conformance/0.8/vectors")
}

fn buffered_surface() -> HostSurface {
    HostSurface::buffered()
}

fn incremental_surface(bound: Option<&str>) -> HostSurface {
    let mut s = HostSurface::from_capabilities([
        Capability::HostDeclaration,
        Capability::ModelCalls,
        Capability::Streaming,
        Capability::IncrementalOutput,
    ]);
    if let Some(b) = bound {
        s = s.with_exposure_bound(b);
    }
    s
}

/// Registry wired with a real `tokio::time::sleep` timer so numeric deadlines
/// are genuinely enforced under both `--features v08` and `--all-features`.
fn timed_registry(surface: HostSurface) -> HostRegistry {
    HostRegistry::new(surface)
        .with_timeout_timer(|ms| tokio::time::sleep(std::time::Duration::from_millis(ms)))
}

fn timed_conformance_registry(surface: HostSurface) -> HostRegistry {
    HostRegistry::for_conformance(surface)
        .with_timeout_timer(|ms| tokio::time::sleep(std::time::Duration::from_millis(ms)))
}

struct DenyPostModel;

#[async_trait]
impl PostModelCallHook for DenyPostModel {
    type Error = WireError;

    async fn post_model_call(
        &self,
        _request: PostModelCallRequest,
    ) -> Result<PostModelHookResponse, WireError> {
        Ok(PostModelHookResponse::deny("policy_blocked"))
    }
}

struct EscalatingPreTool;

#[async_trait]
impl PreToolCallHook for EscalatingPreTool {
    type Error = WireError;

    async fn pre_tool_call(
        &self,
        _request: PreToolCallRequest,
    ) -> Result<PreToolHookResponse, WireError> {
        Ok(PreToolHookResponse::escalate("needs_review"))
    }
}

struct AllowPostTool;

#[async_trait]
impl PostToolCallHook for AllowPostTool {
    type Error = WireError;

    async fn post_tool_call(
        &self,
        _request: PostToolCallRequest,
    ) -> Result<PostToolHookResponse, WireError> {
        Ok(PostToolHookResponse::allow())
    }
}

struct TypedApprover;

#[async_trait]
impl ApprovalResolver for TypedApprover {
    type Error = WireError;

    async fn resolve(&self, request: ApprovalRequest) -> Result<ApprovalResolution, WireError> {
        Ok(request.approve_with(AllowVerdict {
            reason: Some("operator_approved".into()),
            ..Default::default()
        }))
    }
}

struct FaultingIdentityProvider;

impl IdentityProvider for FaultingIdentityProvider {
    fn provider_name(&self) -> &str {
        "ctk-fault"
    }

    fn compute(&self, _point: InterceptionPoint, _request: &Json) -> Result<String, WireError> {
        Err(WireError::new("ctk scripted provider fault"))
    }
}

struct CustomIdentityProvider;

impl IdentityProvider for CustomIdentityProvider {
    fn provider_name(&self) -> &str {
        "custom-id"
    }

    fn compute(&self, point: InterceptionPoint, _request: &Json) -> Result<String, WireError> {
        Ok(format!("custom:{}", point.as_str()))
    }
}

fn base_registry() -> HostRegistry {
    timed_registry(buffered_surface())
        .add_kind("example.document_policy", |_def| {
            Ok::<_, WireError>(|_call: RawHookCall| async {
                r#"{"verdict":{"decision":"deny","reason":"review","approval":{}}}"#
            })
        })
        .unwrap()
        .add_approval_resolver("operator", TypedApprover)
}

fn sample_document() -> String {
    fs::read_to_string(spec08_examples_dir().join("document-policy.json")).unwrap()
}

fn pre_tool_request(args: Value) -> PreToolCallRequest {
    PreToolCallRequest {
        timestamp: PayloadTimestamp::new(TS).unwrap(),
        trace: None,
        extensions: None,
        tool_call: ToolCall {
            id: "tc-1".into(),
            name: "read_doc".into(),
            args: serde_json::from_value(args).unwrap(),
            content_hash: None,
            additional: BTreeMap::new(),
        },
        additional: BTreeMap::new(),
    }
}

fn assert_no_secret_leak(err: &DeclarationError) {
    let rendered = err.to_string();
    assert!(
        !rendered.contains(SECRET_KEY) && !rendered.contains(SECRET_VAL),
        "secret leaked into error display: {rendered}"
    );
    for f in &err.findings {
        assert!(
            !f.pointer.contains(SECRET_KEY) && !f.pointer.contains(SECRET_VAL),
            "secret leaked into pointer: {}",
            f.pointer
        );
        assert!(
            !f.detail.contains(SECRET_KEY) && !f.detail.contains(SECRET_VAL),
            "secret leaked into detail: {}",
            f.detail
        );
        assert!(
            f.detail.chars().count() <= 512,
            "finding detail exceeded 512 chars: {}",
            f.detail.chars().count()
        );
    }
}

fn assert_three_path_accepted(json_str: &str, registry: &HostRegistry) -> ResolvedDeclaration {
    let scratch = ScratchDir::new("three-path-ok");
    let path = scratch.path("decl.json");
    fs::write(&path, json_str).unwrap();

    let from_str = HookEmitter::from_declaration_str(json_str, registry)
        .unwrap_or_else(|e| panic!("from_declaration_str failed: {e}"));
    let from_file = HookEmitter::from_declaration_file(&path, registry)
        .unwrap_or_else(|e| panic!("from_declaration_file failed: {e}"));
    let typed: HostDeclaration = serde_json::from_str(json_str)
        .unwrap_or_else(|e| panic!("typed HostDeclaration deserialize failed: {e}"));
    let from_typed = HookEmitter::from_declaration(&typed, registry)
        .unwrap_or_else(|e| panic!("from_declaration failed: {e}"));

    let r_str = from_str.declaration().expect("sealed str emitter");
    let r_file = from_file.declaration().expect("sealed file emitter");
    let r_typed = from_typed.declaration().expect("sealed typed emitter");

    assert_eq!(r_str.canonical_json(), r_file.canonical_json());
    assert_eq!(r_str.canonical_json(), r_typed.canonical_json());
    HostDeclaration::validate_wire(r_str.as_json().as_raw_str())
        .expect("resolved declaration must validate against HostDeclaration schema");

    // Round-tripping resolved declaration must be idempotent.
    let roundtrip = HookEmitter::from_declaration(&r_str.to_declaration(), registry)
        .expect("resolved declaration must reload cleanly");
    assert_eq!(
        roundtrip.declaration().unwrap().canonical_json(),
        r_str.canonical_json()
    );

    r_str.clone()
}

// ---- 1. All 43 conformance/0.8 host_declaration vectors ----------------------

#[test]
fn all_43_ctk_08_declaration_vectors_match_expected_load_and_three_path_equivalence() {
    let mut paths: Vec<PathBuf> = fs::read_dir(ctk_vectors_dir())
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    paths.sort();

    let mut count = 0usize;
    let scratch = ScratchDir::new("ctk-43");

    for path in paths {
        let raw = fs::read_to_string(&path).unwrap();
        let vector: Value = serde_json::from_str(&raw).unwrap();
        let Some(decl_val) = vector.get("host_declaration") else {
            continue;
        };
        count += 1;
        let id = vector["id"].as_str().unwrap();
        let decl_str = serde_json::to_string(decl_val).unwrap();
        let script_count = vector
            .get("interceptor_scripts")
            .and_then(Value::as_array)
            .map(|a| a.len())
            .unwrap_or_else(|| usize::from(vector.get("interceptor_script").is_some()));

        let surface = HostSurface::from_capabilities([
            Capability::ModelCalls,
            Capability::ToolCalls,
            Capability::Int64Json,
            Capability::BigintJson,
            Capability::HostDeclaration,
        ]);

        let bind_ctk = move |def: &BindingDefinition| -> Result<_, WireError> {
            let val = def.config_value()?;
            let idx = val
                .get("script")
                .and_then(Value::as_u64)
                .ok_or(WireError::new("config.script must be an unsigned integer"))?;
            if (idx as usize) >= script_count {
                return Err(WireError::new("config.script out of range"));
            }
            Ok(|_call: RawHookCall| async { ALLOW_RAW })
        };

        let registry = timed_conformance_registry(surface)
            .add_kind("ctk.scripted", bind_ctk)
            .unwrap()
            .add_managed_kind("ctk.managed", bind_ctk)
            .unwrap()
            .add_identity_provider("ctk-fault", FaultingIdentityProvider)
            .add_raw_approval_resolver("ctk-scripted", |_req: Json| async {
                Ok(
                    Json::from_raw_str(r#"{"outcome":"unresolved","context_identity":null}"#)
                        .unwrap(),
                )
            })
            .add_approval_redactor("ctk-redact", Ok)
            .on_control_failure(|_| Ok(()))
            .with_record_sink(|_| Ok(()));

        let file_path = scratch.path(&format!("{id}.json"));
        fs::write(&file_path, &decl_str).unwrap();

        let expect_load = &vector["expect"]["load"];
        let want_outcome = expect_load["outcome"].as_str().unwrap_or("accepted");
        let want_class = expect_load.get("class").and_then(Value::as_str);

        let str_res = HookEmitter::from_declaration_str(&decl_str, &registry);
        let file_res = HookEmitter::from_declaration_file(&file_path, &registry);
        let typed_parse = serde_json::from_str::<HostDeclaration>(&decl_str);

        if want_outcome == "accepted" {
            let em_str = str_res.unwrap_or_else(|e| panic!("{id}: str path refused: {e}"));
            let em_file = file_res.unwrap_or_else(|e| panic!("{id}: file path refused: {e}"));
            let typed = typed_parse
                .unwrap_or_else(|e| panic!("{id}: accepted vector failed typed decode: {e}"));
            let em_typed = HookEmitter::from_declaration(&typed, &registry)
                .unwrap_or_else(|e| panic!("{id}: typed path refused: {e}"));

            let c_str = em_str.declaration().unwrap().canonical_json();
            let c_file = em_file.declaration().unwrap().canonical_json();
            let c_typed = em_typed.declaration().unwrap().canonical_json();
            assert_eq!(c_str, c_file, "{id}: str vs file canonical mismatch");
            assert_eq!(c_str, c_typed, "{id}: str vs typed canonical mismatch");
            HostDeclaration::validate_wire(em_str.declaration().unwrap().as_json().as_raw_str())
                .unwrap_or_else(|e| panic!("{id}: resolved declaration invalid wire: {e:?}"));
        } else {
            let expected_code = DeclarationErrorCode::from_wire(want_class.unwrap())
                .unwrap_or_else(|| panic!("{id}: unknown expected class {want_class:?}"));
            let err_str = str_res
                .err()
                .unwrap_or_else(|| panic!("{id}: expected refusal {expected_code}, str accepted"));
            let err_file = file_res
                .err()
                .unwrap_or_else(|| panic!("{id}: expected refusal {expected_code}, file accepted"));
            assert_eq!(
                err_str.code, expected_code,
                "{id}: str class mismatch ({err_str})"
            );
            assert_eq!(
                err_file.code, expected_code,
                "{id}: file class mismatch ({err_file})"
            );
            assert_eq!(
                err_str.findings, err_file.findings,
                "{id}: str vs file findings"
            );

            if let Ok(typed) = typed_parse {
                let err_typed = HookEmitter::from_declaration(&typed, &registry)
                    .err()
                    .unwrap_or_else(|| {
                        panic!("{id}: expected refusal {expected_code}, typed accepted")
                    });
                assert_eq!(
                    err_typed.code, expected_code,
                    "{id}: typed class mismatch ({err_typed})"
                );
            }
        }
    }

    assert_eq!(
        count, 43,
        "expected all 43 Spec 0.8 host_declaration vectors"
    );
}

// ---- 2. All 4 spec/0.8/schema/examples/HostDeclaration/*.json examples -------

#[test]
fn all_spec08_example_declarations_load_and_validate() {
    let mut loaded = 0usize;
    for entry in fs::read_dir(spec08_examples_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(&path).unwrap();
        let surface = HostSurface::from_capabilities([
            Capability::HostDeclaration,
            Capability::ModelCalls,
            Capability::ToolCalls,
            Capability::Streaming,
            Capability::IncrementalOutput,
        ])
        .with_exposure_bound("Only public policy text is released as it is generated.");
        let registry = timed_registry(surface)
            .add_kind("example.document_policy", |_| {
                Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
            })
            .unwrap()
            .add_approval_resolver("operator", TypedApprover)
            .on_control_failure(|_| Ok(()));
        assert_three_path_accepted(&raw, &registry);
        loaded += 1;
    }
    assert_eq!(loaded, 4);
}

// ---- 3. Legacy members (AH-CTK-127, AH-CTK-135) & open unknown fields --------

#[test]
fn legacy_and_unknown_members_ignored_and_dropped_from_resolved_form() {
    let baseline = json!({
        "spec": SPEC_VERSION,
        "host": { "name": "example-host" },
        "configuration": {
            "composition": { "profile": "sequential/first_deny", "on_approval": "resume" },
            "approval": { "resolver": "operator" }
        },
        "surface": {
            "interception_points": [
                "agent_startup", "input", "pre_model_call", "post_model_call",
                "pre_tool_call", "post_tool_call", "output", "agent_shutdown"
            ],
            "capabilities": ["host_declaration", "model_calls", "tool_calls"],
            "profiles": {
                "sequential/first_deny": { "on_approval": ["resume"] }
            },
            "buffered_output": true
        },
        "bindings": [
            { "id": "policy", "kind": "example.document_policy", "config": { "permitted": "public" } }
        ]
    });

    let mut extended = baseline.clone();
    extended["$schema"] = json!("https://example.invalid/schema.json");
    extended["declaration"] = json!("agent-hooks-declaration/1.0");
    extended["future_top"] = json!(true);
    extended["host"]["future_host"] = json!("ignored");
    extended["configuration"]["future_cfg"] = json!({"nested": 1});
    extended["configuration"]["composition"]["future_knob"] = json!("ignored");
    extended["surface"]["declaration_versions"] = json!(["agent-hooks-declaration/1.0"]);
    extended["surface"]["future_surface"] = json!(42);
    extended["surface"]["profiles"]["sequential/first_deny"]["future_knob"] = json!(["x"]);
    extended["surface"]["profiles"]["a_future/profile"] = json!({"future_knob": ["x"]});
    extended["bindings"][0]["future_binding"] = json!("ignored");

    let registry = base_registry();
    let r_plain = assert_three_path_accepted(&baseline.to_string(), &registry);
    let r_ext = assert_three_path_accepted(&extended.to_string(), &registry);

    assert_eq!(r_plain.canonical_json(), r_ext.canonical_json());
    assert!(!r_ext.canonical_json().contains("declaration_versions"));
    assert!(!r_ext.canonical_json().contains("agent-hooks-declaration"));
    assert!(!r_ext.canonical_json().contains("future_"));
    assert!(!r_ext.canonical_json().contains("$schema"));

    // Opaque binding.config members MUST be preserved verbatim.
    extended["bindings"][0]["config"]["opaque_future"] = json!("kept");
    let r_cfg = assert_three_path_accepted(&extended.to_string(), &registry);
    let cfg_val = r_cfg.as_declaration().bindings[0]
        .config
        .as_ref()
        .unwrap()
        .to_value()
        .unwrap();
    assert_eq!(cfg_val["opaque_future"], "kept");
}

// ---- 4. Integer rules (AH-CTK-140..143 + strict integer spelling) ------------

#[test]
fn integer_bounds_and_strict_integer_spelling_enforced_across_all_paths() {
    let registry = base_registry();

    // At bound ±(2^53 - 1) succeeds in records.max_buffered and opaque config.
    let at_bound = json!({
        "spec": SPEC_VERSION,
        "configuration": { "records": { "max_buffered": 9_007_199_254_740_991u64 } },
        "bindings": [{
            "id": "policy",
            "kind": "example.document_policy",
            "config": { "max_pos": 9_007_199_254_740_991i64, "max_neg": -9_007_199_254_740_991i64 }
        }]
    });
    assert_three_path_accepted(&at_bound.to_string(), &registry);

    // AH-CTK-141: max_buffered above 2^53 - 1 refused as InvalidField at /configuration/records/max_buffered
    // on BOTH JSON text path AND typed HostDeclaration path!
    let above_max_buffered = r#"{"spec":"agent-hooks/0.8","configuration":{"records":{"max_buffered":9007199254740992}},"bindings":[]}"#;
    let err_str = registry
        .validate_declaration_str(above_max_buffered)
        .unwrap_err();
    assert_eq!(err_str.code, DeclarationErrorCode::InvalidField);
    assert_eq!(
        err_str.pointer(),
        Some("/configuration/records/max_buffered")
    );

    let typed_above = HostDeclaration {
        configuration: Some(Configuration {
            records: Some(RecordsConfig {
                max_buffered: Some(Some(9_007_199_254_740_992)),
                ..Default::default()
            }),
            ..Default::default()
        }),
        bindings: Vec::new(),
        ..Default::default()
    };
    let err_typed = registry.validate_declaration(&typed_above).unwrap_err();
    assert_eq!(err_typed.code, DeclarationErrorCode::InvalidField);
    assert_eq!(
        err_typed.pointer(),
        Some("/configuration/records/max_buffered")
    );

    // AH-CTK-143: out-of-range integer inside opaque binding.config refused as InvalidField,
    // pointer sanitized to /bindings/0/config without echoing secret key!
    for bad_int in [
        "9007199254740992",
        "-9007199254740992",
        "99999999999999999999999999999999999999",
    ] {
        let doc = format!(
            r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"policy","kind":"example.document_policy","config":{{"{SECRET_KEY}":{bad_int}}}}}]}}"#
        );
        let err = registry.validate_declaration_str(&doc).unwrap_err();
        assert_eq!(err.code, DeclarationErrorCode::InvalidField);
        assert_eq!(err.pointer(), Some("/bindings/0/config"));
        assert_no_secret_leak(&err);

        let typed: HostDeclaration = serde_json::from_str(&doc).unwrap();
        let err_typed = registry.validate_declaration(&typed).unwrap_err();
        assert_eq!(err_typed.code, DeclarationErrorCode::InvalidField);
        assert_eq!(err_typed.pointer(), Some("/bindings/0/config"));
        assert_no_secret_leak(&err_typed);
    }

    // Strict integer spelling (§7.7.3): fractions and exponents refused on integer members.
    let strict_cases = [
        (
            r#"{"spec":"agent-hooks/0.8","configuration":{"timeouts":{"interceptor_ms":5000.0}},"bindings":[]}"#,
            "/configuration/timeouts/interceptor_ms",
        ),
        (
            r#"{"spec":"agent-hooks/0.8","configuration":{"timeouts":{"approval_resolver_ms":5e3}},"bindings":[]}"#,
            "/configuration/timeouts/approval_resolver_ms",
        ),
        (
            r#"{"spec":"agent-hooks/0.8","configuration":{"records":{"max_buffered":1e2}},"bindings":[]}"#,
            "/configuration/records/max_buffered",
        ),
        (
            r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"example.document_policy","timeout_ms":5000.0}]}"#,
            "/bindings/0/timeout_ms",
        ),
        (
            r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"example.document_policy","timeout_ms":5e3}]}"#,
            "/bindings/0/timeout_ms",
        ),
    ];
    for (doc, pointer) in strict_cases {
        let err = registry.validate_declaration_str(doc).unwrap_err();
        assert_eq!(err.code, DeclarationErrorCode::InvalidField, "doc: {doc}");
        assert!(
            err.findings.iter().any(|f| f.pointer == pointer),
            "expected pointer {pointer} in {:?}",
            err.findings
        );
    }
}

// ---- 5. #341 & #351: Surface inheritance & streaming consistency -------------

#[tokio::test]
async fn omitted_surface_inherits_unbuffered_streaming_host_341() {
    let implicit_doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"model-guard","kind":"example.model_policy","at":["post_model_call"]}}]}}"#
    );

    for bound in ["At most one chunk.".to_owned(), "🙂".repeat(512)] {
        let factory_calls = Arc::new(AtomicUsize::new(0));
        let calls = factory_calls.clone();
        let registry = timed_registry(incremental_surface(Some(&bound)))
            .add_hook_kind("example.model_policy", move |_| {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok::<_, WireError>(TypedHook::new().with_post_model_call_hook(DenyPostModel))
            })
            .unwrap();

        let resolved = registry.validate_declaration_str(&implicit_doc).unwrap();
        assert_eq!(factory_calls.load(Ordering::SeqCst), 0);
        match resolved.as_declaration().surface.as_ref().unwrap() {
            Surface::Unbuffered(unbuffered) => {
                assert_eq!(unbuffered.exposure_bound, bound);
                assert!(unbuffered
                    .capabilities
                    .as_ref()
                    .unwrap()
                    .contains(&Capability::IncrementalOutput));
            }
            Surface::Buffered(_) => panic!("expected UnbufferedSurface"),
        }

        let emitter = HookEmitter::from_declaration_str(&implicit_doc, &registry).unwrap();
        assert_eq!(factory_calls.load(Ordering::SeqCst), 1);
        match emitter
            .declaration()
            .unwrap()
            .as_declaration()
            .surface
            .as_ref()
            .unwrap()
        {
            Surface::Unbuffered(u) => assert_eq!(u.exposure_bound, bound),
            Surface::Buffered(_) => panic!("expected UnbufferedSurface"),
        }

        let res = emitter
            .emit(PostModelCallRequest {
                timestamp: PayloadTimestamp::new(TS).unwrap(),
                trace: None,
                extensions: None,
                model: Model {
                    id: "m".into(),
                    vendor: None,
                    params: None,
                    additional: BTreeMap::new(),
                },
                response: Response {
                    content: Json::from("hello"),
                    tool_calls: Vec::new(),
                    finish_reason: "stop".into(),
                    additional: BTreeMap::new(),
                },
                request_id: None,
                usage: None,
                additional: BTreeMap::new(),
            })
            .await;
        assert!(!res.proceeds);
        assert_eq!(res.verdict.reason.as_deref(), Some("policy_blocked"));
    }
}

#[test]
fn omitted_surface_refuses_invalid_host_exposure_bound_and_missing_streaming() {
    let implicit_doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"model-guard","kind":"example.model_policy","at":["post_model_call"]}}]}}"#
    );

    let too_long = "🙂".repeat(513);
    for invalid_bound in [None, Some(""), Some(too_long.as_str())] {
        let callbacks = Arc::new(AtomicUsize::new(0));
        let c1 = callbacks.clone();
        let c2 = callbacks.clone();
        let registry = timed_registry(incremental_surface(invalid_bound))
            .add_hook_kind_with_validator(
                "example.model_policy",
                move |_| {
                    c1.fetch_add(1, Ordering::SeqCst);
                    Ok::<_, WireError>(())
                },
                move |_| {
                    c2.fetch_add(1, Ordering::SeqCst);
                    Ok::<_, WireError>(TypedHook::new().with_post_model_call_hook(DenyPostModel))
                },
            )
            .unwrap();

        let err = registry
            .validate_declaration_str(&implicit_doc)
            .unwrap_err();
        assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
        assert_eq!(err.pointer(), Some("/surface/exposure_bound"));

        let err_load = HookEmitter::from_declaration_str(&implicit_doc, &registry).unwrap_err();
        assert_eq!(err_load, err);
        assert_eq!(callbacks.load(Ordering::SeqCst), 0);
    }

    // Omitted unbuffered surface still requires Streaming capability.
    let no_streaming = timed_registry(buffered_surface().with_exposure_bound("One chunk."));
    let err = no_streaming
        .validate_declaration_str(&format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#))
        .unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err.pointer(), Some("/surface/buffered_output"));

    // Streaming without IncrementalOutput preserves buffered_output: true unless exposure_bound set.
    let streaming_only = HostSurface::from_capabilities([
        Capability::HostDeclaration,
        Capability::ModelCalls,
        Capability::Streaming,
    ]);
    let r1 = timed_registry(streaming_only.clone())
        .validate_declaration_str(&format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#))
        .unwrap();
    assert!(matches!(
        r1.as_declaration().surface,
        Some(Surface::Buffered(_))
    ));

    // Explicit `surface: {}` defaults buffered_output to true even when host has exposure_bound (no IncrementalOutput).
    let r2 = timed_registry(streaming_only.with_exposure_bound("One chunk."))
        .validate_declaration_str(&format!(
            r#"{{"spec":"{SPEC_VERSION}","surface":{{}},"bindings":[]}}"#
        ))
        .unwrap();
    assert!(matches!(
        r2.as_declaration().surface,
        Some(Surface::Buffered(_))
    ));
}

#[test]
fn explicit_empty_surface_inheriting_incremental_output_fails_inconsistent_351() {
    let doc = format!(r#"{{"spec":"{SPEC_VERSION}","surface":{{}},"bindings":[]}}"#);
    let registry = timed_registry(incremental_surface(Some("At most one chunk.")));

    let err = registry.validate_declaration_str(&doc).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Inconsistent);
    assert_eq!(err.findings.len(), 1);
    assert_eq!(err.findings[0].pointer, "/surface/capabilities");
    assert!(err.findings[0]
        .detail
        .contains("incremental_output requires buffered_output: false"));
    assert!(err.findings[0]
        .detail
        .contains("the document omits surface.capabilities and inherits the host's capabilities"));
}

#[test]
fn capability_consistency_distinguishes_inherited_vs_explicit_capabilities() {
    for explicit_caps in [false, true] {
        let mut doc = json!({
            "spec": SPEC_VERSION,
            "surface": {
                "interception_points": ["agent_startup", "input", "output", "agent_shutdown"]
            },
            "bindings": [{ "id": "policy", "kind": "example.document_policy", "at": ["input"] }]
        });
        if explicit_caps {
            doc["surface"]["capabilities"] =
                json!(["host_declaration", "model_calls", "tool_calls"]);
        }
        let err = base_registry()
            .validate_declaration_str(&doc.to_string())
            .unwrap_err();
        assert_eq!(err.code, DeclarationErrorCode::Inconsistent);
        assert_eq!(err.findings.len(), 2);
        for f in &err.findings {
            assert_eq!(f.pointer, "/surface/capabilities");
            assert_eq!(
                f.detail.contains("the document omits surface.capabilities"),
                !explicit_caps
            );
        }
    }

    // Exposure bound refused unless buffered_output is false.
    for buffered in [Some(true), None] {
        let mut doc: Value = serde_json::from_str(&sample_document()).unwrap();
        let surf = doc["surface"].as_object_mut().unwrap();
        surf.remove("buffered_output");
        if let Some(b) = buffered {
            surf.insert("buffered_output".into(), json!(b));
        }
        surf.insert("exposure_bound".into(), json!("one chunk"));
        let err = base_registry()
            .validate_declaration_str(&doc.to_string())
            .unwrap_err();
        assert_eq!(err.code, DeclarationErrorCode::InvalidField);
        assert_eq!(err.pointer(), Some("/surface/exposure_bound"));
    }
}

// ---- 6. Exact §7.7.6 refusal precedence across all 9 steps -------------------

#[test]
fn step_1_unreadable_files_refused() {
    let scratch = ScratchDir::new("unreadable");
    let valid_bytes = sample_document().into_bytes();

    // Missing file
    let err = base_registry()
        .validate_declaration_file(scratch.path("does-not-exist.json"))
        .unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Unreadable);

    // Directory
    let dir = scratch.path("subdir");
    fs::create_dir(&dir).unwrap();
    let err = base_registry().validate_declaration_file(&dir).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Unreadable);

    // UTF-8 BOM
    let bom_path = scratch.path("bom.json");
    let mut bom = vec![0xEF, 0xBB, 0xBF];
    bom.extend_from_slice(&valid_bytes);
    fs::write(&bom_path, &bom).unwrap();
    let err = base_registry()
        .validate_declaration_file(&bom_path)
        .unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Unreadable);

    // Invalid UTF-8
    let bad_utf8 = scratch.path("bad-utf8.json");
    fs::write(&bad_utf8, [b'{', 0xFF, b'}']).unwrap();
    let err = base_registry()
        .validate_declaration_file(&bad_utf8)
        .unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Unreadable);

    // Oversized (> 1 MiB)
    let big = scratch.path("oversize.json");
    let mut padded = valid_bytes.clone();
    padded.resize(MAX_DECLARATION_BYTES + 1, b' ');
    fs::write(&big, &padded).unwrap();
    let err = base_registry().validate_declaration_file(&big).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Unreadable);
}

#[test]
fn step_2_malformed_inputs_refused_before_step_3() {
    let registry = base_registry();

    // Bad syntax
    assert_eq!(
        registry.validate_declaration_str("{bad").unwrap_err().code,
        DeclarationErrorCode::Malformed
    );
    // Non-object root
    assert_eq!(
        registry.validate_declaration_str("[]").unwrap_err().code,
        DeclarationErrorCode::Malformed
    );
    // Duplicate key (beats wrong spec)
    assert_eq!(
        registry
            .validate_declaration_str(r#"{"spec":"wrong","spec":"wrong","bindings":[]}"#)
            .unwrap_err()
            .code,
        DeclarationErrorCode::Malformed
    );
    // Unicode-escaped duplicate key
    assert_eq!(
        registry
            .validate_declaration_str(
                r#"{"\u0073pec":"agent-hooks/0.8","spec":"agent-hooks/0.8","bindings":[]}"#
            )
            .unwrap_err()
            .code,
        DeclarationErrorCode::Malformed
    );
    // Unpaired surrogate
    assert_eq!(
        registry
            .validate_declaration_str(r#"{"spec":"agent-hooks/0.8","id":"\uD800","bindings":[]}"#)
            .unwrap_err()
            .code,
        DeclarationErrorCode::Malformed
    );
    // Non-finite float (1e400)
    assert_eq!(
        registry
            .validate_declaration_str(
                r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"example.document_policy","config":{"n":1e400}}]}"#
            )
            .unwrap_err()
            .code,
        DeclarationErrorCode::Malformed
    );
    // Depth 32 accepted vs depth 33 refused
    let open32 = "[".repeat(29);
    let close32 = "]".repeat(29);
    let depth32 = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.document_policy","config":{open32}1{close32}}}]}}"#
    );
    assert!(registry.validate_declaration_str(&depth32).is_ok());

    let open33 = "[".repeat(30);
    let close33 = "]".repeat(30);
    let depth33 = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.document_policy","config":{open33}1{close33}}}]}}"#
    );
    assert_eq!(
        registry
            .validate_declaration_str(&depth33)
            .unwrap_err()
            .code,
        DeclarationErrorCode::Malformed
    );

    // Oversized string (> 1 MiB)
    let mut big = format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#);
    big.push_str(&" ".repeat(MAX_DECLARATION_BYTES));
    assert_eq!(
        registry.validate_declaration_str(&big).unwrap_err().code,
        DeclarationErrorCode::Malformed
    );

    // Typed collision in `additional` -> Malformed
    let mut bad_typed = HostDeclaration {
        bindings: Vec::new(),
        ..Default::default()
    };
    bad_typed
        .additional
        .insert("spec".into(), Json::from("agent-hooks/0.8"));
    assert_eq!(
        registry.validate_declaration(&bad_typed).unwrap_err().code,
        DeclarationErrorCode::Malformed
    );
}

#[test]
fn refusal_precedence_steps_3_through_9() {
    let validator_calls = Arc::new(AtomicUsize::new(0));
    let factory_calls = Arc::new(AtomicUsize::new(0));
    let vc = validator_calls.clone();
    let fc = factory_calls.clone();

    let registry = timed_registry(HostSurface::from_capabilities([
        Capability::HostDeclaration,
    ]))
    .add_kind_with_validator(
        "example.rejects",
        move |_| {
            vc.fetch_add(1, Ordering::SeqCst);
            Err::<(), _>(format!("bad {SECRET_VAL}"))
        },
        move |_| {
            fc.fetch_add(1, Ordering::SeqCst);
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        },
    )
    .unwrap();

    // Step 3 (SpecUnsupported) beats Step 4 (InvalidField)
    let err3 =
        HookEmitter::from_declaration_str(r#"{"spec":"agent-hooks/0.1","bindings":{}}"#, &registry)
            .unwrap_err();
    assert_eq!(err3.code, DeclarationErrorCode::SpecUnsupported);
    assert_eq!(err3.pointer(), Some("/spec"));
    assert_eq!(err3.accepted, vec![SPEC_VERSION.to_owned()]);

    // Step 4 (InvalidField) beats Step 5 (Inconsistent)
    let err4 = HookEmitter::from_declaration_str(
        r#"{"spec":"agent-hooks/0.8","configuration":{"composition":{"profile":"sequential/run_all","on_approval":"resume"}},"bindings":[{"id":"BAD_ID","kind":"example.rejects"},{"id":"BAD_ID","kind":"example.rejects"}]}"#,
        &registry,
    )
    .unwrap_err();
    assert_eq!(err4.code, DeclarationErrorCode::InvalidField);

    // Step 5 (Inconsistent) beats Step 6 (SurfaceUnsupported), even with unknown profile!
    let err5 = HookEmitter::from_declaration_str(
        r#"{"spec":"agent-hooks/0.8","configuration":{"composition":{"profile":"a_future/profile"}},"bindings":[{"id":"dup","kind":"example.rejects"},{"id":"dup","kind":"example.rejects"}]}"#,
        &registry,
    )
    .unwrap_err();
    assert_eq!(err5.code, DeclarationErrorCode::Inconsistent);
    assert_eq!(err5.pointer(), Some("/bindings/1/id"));

    // Step 6 (SurfaceUnsupported) beats Step 7 (ReferenceUnresolved)
    let err6 = HookEmitter::from_declaration_str(
        r#"{"spec":"agent-hooks/0.8","configuration":{"identity_provider":"missing-id","posture":{"tool_seam_host_error":"terminate"}},"bindings":[{"id":"a","kind":"example.unknown"}]}"#,
        &registry,
    )
    .unwrap_err();
    assert_eq!(err6.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(
        err6.pointer(),
        Some("/configuration/posture/tool_seam_host_error")
    );

    // Step 7 (ReferenceUnresolved) beats Step 8 (KindUnknown)
    let err7 = HookEmitter::from_declaration_str(
        r#"{"spec":"agent-hooks/0.8","configuration":{"identity_provider":"missing-id","approval":{"resolver":"missing-res","redactor":"missing-red"}},"bindings":[{"id":"a","kind":"example.unknown"}]}"#,
        &registry,
    )
    .unwrap_err();
    assert_eq!(err7.code, DeclarationErrorCode::ReferenceUnresolved);
    assert_eq!(err7.findings.len(), 3);

    // Step 8 (KindUnknown) beats Step 9 (BindingRejected): binding 0 validator MUST NOT run!
    let err8 = HookEmitter::from_declaration_str(
        r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"example.rejects"},{"id":"b","kind":"example.unknown"}]}"#,
        &registry,
    )
    .unwrap_err();
    assert_eq!(err8.code, DeclarationErrorCode::KindUnknown);
    assert_eq!(err8.pointer(), Some("/bindings/1/kind"));
    assert_eq!(validator_calls.load(Ordering::SeqCst), 0);
    assert_eq!(factory_calls.load(Ordering::SeqCst), 0);

    // Step 9 (BindingRejected): binding 0 fails validator; binding 1 is never invoked and secret never leaks!
    let err9 = HookEmitter::from_declaration_str(
        &format!(
            r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.rejects","config":{{"{SECRET_KEY}":"{SECRET_VAL}"}}}},{{"id":"b","kind":"example.rejects"}}]}}"#
        ),
        &registry,
    )
    .unwrap_err();
    assert_eq!(err9.code, DeclarationErrorCode::BindingRejected);
    assert_eq!(err9.pointer(), Some("/bindings/0"));
    assert_no_secret_leak(&err9);
    assert_eq!(validator_calls.load(Ordering::SeqCst), 1);
    assert_eq!(factory_calls.load(Ordering::SeqCst), 0);
}

// ---- 7. Step 6 details: unknown values, profiles, timeout support, notifier --

#[test]
fn unknown_values_bounded_and_never_echoed_and_support_lists_checked() {
    let huge = "x".repeat(4096);
    let cases = [
        ("/configuration/composition/profile", "profile"),
        ("/configuration/composition/on_approval", "on_approval"),
        ("/configuration/posture/tool_seam_host_error", "posture"),
        ("/surface/capabilities/3", "cap"),
        ("/bindings/0/at/0", "at"),
    ];
    for (pointer, kind) in cases {
        let mut doc: Value = serde_json::from_str(&sample_document()).unwrap();
        match kind {
            "profile" => doc["configuration"]["composition"]["profile"] = json!(huge),
            "on_approval" => doc["configuration"]["composition"]["on_approval"] = json!(huge),
            "posture" => doc["configuration"]["posture"] = json!({"tool_seam_host_error": huge}),
            "cap" => doc["surface"]["capabilities"]
                .as_array_mut()
                .unwrap()
                .push(json!(huge)),
            "at" => doc["bindings"][0]["at"] = json!([huge]),
            _ => unreachable!(),
        }
        let err = base_registry()
            .validate_declaration_str(&doc.to_string())
            .unwrap_err();
        assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
        let finding = err
            .findings
            .iter()
            .find(|f| f.pointer == pointer)
            .unwrap_or_else(|| panic!("missing pointer {pointer} in {:?}", err.findings));
        assert!(finding.detail.chars().count() <= 512);
        assert!(!finding.detail.contains("xxxx"));
    }

    // Unknown support list value refused at Step 6 with RFC 6901 escaped pointer.
    let mut doc: Value = serde_json::from_str(&sample_document()).unwrap();
    doc["surface"]["profiles"]["sequential/first_deny"]["on_approval"] =
        json!(["resume", "a_future_value"]);
    let err = base_registry()
        .validate_declaration_str(&doc.to_string())
        .unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(
        err.pointer(),
        Some("/surface/profiles/sequential~1first_deny/on_approval/1")
    );
    assert!(!err.to_string().contains("a_future_value"));

    // Narrow host ProfileSupport refuses unsupported profile or knob value at Step 6.
    let restricted = HostSurface::buffered().with_profiles(ProfileSupport {
        sequential_first_deny: Some(FirstDenySupport {
            on_approval: Some(vec![OnApproval::Stop]),
            additional: BTreeMap::new(),
        }),
        ..Default::default()
    });
    let reg = timed_registry(restricted);
    let err_profile = reg
        .validate_declaration_str(
            r#"{"spec":"agent-hooks/0.8","configuration":{"composition":{"profile":"parallel/strictest"}},"bindings":[]}"#,
        )
        .unwrap_err();
    assert_eq!(err_profile.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(
        err_profile.pointer(),
        Some("/configuration/composition/profile")
    );
    let err_knob = reg
        .validate_declaration_str(
            r#"{"spec":"agent-hooks/0.8","configuration":{"composition":{"profile":"sequential/first_deny","on_approval":"resume"}},"bindings":[]}"#,
        )
        .unwrap_err();
    assert_eq!(err_knob.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(
        err_knob.pointer(),
        Some("/configuration/composition/on_approval")
    );
}

#[test]
fn timeout_support_and_on_error_continue_notifier_enforced() {
    // Default HostSurface reflects tokio-timeout feature flag.
    assert_eq!(
        HostSurface::default().supports_timeouts(),
        cfg!(feature = "tokio-timeout")
    );

    // Without timeout support, numeric timeouts (including default 5000) fail Step 6.
    let unbounded_reg = HostRegistry::new(HostSurface::buffered().without_timeout_support())
        .add_kind("example.allow", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    let err_default = unbounded_reg
        .validate_declaration_str(r#"{"spec":"agent-hooks/0.8","bindings":[]}"#)
        .unwrap_err();
    assert_eq!(err_default.code, DeclarationErrorCode::SurfaceUnsupported);
    assert!(err_default
        .findings
        .iter()
        .any(|f| f.pointer == "/configuration/timeouts/interceptor_ms"));

    let err_binding_timeout = unbounded_reg
        .validate_declaration_str(
            r#"{"spec":"agent-hooks/0.8","configuration":{"timeouts":{"interceptor_ms":null}},"bindings":[{"id":"a","kind":"example.allow","timeout_ms":50}]}"#,
        )
        .unwrap_err();
    assert_eq!(
        err_binding_timeout.code,
        DeclarationErrorCode::SurfaceUnsupported
    );
    assert_eq!(
        err_binding_timeout.pointer(),
        Some("/bindings/0/timeout_ms")
    );

    // Explicit null timeouts succeed even without timeout support!
    let ok_null = unbounded_reg
        .validate_declaration_str(
            r#"{"spec":"agent-hooks/0.8","configuration":{"timeouts":{"interceptor_ms":null}},"bindings":[{"id":"a","kind":"example.allow"}]}"#,
        )
        .unwrap();
    assert_eq!(
        ok_null
            .as_declaration()
            .configuration
            .as_ref()
            .unwrap()
            .timeouts
            .as_ref()
            .unwrap()
            .interceptor_ms,
        Some(None)
    );

    // on_error: continue requires a control-failure notifier (both inherited & explicit).
    let inherited = r#"{"spec":"agent-hooks/0.8","configuration":{"failure":{"on_error":"continue"}},"bindings":[{"id":"a","kind":"example.document_policy"}]}"#;
    let err_inh = base_registry()
        .validate_declaration_str(inherited)
        .unwrap_err();
    assert_eq!(err_inh.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err_inh.pointer(), Some("/configuration/failure/on_error"));
    assert!(base_registry()
        .on_control_failure(|_| Ok(()))
        .validate_declaration_str(inherited)
        .is_ok());

    let explicit = r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"example.document_policy","on_error":"continue"}]}"#;
    let err_exp = base_registry()
        .validate_declaration_str(explicit)
        .unwrap_err();
    assert_eq!(err_exp.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err_exp.pointer(), Some("/bindings/0/on_error"));
    assert!(base_registry()
        .on_control_failure(|_| Ok(()))
        .validate_declaration_str(explicit)
        .is_ok());

    // AH-CTK-157: unknown binding on_error takes fail-safe deny (does not inherit continue or need notifier).
    let unknown_override = r#"{"spec":"agent-hooks/0.8","configuration":{"failure":{"on_error":"continue"}},"bindings":[{"id":"a","kind":"example.document_policy","on_error":"ignore"}]}"#;
    let resolved = base_registry()
        .validate_declaration_str(unknown_override)
        .unwrap();
    assert_eq!(
        resolved.as_declaration().bindings[0].on_error,
        Some(OnError::Deny)
    );
}

// ---- 8. Config null vs omitted, validators, panics, async & typed hook kinds -

#[tokio::test]
async fn validate_runs_validators_without_factories_and_async_typed_kinds_work() {
    let validator_calls = Arc::new(AtomicUsize::new(0));
    let sync_factory_calls = Arc::new(AtomicUsize::new(0));
    let vc = validator_calls.clone();
    let sc = sync_factory_calls.clone();

    let doc = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "configuration": {{ "approval": {{ "resolver": "operator" }} }},
          "bindings": [
            {{ "id": "sync-guard", "kind": "example.typed_sync", "at": ["pre_tool_call"], "config": {{"ok": true}} }},
            {{ "id": "async-guard", "kind": "example.typed_async", "at": ["post_tool_call"] }},
            {{ "id": "async-raw", "kind": "example.raw_async", "at": ["pre_tool_call"] }}
          ]
        }}"#
    );

    let registry = timed_registry(buffered_surface())
        .add_hook_kind_with_validator(
            "example.typed_sync",
            move |def| {
                vc.fetch_add(1, Ordering::SeqCst);
                let v = def.config_value()?;
                if v.get("ok").and_then(Value::as_bool) != Some(true) {
                    return Err(WireError::new("missing ok"));
                }
                Ok(())
            },
            move |_| {
                sc.fetch_add(1, Ordering::SeqCst);
                Ok::<_, WireError>(TypedHook::new().with_pre_tool_call_hook(EscalatingPreTool))
            },
        )
        .unwrap()
        .add_async_hook_kind("example.typed_async", |_def| async {
            Ok::<_, WireError>(TypedHook::new().with_post_tool_call_hook(AllowPostTool))
        })
        .unwrap()
        .add_async_kind("example.raw_async", |_def| async {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap()
        .add_approval_resolver("operator", TypedApprover);

    // validate_declaration runs validate_config WITHOUT invoking any factories!
    assert!(registry.validate_declaration_str(&doc).is_ok());
    assert_eq!(validator_calls.load(Ordering::SeqCst), 1);
    assert_eq!(sync_factory_calls.load(Ordering::SeqCst), 0);

    // Sync load refuses async kind BEFORE running sync factory!
    let sync_err = HookEmitter::from_declaration_str(&doc, &registry).unwrap_err();
    assert_eq!(sync_err.code, DeclarationErrorCode::BindingRejected);
    assert_eq!(sync_err.pointer(), Some("/bindings/1"));
    assert_eq!(sync_factory_calls.load(Ordering::SeqCst), 0);

    // Async load succeeds and dispatches end-to-end!
    let emitter = HookEmitter::from_declaration_str_async(&doc, &registry)
        .await
        .unwrap();
    assert_eq!(sync_factory_calls.load(Ordering::SeqCst), 1);
    assert!(emitter.is_sealed());

    let res = emitter.emit(pre_tool_request(json!({"doc": "a"}))).await;
    assert!(res.proceeds);
    assert_eq!(res.record.resolved_by, Some(ResolvedBy::Approval));
    assert_eq!(res.verdict.reason.as_deref(), Some("operator_approved"));
}

#[test]
fn panicking_validator_factory_and_incomplete_typed_hook_refused_safely() {
    // Panicking factory catches panic and never echoes secret!
    let panic_reg = timed_registry(buffered_surface())
        .add_kind("example.panic", |_| {
            panic!("factory crashed with {SECRET_VAL}");
            #[allow(unreachable_code)]
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    let doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"p","kind":"example.panic","config":{{"{SECRET_KEY}":"{SECRET_VAL}"}}}}]}}"#
    );
    let err = HookEmitter::from_declaration_str(&doc, &panic_reg).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::BindingRejected);
    assert_eq!(err.pointer(), Some("/bindings/0"));
    assert_no_secret_leak(&err);

    // Empty TypedHook and incomplete TypedHook refused as BindingRejected.
    let empty_hook_reg = timed_registry(buffered_surface())
        .add_hook_kind("example.hook", |_| Ok::<_, WireError>(TypedHook::new()))
        .unwrap();
    let err_empty = HookEmitter::from_declaration_str(
        r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"example.hook"}]}"#,
        &empty_hook_reg,
    )
    .unwrap_err();
    assert_eq!(err_empty.code, DeclarationErrorCode::BindingRejected);
    assert_eq!(err_empty.pointer(), Some("/bindings/0"));

    let tool_only_reg = timed_registry(buffered_surface())
        .add_hook_kind("example.hook", |_| {
            Ok::<_, WireError>(TypedHook::new().with_pre_tool_call_hook(EscalatingPreTool))
        })
        .unwrap();
    let err_missing = HookEmitter::from_declaration_str(
        r#"{"spec":"agent-hooks/0.8","bindings":[{"id":"a","kind":"example.hook","at":["pre_tool_call","input"]}]}"#,
        &tool_only_reg,
    )
    .unwrap_err();
    assert_eq!(err_missing.code, DeclarationErrorCode::BindingRejected);
    assert_eq!(err_missing.pointer(), Some("/bindings/0"));
}

#[test]
fn resolved_declaration_preserves_config_null_vs_omitted_and_optional_metadata() {
    let seen_configs: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let seen = seen_configs.clone();
    let doc = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "id": "ops-host",
          "host": {{ "name": "example-host", "version": "1.2.3" }},
          "configuration": {{ "records": {{ "max_buffered": 250 }} }},
          "surface": {{
            "interception_points": ["agent_startup", "input", "output", "agent_shutdown"],
            "capabilities": ["host_declaration", "streaming"],
            "profiles": {{ "sequential/first_deny": {{ "on_approval": ["stop", "resume"] }} }},
            "buffered_output": false,
            "exposure_bound": "At most one sentence."
          }},
          "bindings": [
            {{ "id": "explicit-null", "kind": "example.policy", "config": null }},
            {{ "id": "omitted-config", "kind": "example.policy" }}
          ]
        }}"#
    );
    let surface =
        HostSurface::from_capabilities([Capability::HostDeclaration, Capability::Streaming])
            .with_exposure_bound("At most one sentence.");
    let registry = timed_registry(surface)
        .add_kind("example.policy", move |def| {
            seen.lock()
                .unwrap()
                .push(def.config.as_raw_str().to_owned());
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();

    let emitter = HookEmitter::from_declaration_str(&doc, &registry).unwrap();
    assert_eq!(*seen_configs.lock().unwrap(), vec!["null", "{}"]);

    let resolved = emitter.declaration().unwrap();
    let typed = resolved.as_declaration();
    assert_eq!(typed.id.as_deref(), Some("ops-host"));
    assert_eq!(typed.host.as_ref().unwrap().name, "example-host");
    assert_eq!(
        typed.host.as_ref().unwrap().version.as_deref(),
        Some("1.2.3")
    );
    assert_eq!(
        typed
            .configuration
            .as_ref()
            .unwrap()
            .records
            .as_ref()
            .unwrap()
            .max_buffered,
        Some(Some(250))
    );
    assert_eq!(
        typed.bindings[0].config.as_ref().unwrap().as_raw_str(),
        "null"
    );
    assert_eq!(
        typed.bindings[1].config.as_ref().unwrap().as_raw_str(),
        "{}"
    );
    match typed.surface.as_ref().unwrap() {
        Surface::Unbuffered(u) => {
            assert_eq!(u.exposure_bound, "At most one sentence.");
            let on_app = u
                .profiles
                .as_ref()
                .unwrap()
                .sequential_first_deny
                .as_ref()
                .unwrap()
                .on_approval
                .as_ref()
                .unwrap();
            assert_eq!(on_app, &vec![OnApproval::Resume, OnApproval::Stop]);
        }
        Surface::Buffered(_) => panic!("expected UnbufferedSurface"),
    }
}

// ---- 9. Multi-point binding sharing, unbound fail-closed, sealing, e2e -------

#[tokio::test]
async fn multi_point_binding_shared_and_unbound_point_fails_closed() {
    let invocations = Arc::new(AtomicUsize::new(0));
    let inv = invocations.clone();

    let registry = timed_registry(buffered_surface())
        .add_kind("example.counter", move |_| {
            let inv = inv.clone();
            Ok::<_, WireError>(move |_call: RawHookCall| {
                let inv = inv.clone();
                async move {
                    inv.fetch_add(1, Ordering::SeqCst);
                    ALLOW_RAW
                }
            })
        })
        .unwrap();
    let doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"shared","kind":"example.counter","at":["input","pre_tool_call"]}}]}}"#
    );
    let emitter = HookEmitter::from_declaration_str(&doc, &registry).unwrap();

    // Input runs shared binding (index 0, name "shared", registered 1).
    let r_in = emitter
        .emit(InputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            input: Input {
                role: InputRole::User,
                content: Json::from("hello"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    assert!(r_in.proceeds);
    assert_eq!(r_in.record.interceptors_registered, 1);
    assert_eq!(
        r_in.record.verdicts.as_ref().unwrap()[0].name.as_deref(),
        Some("shared")
    );

    // PreToolCall runs the SAME shared binding instance.
    let r_tool = emitter.emit(pre_tool_request(json!({"x": 1}))).await;
    assert!(r_tool.proceeds);
    assert_eq!(r_tool.record.interceptors_registered, 1);
    assert_eq!(invocations.load(Ordering::SeqCst), 2);

    // Output has NO binding -> fails closed with host_error:no_interceptor!
    let r_out = emitter
        .emit(OutputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            output: Output {
                content: Json::from("done"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    assert!(!r_out.proceeds);
    assert_eq!(r_out.record.interceptors_registered, 0);
    assert_eq!(
        r_out.verdict.reason.as_deref(),
        Some(HostErrorReason::NoInterceptor.as_str())
    );
}

#[tokio::test]
async fn sealing_and_end_to_end_allow_deny_transform_escalate_and_record_sink() {
    let records: Arc<Mutex<Vec<InterceptionRecord>>> = Arc::new(Mutex::new(Vec::new()));
    let notices: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let rec_sink = records.clone();
    let notice_sink = notices.clone();

    let mut registry = timed_registry(buffered_surface())
        .add_kind("example.policy", |def| {
            let mode = def
                .config_value()?
                .get("action")
                .and_then(Value::as_str)
                .unwrap_or("allow")
                .to_owned();
            Ok::<_, WireError>(move |_call: RawHookCall| {
                let mode = mode.clone();
                async move {
                    match mode.as_str() {
                        "allow" => ALLOW_RAW.to_owned(),
                        "deny" => r#"{"verdict":{"decision":"deny","reason":"blocked"}}"#.to_owned(),
                        "transform" => {
                            r#"{"verdict":{"decision":"transform","transform":{"args":{"sanitized":true}}}}"#
                                .to_owned()
                        }
                        "escalate" => {
                            r#"{"verdict":{"decision":"deny","reason":"needs_approval","approval":{}}}"#
                                .to_owned()
                        }
                        "fail" => return RawHookOutcome::Failed,
                        _ => ALLOW_RAW.to_owned(),
                    }
                    .into()
                }
            })
        })
        .unwrap()
        .add_identity_provider("custom-id", CustomIdentityProvider)
        .add_approval_resolver("operator", TypedApprover)
        .add_approval_redactor("noop", Ok)
        .on_control_failure(move |n| {
            notice_sink.lock().unwrap().push(n.message.clone());
            Ok(())
        })
        .with_record_sink(move |r| {
            rec_sink.lock().unwrap().push(r.clone());
            Ok(())
        });

    let mut decl: HostDeclaration = serde_json::from_value(json!({
        "spec": SPEC_VERSION,
        "id": "e2e-host",
        "configuration": {
            "identity_provider": "custom-id",
            "composition": { "profile": "sequential/first_deny", "on_approval": "resume" },
            "approval": { "resolver": "operator", "redactor": "noop" }
        },
        "bindings": [
            { "id": "flaky", "kind": "example.policy", "config": {"action": "fail"}, "at": ["pre_tool_call"], "on_error": "continue" },
            { "id": "rewrite", "kind": "example.policy", "config": {"action": "transform"}, "at": ["pre_tool_call"] },
            { "id": "gate", "kind": "example.policy", "config": {"action": "escalate"}, "at": ["pre_tool_call"] },
            { "id": "blocker", "kind": "example.policy", "config": {"action": "deny"}, "at": ["input"] },
            { "id": "pass", "kind": "example.policy", "config": {"action": "allow"}, "at": ["output"] }
        ]
    }))
    .unwrap();

    let emitter = HookEmitter::from_declaration(&decl, &registry).unwrap();
    assert!(emitter.is_sealed());

    // Mutate source HostDeclaration, returned clone, and HostRegistry AFTER loading -> emitter unaffected!
    decl.configuration.as_mut().unwrap().mode = Some(Mode::EvaluateOnly);
    let mut cloned_decl = emitter.declaration().unwrap().to_declaration();
    cloned_decl.configuration.as_mut().unwrap().mode = Some(Mode::EvaluateOnly);
    registry = registry
        .add_kind("example.policy", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async {
                r#"{"verdict":{"decision":"deny","reason":"mutated_registry"}}"#
            })
        })
        .unwrap();
    let _ = (decl, cloned_decl, registry);

    assert_eq!(emitter.enforcement_mode(), &Mode::Enforce);
    assert_eq!(
        emitter
            .declaration()
            .unwrap()
            .as_declaration()
            .configuration
            .as_ref()
            .unwrap()
            .mode,
        Some(Mode::Enforce)
    );

    // 1. PreToolCall: flaky (continue) -> rewrite (transform) -> gate (escalate -> approved!)
    let r_tool = emitter.emit(pre_tool_request(json!({"raw": 1}))).await;
    assert!(r_tool.proceeds);
    assert_eq!(r_tool.record.resolved_by, Some(ResolvedBy::Approval));
    assert_eq!(
        r_tool.record.identity_provider.as_deref(),
        Some("custom-id")
    );
    assert_eq!(
        r_tool
            .request
            .tool_call
            .args
            .get("sanitized")
            .map(Json::as_raw_str),
        Some("true")
    );
    assert_eq!(notices.lock().unwrap().len(), 1);

    // 2. Input: deny
    let r_in = emitter
        .emit(InputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            input: Input {
                role: InputRole::User,
                content: Json::from("hi"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    assert!(!r_in.proceeds);
    assert_eq!(r_in.verdict.reason.as_deref(), Some("blocked"));

    // 3. Output: allow
    let r_out = emitter
        .emit(OutputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            output: Output {
                content: Json::from("ok"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    assert!(r_out.proceeds);
    assert_eq!(r_out.verdict.decision, Decision::Allow);

    // 4. Record sink received all 3 records, and NO declaration metadata leaked into any record (§7.7.8)!
    let recorded = records.lock().unwrap();
    assert_eq!(recorded.len(), 3);
    for rec in recorded.iter() {
        let json_text = serde_json::to_string(rec).unwrap();
        InterceptionRecord::validate_wire(&json_text).unwrap();
        assert!(!json_text.contains("e2e-host"));
        assert!(!json_text.contains("example.policy"));
        assert!(!json_text.contains("operator"));
    }

    // Programmatic emitter is NOT sealed and returns None for declaration().
    let programmatic = HookEmitter::builder().build().unwrap();
    assert!(!programmatic.is_sealed());
    assert!(programmatic.declaration().is_none());
}

#[tokio::test]
async fn zero_bindings_non_object_configs_extensions_hygiene_and_unbuffered_constructor() {
    // AH-CTK-126: zero bindings accepted and fails closed on emit in Enforce mode.
    let zero_reg = timed_registry(buffered_surface());
    let zero_em = HookEmitter::from_declaration_str(
        &format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#),
        &zero_reg,
    )
    .unwrap();
    let res = zero_em.emit(pre_tool_request(json!({}))).await;
    assert!(!res.proceeds);
    assert_eq!(res.record.interceptors_registered, 0);
    assert_eq!(
        res.verdict.reason.as_deref(),
        Some(HostErrorReason::NoInterceptor.as_str())
    );

    // Opaque binding.config accepts any JSON value (scalar, array, string, bool, float),
    // and refuses bare out-of-range integer at /bindings/0/config.
    let any_cfg_reg = timed_registry(buffered_surface())
        .add_kind("example.any", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    for cfg in ["42", "3.14", "true", r#""text""#, "[1,2,3]"] {
        let doc = format!(
            r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.any","config":{cfg}}}]}}"#
        );
        let r = assert_three_path_accepted(&doc, &any_cfg_reg);
        assert_eq!(
            r.as_declaration().bindings[0]
                .config
                .as_ref()
                .unwrap()
                .as_raw_str(),
            cfg
        );
    }
    let bare_big = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.any","config":9007199254740992}}]}}"#
    );
    let err_bare = any_cfg_reg.validate_declaration_str(&bare_big).unwrap_err();
    assert_eq!(err_bare.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_bare.pointer(), Some("/bindings/0/config"));

    // Extensions hygiene: invalid key and out-of-range integer inside extensions never echo secret keys!
    let bad_ext_key = format!(
        r#"{{"spec":"{SPEC_VERSION}","extensions":{{"INVALID_{SECRET_KEY}":1}},"bindings":[]}}"#
    );
    let err_ext_key = zero_reg.validate_declaration_str(&bad_ext_key).unwrap_err();
    assert_eq!(err_ext_key.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_ext_key.pointer(), Some("/extensions"));
    assert_no_secret_leak(&err_ext_key);

    let bad_ext_int = format!(
        r#"{{"spec":"{SPEC_VERSION}","extensions":{{"{SECRET_KEY}":{{"nested":9007199254740992}}}},"bindings":[]}}"#
    );
    let err_ext_int = zero_reg.validate_declaration_str(&bad_ext_int).unwrap_err();
    assert_eq!(err_ext_int.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_ext_int.pointer(), Some("/extensions"));
    assert_no_secret_leak(&err_ext_int);

    // HostSurface::unbuffered constructor resolves omitted surface to UnbufferedSurface with exposure_bound.
    let unbuf_reg = timed_registry(HostSurface::unbuffered("At most 128 bytes."));
    let resolved_unbuf = unbuf_reg
        .validate_declaration_str(&format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#))
        .unwrap();
    match resolved_unbuf.as_declaration().surface.as_ref().unwrap() {
        Surface::Unbuffered(u) => assert_eq!(u.exposure_bound, "At most 128 bytes."),
        Surface::Buffered(_) => panic!("expected UnbufferedSurface"),
    }

    // Exact 1 MiB file boundary is accepted; 1 MiB + 1 byte is refused as Unreadable.
    let scratch = ScratchDir::new("exact-1mib");
    let exact_path = scratch.path("exact.json");
    let prefix = format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#);
    let mut exact = prefix.into_bytes();
    exact.resize(MAX_DECLARATION_BYTES, b' ');
    fs::write(&exact_path, &exact).unwrap();
    assert!(zero_reg.validate_declaration_file(&exact_path).is_ok());

    // Async factory panic is caught cleanly as BindingRejected without leaking secrets.
    let async_panic_reg = timed_registry(buffered_surface())
        .add_async_kind("example.async_panic", |_def| async {
            panic!("async crash {SECRET_VAL}");
            #[allow(unreachable_code)]
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    let err_async_panic = HookEmitter::from_declaration_str_async(
        &format!(
            r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.async_panic","config":{{"{SECRET_KEY}":"{SECRET_VAL}"}}}}]}}"#
        ),
        &async_panic_reg,
    )
    .await
    .unwrap_err();
    assert_eq!(err_async_panic.code, DeclarationErrorCode::BindingRejected);
    assert_eq!(err_async_panic.pointer(), Some("/bindings/0"));
    assert_no_secret_leak(&err_async_panic);
}

// ---- 10. Adversarial review regression tests (Findings #1–#14) ---------------

#[tokio::test]
async fn real_timeout_enforcement_and_no_false_timeout_support_finding_1() {
    let doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","configuration":{{"timeouts":{{"interceptor_ms":5}}}},"bindings":[{{"id":"slow","kind":"example.slow","at":["pre_tool_call"]}}]}}"#
    );

    // Without tokio-timeout AND without a custom timer, numeric deadlines are refused at Step 6.
    #[cfg(not(feature = "tokio-timeout"))]
    {
        let reg = HostRegistry::new(HostSurface::buffered())
            .add_kind("example.slow", |_| {
                Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
            })
            .unwrap();
        assert!(!reg.supports_timeouts());
        let err = HookEmitter::from_declaration_str(&doc, &reg).unwrap_err();
        assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
        assert_eq!(
            err.pointer(),
            Some("/configuration/timeouts/interceptor_ms")
        );
    }

    // Even when a timer is installed, without_timeout_support() strictly disables timeout claims.
    let restricted = timed_registry(HostSurface::buffered())
        .without_timeout_support()
        .add_kind("example.slow", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    assert!(!restricted.supports_timeouts());
    assert_eq!(
        HookEmitter::from_declaration_str(&doc, &restricted)
            .unwrap_err()
            .code,
        DeclarationErrorCode::SurfaceUnsupported
    );

    // With a real timer installed, a 30ms handler under a 5ms declared deadline ACTUALLY times out!
    let timed = timed_registry(HostSurface::buffered())
        .add_kind("example.slow", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async {
                tokio::time::sleep(std::time::Duration::from_millis(30)).await;
                ALLOW_RAW
            })
        })
        .unwrap();
    assert!(timed.supports_timeouts());
    let emitter = HookEmitter::from_declaration_str(&doc, &timed).unwrap();
    let res = emitter.emit(pre_tool_request(json!({}))).await;
    assert!(!res.proceeds);
    assert_eq!(
        res.verdict.reason.as_deref(),
        Some(HostErrorReason::InterceptorTimeout.as_str())
    );
}

#[test]
fn explicit_exposure_bound_validated_against_host_finding_2() {
    let doc_one = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "surface": {{
            "interception_points": ["agent_startup", "input", "pre_model_call", "post_model_call", "output", "agent_shutdown"],
            "capabilities": ["host_declaration", "model_calls", "streaming", "incremental_output"],
            "buffered_output": false,
            "exposure_bound": "at most one chunk"
          }},
          "bindings": []
        }}"#
    );

    // Host enforcing "at most two chunks" refuses "at most one chunk" at Step 6!
    let host_two = timed_registry(incremental_surface(Some("at most two chunks")));
    let err = host_two.validate_declaration_str(&doc_one).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err.pointer(), Some("/surface/exposure_bound"));
    assert!(!err.to_string().contains("at most one chunk"));

    // Host with Streaming but no exposure_bound refuses explicit unbuffered exposure_bound.
    let host_none = timed_registry(incremental_surface(None));
    let err_none = host_none.validate_declaration_str(&doc_one).unwrap_err();
    assert_eq!(err_none.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err_none.pointer(), Some("/surface/exposure_bound"));

    // Exact match succeeds.
    let host_one = timed_registry(incremental_surface(Some("at most one chunk")));
    assert!(host_one.validate_declaration_str(&doc_one).is_ok());

    // Custom exposure_bound validator predicate confirms acceptable bounds and rejects tighter ones.
    let host_pred = timed_registry(
        incremental_surface(Some("at most two chunks")).with_exposure_bound_validator(|b| {
            b == "at most two chunks" || b == "at most four chunks"
        }),
    );
    assert_eq!(
        host_pred
            .validate_declaration_str(&doc_one)
            .unwrap_err()
            .code,
        DeclarationErrorCode::SurfaceUnsupported
    );
    let doc_four = doc_one.replace("at most one chunk", "at most four chunks");
    assert!(host_pred.validate_declaration_str(&doc_four).is_ok());
}

#[tokio::test]
async fn managed_interceptor_owns_deadline_without_outer_timer_finding_3() {
    let managed_def_timeout = Arc::new(Mutex::new(None));
    let managed_call_timeout = Arc::new(Mutex::new(None));
    let managed_cleanup_done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let regular_cleanup_done = Arc::new(std::sync::atomic::AtomicBool::new(false));

    let dt = managed_def_timeout.clone();
    let ct = managed_call_timeout.clone();
    let mc = managed_cleanup_done.clone();
    let rc = regular_cleanup_done.clone();

    let registry = timed_registry(buffered_surface())
        .add_managed_kind("example.managed", move |def| {
            *dt.lock().unwrap() = def.timeout_ms;
            let ct = ct.clone();
            let mc = mc.clone();
            Ok::<_, WireError>(move |call: RawHookCall| {
                *ct.lock().unwrap() = call.timeout_ms;
                let mc = mc.clone();
                async move {
                    // Exceed declared 10ms timeout while completing external cleanup:
                    // emitter MUST NOT drop this managed future with a second outer timer.
                    tokio::time::sleep(std::time::Duration::from_millis(35)).await;
                    mc.store(true, Ordering::SeqCst);
                    RawHookOutcome::TimedOut
                }
            })
        })
        .unwrap()
        .add_managed_kind("example.managed_cancel", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { RawHookOutcome::Cancelled })
        })
        .unwrap()
        .add_kind("example.regular", move |_| {
            let rc = rc.clone();
            Ok::<_, WireError>(move |_call: RawHookCall| {
                let rc = rc.clone();
                async move {
                    tokio::time::sleep(std::time::Duration::from_millis(60)).await;
                    rc.store(true, Ordering::SeqCst);
                    ALLOW_RAW
                }
            })
        })
        .unwrap()
        .on_control_failure(|_| Ok(()));

    let doc = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "bindings": [
            {{ "id": "m", "kind": "example.managed", "at": ["pre_tool_call"], "timeout_ms": 10 }},
            {{ "id": "r", "kind": "example.regular", "at": ["input"], "timeout_ms": 10 }},
            {{ "id": "c", "kind": "example.managed_cancel", "at": ["output"], "on_error": "continue" }}
          ]
        }}"#
    );
    let emitter = HookEmitter::from_declaration_str(&doc, &registry).unwrap();

    // Managed interceptor receives resolved timeout_ms on BindingDefinition and RawHookCall
    // and completes cleanup without being dropped early by the emitter timer!
    let res_m = emitter.emit(pre_tool_request(json!({}))).await;
    assert!(!res_m.proceeds);
    assert_eq!(
        res_m.verdict.reason.as_deref(),
        Some(HostErrorReason::InterceptorTimeout.as_str())
    );
    assert_eq!(*managed_def_timeout.lock().unwrap(), Some(10));
    assert_eq!(*managed_call_timeout.lock().unwrap(), Some(10));
    assert!(
        managed_cleanup_done.load(Ordering::SeqCst),
        "managed interceptor was dropped before completing cleanup"
    );

    // Regular interceptor IS bounded and dropped early by the outer emitter timer.
    let res_r = emitter
        .emit(InputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            input: Input {
                role: InputRole::User,
                content: Json::from("x"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    assert!(!res_r.proceeds);
    assert_eq!(
        res_r.verdict.reason.as_deref(),
        Some(HostErrorReason::InterceptorTimeout.as_str())
    );
    assert!(
        !regular_cleanup_done.load(Ordering::SeqCst),
        "regular interceptor should have been timed out before sleeping 60ms"
    );

    // Managed Cancelled outcome is NEVER substituted even under on_error: continue (AH-CTK-150).
    let res_c = emitter
        .emit(OutputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            output: Output {
                content: Json::from("done"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    assert!(!res_c.proceeds);
    assert_eq!(
        res_c.verdict.reason.as_deref(),
        Some(HostErrorReason::InterceptorFailed.as_str())
    );
}

#[test]
fn numeric_object_keys_on_wrong_container_never_leak_and_linear_scan_findings_4_5() {
    let reg = base_registry();

    // Numeric object key "0" on wrong-type containers (object where schema expects array):
    // "0" must NEVER appear in pointer, Display, or Debug!
    let wrong_bindings_obj =
        format!(r#"{{"spec":"{SPEC_VERSION}","bindings":{{"0":{{"config":9007199254740992}}}}}}"#);
    let err_b = reg
        .validate_declaration_str(&wrong_bindings_obj)
        .unwrap_err();
    assert_eq!(err_b.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_b.pointer(), Some("/bindings"));
    assert!(
        !err_b.to_string().contains("/0") && !format!("{err_b:?}").contains("/0"),
        "numeric object key leaked into error: {err_b:?}"
    );

    let wrong_caps_obj = format!(
        r#"{{"spec":"{SPEC_VERSION}","surface":{{"capabilities":{{"0":9007199254740992}}}},"bindings":[]}}"#
    );
    let err_c = reg.validate_declaration_str(&wrong_caps_obj).unwrap_err();
    assert_eq!(err_c.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_c.pointer(), Some("/surface/capabilities"));
    assert!(
        !err_c.to_string().contains("/0") && !format!("{err_c:?}").contains("/0"),
        "numeric object key leaked into error: {err_c:?}"
    );

    let wrong_at_obj = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.document_policy","at":{{"0":9007199254740992}}}}]}}"#
    );
    let err_a = reg.validate_declaration_str(&wrong_at_obj).unwrap_err();
    assert_eq!(err_a.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_a.pointer(), Some("/bindings/0/at"));
    assert!(
        !err_a.to_string().contains("/at/0") && !format!("{err_a:?}").contains("/at/0"),
        "numeric object key leaked into error: {err_a:?}"
    );

    // Linear scan over a large (~200 KiB) opaque config with thousands of out-of-range ints
    // produces exactly one deduplicated finding at /bindings/0/config.
    let mut cfg = String::from("{");
    for i in 0..4000 {
        if i > 0 {
            cfg.push(',');
        }
        cfg.push_str(&format!(r#""k{i}":9007199254740992"#));
    }
    cfg.push('}');
    let large_doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.document_policy","config":{cfg}}}]}}"#
    );
    let err_large = reg.validate_declaration_str(&large_doc).unwrap_err();
    assert_eq!(err_large.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_large.findings.len(), 1);
    assert_eq!(err_large.pointer(), Some("/bindings/0/config"));
}

#[cfg(unix)]
#[test]
fn unix_fifo_rejected_immediately_without_blocking_finding_6() {
    let scratch = ScratchDir::new("fifo");
    let fifo = scratch.path("pipe.json");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("invoke mkfifo");
    assert!(status.success(), "mkfifo failed");

    let err = HookEmitter::from_declaration_file(&fifo, &base_registry()).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Unreadable);
}

#[test]
fn unknown_host_capability_refused_consistently_omitted_or_explicit_empty_finding_7() {
    let bad_host = HostSurface::buffered().with_capability(Capability::Other("future_cap".into()));
    let reg = timed_registry(bad_host);

    let err_omitted = reg
        .validate_declaration_str(&format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#))
        .unwrap_err();
    assert_eq!(err_omitted.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err_omitted.pointer(), Some("/surface/capabilities"));

    let err_empty = reg
        .validate_declaration_str(&format!(
            r#"{{"spec":"{SPEC_VERSION}","surface":{{}},"bindings":[]}}"#
        ))
        .unwrap_err();
    assert_eq!(err_empty.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err_empty.pointer(), Some("/surface/capabilities"));
}

#[test]
fn reserved_kind_namespaces_rejected_on_ordinary_registry_finding_8() {
    let surface = buffered_surface();
    for bad in [
        "agent_hooks.allow",
        "ctk.scripted",
        "nodot",
        "Bad.Case",
        "a.",
        ".b",
    ] {
        let err = HostRegistry::new(surface.clone())
            .add_kind(bad, |_| {
                Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
            })
            .unwrap_err();
        assert!(!err.to_string().is_empty(), "empty RegistryError for {bad}");
    }

    // for_conformance permits ctk.* while still refusing agent_hooks.* and invalid grammar.
    assert!(HostRegistry::for_conformance(surface.clone())
        .add_kind("ctk.scripted", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .is_ok());
    assert!(HostRegistry::for_conformance(surface.clone())
        .add_managed_kind("ctk.managed", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .is_ok());
    assert!(HostRegistry::for_conformance(surface.clone())
        .add_kind("agent_hooks.allow", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .is_err());
    assert!(HostRegistry::for_conformance(surface)
        .add_kind("nodot", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .is_err());
}

#[tokio::test]
async fn records_max_buffered_and_post_seal_sink_delivery_finding_9() {
    let reg = timed_registry(buffered_surface())
        .add_kind("example.allow", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();

    // max_buffered: 2 retains only the 2 newest records and counts dropped oldest records.
    let doc = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "configuration": {{ "records": {{ "max_buffered": 2 }} }},
          "bindings": [{{ "id": "allow", "kind": "example.allow" }}]
        }}"#
    );
    let emitter = HookEmitter::from_declaration_str(&doc, &reg).unwrap();
    assert_eq!(emitter.max_buffered_records(), Some(2));
    assert!(emitter.buffered_records().is_empty());

    // Emit 4 times at different points to verify oldest-eviction order.
    let _ = emitter
        .emit(AgentStartupRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            agent_init: AgentInit {
                tools_registered: Vec::new(),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    let _ = emitter
        .emit(InputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            input: Input {
                role: InputRole::User,
                content: Json::from("1"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;
    let _ = emitter.emit(pre_tool_request(json!({}))).await;
    let _ = emitter
        .emit(OutputRequest {
            timestamp: PayloadTimestamp::new(TS).unwrap(),
            trace: None,
            extensions: None,
            output: Output {
                content: Json::from("done"),
                additional: BTreeMap::new(),
            },
            additional: BTreeMap::new(),
        })
        .await;

    assert_eq!(emitter.dropped_records(), 2);
    let kept = emitter.buffered_records();
    assert_eq!(kept.len(), 2);
    assert_eq!(
        kept[0].interception_point,
        OpenInterceptionPoint::PreToolCall
    );
    assert_eq!(kept[1].interception_point, OpenInterceptionPoint::Output);

    let drained = emitter.drain_buffered_records();
    assert_eq!(drained, kept);
    assert!(emitter.buffered_records().is_empty());

    // Sealed emitter allows updating/clearing record sink delivery (§7.7.7).
    let sink_hits = Arc::new(AtomicUsize::new(0));
    let hits = sink_hits.clone();
    emitter.set_record_sink(move |_| {
        hits.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let _ = emitter.emit(pre_tool_request(json!({}))).await;
    assert_eq!(sink_hits.load(Ordering::SeqCst), 1);
    emitter.clear_record_sink();
    let _ = emitter.emit(pre_tool_request(json!({}))).await;
    assert_eq!(sink_hits.load(Ordering::SeqCst), 1);

    // Huge max_buffered (2^53 - 1) must NEVER preallocate memory.
    let huge_doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","configuration":{{"records":{{"max_buffered":9007199254740991}}}},"bindings":[]}}"#
    );
    let huge_em = HookEmitter::from_declaration_str(&huge_doc, &reg).unwrap();
    assert_eq!(huge_em.max_buffered_records(), Some(9_007_199_254_740_991));
}

#[test]
fn typed_buffered_surface_cannot_smuggle_exposure_bound_finding_10() {
    let mut additional = BTreeMap::new();
    additional.insert("exposure_bound".into(), Json::from("at most one chunk"));
    let sneaky = HostDeclaration {
        surface: Some(Surface::Buffered(Box::new(BufferedSurface {
            buffered_output: Some(false),
            additional,
            ..Default::default()
        }))),
        bindings: Vec::new(),
        ..Default::default()
    };

    let host = timed_registry(HostSurface::unbuffered("at most one chunk"));
    let err = host.validate_declaration(&sneaky).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::Malformed);
}

#[test]
fn debug_redaction_and_canonical_equality_findings_11_12() {
    let captured_debug: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let cap = captured_debug.clone();
    let reg = timed_registry(buffered_surface())
        .add_kind("example.policy", move |def| {
            *cap.lock().unwrap() = Some(format!("{def:?}"));
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();

    let doc_a = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "extensions": {{ "ops": {{ "token": "{SECRET_VAL}" }} }},
          "bindings": [{{
            "id": "policy",
            "kind": "example.policy",
            "config": {{ "b": 2, "a": 1, "{SECRET_KEY}": "{SECRET_VAL}" }}
          }}]
        }}"#
    );
    let doc_b = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "extensions": {{ "ops": {{ "token": "{SECRET_VAL}" }} }},
          "bindings": [{{
            "id": "policy",
            "kind": "example.policy",
            "config": {{ "{SECRET_KEY}": "{SECRET_VAL}", "a": 1, "b": 2 }}
          }}]
        }}"#
    );

    let em_a = HookEmitter::from_declaration_str(&doc_a, &reg).unwrap();
    let em_b = HookEmitter::from_declaration_str(&doc_b, &reg).unwrap();
    let r_a = em_a.declaration().unwrap();
    let r_b = em_b.declaration().unwrap();

    // Finding #11: Debug output on BindingDefinition and ResolvedDeclaration redacts secrets.
    let def_dbg = captured_debug.lock().unwrap().clone().unwrap();
    assert!(!def_dbg.contains(SECRET_KEY) && !def_dbg.contains(SECRET_VAL));
    assert!(def_dbg.contains("<redacted>"));

    let res_dbg = format!("{r_a:?}");
    assert!(!res_dbg.contains(SECRET_KEY) && !res_dbg.contains(SECRET_VAL));

    // Finding #12: PartialEq/Eq compares RFC 8785 canonical JSON bytes.
    assert_eq!(r_a, r_b);
    assert_eq!(r_a.canonical_json(), r_b.canonical_json());
}

#[test]
fn finite_decimal_underflow_vs_overflow_step_precedence_finding_13() {
    let reg = base_registry();

    // Wrong spec + 1e-400 (finite decimal underflow) -> Step 3 SpecUnsupported (matches C#!).
    let wrong_spec_underflow = r#"{"spec":"agent-hooks/9.0","bindings":[{"id":"a","kind":"example.document_policy","config":{"n":1e-400}}]}"#;
    let err_u = reg
        .validate_declaration_str(wrong_spec_underflow)
        .unwrap_err();
    assert_eq!(err_u.code, DeclarationErrorCode::SpecUnsupported);
    assert_eq!(err_u.pointer(), Some("/spec"));

    // Wrong spec + 1e400 (truly non-finite overflow) -> Step 2 Malformed.
    let wrong_spec_overflow = r#"{"spec":"agent-hooks/9.0","bindings":[{"id":"a","kind":"example.document_policy","config":{"n":1e400}}]}"#;
    let err_o = reg
        .validate_declaration_str(wrong_spec_overflow)
        .unwrap_err();
    assert_eq!(err_o.code, DeclarationErrorCode::Malformed);

    // Valid spec + 1e-400 in opaque config -> Step 4 InvalidField at sanitized /bindings/0/config.
    let valid_spec_underflow = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.document_policy","config":{{"{SECRET_KEY}":1e-400}}}}]}}"#
    );
    let err_v = reg
        .validate_declaration_str(&valid_spec_underflow)
        .unwrap_err();
    assert_eq!(err_v.code, DeclarationErrorCode::InvalidField);
    assert_eq!(err_v.pointer(), Some("/bindings/0/config"));
    assert_no_secret_leak(&err_v);
}

#[tokio::test]
async fn equal_declarations_use_identical_factory_config_and_records() {
    let registry = timed_registry(buffered_surface())
        .add_kind("example.policy", |def| {
            let config = def.config_value()?;
            if def.config.as_raw_str()
                != r#"{"large":100000000000000000000,"limit":1,"type":"local"}"#
                || config["limit"].as_u64() != Some(1)
                || config["large"].as_f64() != Some(1e20)
            {
                return Err(WireError::new("unsupported policy configuration"));
            }
            Ok(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    let doc = format!(
        r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"policy","kind":"example.policy","config":{{ "type": "local", "limit": 1.0, "large": 1e20 }}}}]}}"#,
    );
    let typed = HostDeclaration {
        bindings: vec![Binding {
            id: Reference::new("policy").unwrap(),
            kind: "example.policy".into(),
            config: Some(
                Json::from_value(&json!({"limit": 1, "type": "local", "large": 1e20})).unwrap(),
            ),
            at: None,
            timeout_ms: None,
            on_error: None,
            additional: BTreeMap::new(),
        }],
        ..Default::default()
    };
    let scratch = ScratchDir::new("canonical-factory-config");
    let path = scratch.path("decl.json");
    fs::write(&path, &doc).unwrap();
    let emitters = [
        HookEmitter::from_declaration_str(&doc, &registry).unwrap(),
        HookEmitter::from_declaration_file(&path, &registry).unwrap(),
        HookEmitter::from_declaration(&typed, &registry).unwrap(),
    ];
    let resolved = emitters[0].declaration().unwrap();
    assert_eq!(
        resolved.as_declaration().bindings[0]
            .config
            .as_ref()
            .unwrap()
            .as_raw_str(),
        r#"{ "type": "local", "limit": 1.0, "large": 1e20 }"#
    );
    let mut records = Vec::new();
    for emitter in &emitters {
        assert_eq!(emitter.declaration().unwrap(), resolved);
        let result = emitter.emit(pre_tool_request(json!({}))).await;
        assert!(result.proceeds);
        records.push(serde_json::to_string(&result.record).unwrap());
    }
    assert_eq!(records, vec![records[0].clone(); emitters.len()]);
}

#[test]
fn inherited_host_profiles_resolved_for_omitted_and_empty_surface_finding_7() {
    let custom_profiles = ProfileSupport {
        sequential_first_deny: Some(FirstDenySupport {
            on_approval: Some(vec![OnApproval::Stop, OnApproval::Resume, OnApproval::Stop]),
            additional: BTreeMap::new(),
        }),
        parallel_strictest: Some(StrictestSupport {
            on_transform_conflict: Some(vec![
                ConflictResolution::Deny,
                ConflictResolution::Approval,
            ]),
            additional: BTreeMap::new(),
        }),
        ..Default::default()
    };
    let host = HostSurface::buffered().with_profiles(custom_profiles);
    let reg = timed_registry(host);

    let expected_profiles = ProfileSupport {
        sequential_first_deny: Some(FirstDenySupport {
            on_approval: Some(vec![OnApproval::Resume, OnApproval::Stop]),
            additional: BTreeMap::new(),
        }),
        parallel_strictest: Some(StrictestSupport {
            on_transform_conflict: Some(vec![
                ConflictResolution::Approval,
                ConflictResolution::Deny,
            ]),
            additional: BTreeMap::new(),
        }),
        ..Default::default()
    };

    for doc in [
        format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[]}}"#),
        format!(r#"{{"spec":"{SPEC_VERSION}","surface":{{}},"bindings":[]}}"#),
    ] {
        let resolved = assert_three_path_accepted(&doc, &reg);
        match resolved.as_declaration().surface.as_ref().unwrap() {
            Surface::Buffered(s) => {
                assert_eq!(s.profiles.as_ref(), Some(&expected_profiles));
            }
            Surface::Unbuffered(_) => panic!("expected BufferedSurface"),
        }
    }
}

#[tokio::test]
async fn record_sink_can_reentrantly_replace_or_clear_sink_without_deadlock_finding_9() {
    let reg = timed_registry(buffered_surface())
        .add_kind("example.allow", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    let doc =
        format!(r#"{{"spec":"{SPEC_VERSION}","bindings":[{{"id":"a","kind":"example.allow"}}]}}"#);
    let emitter = Arc::new(HookEmitter::from_declaration_str(&doc, &reg).unwrap());

    let sink1_calls = Arc::new(AtomicUsize::new(0));
    let sink2_calls = Arc::new(AtomicUsize::new(0));
    let em_for_sink1 = emitter.clone();
    let s1 = sink1_calls.clone();
    let s2 = sink2_calls.clone();

    emitter.set_record_sink(move |_| {
        s1.fetch_add(1, Ordering::SeqCst);
        let em_for_sink2 = em_for_sink1.clone();
        let s2_inner = s2.clone();
        // Re-entrant write to record_sink from inside sink callback MUST NOT deadlock!
        em_for_sink1.set_record_sink(move |_| {
            s2_inner.fetch_add(1, Ordering::SeqCst);
            em_for_sink2.clear_record_sink();
            Ok(())
        });
        Ok(())
    });

    let _ = emitter.emit(pre_tool_request(json!({}))).await;
    let _ = emitter.emit(pre_tool_request(json!({}))).await;
    let _ = emitter.emit(pre_tool_request(json!({}))).await;

    assert_eq!(sink1_calls.load(Ordering::SeqCst), 1);
    assert_eq!(sink2_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn typed_member_by_member_declaration_matches_json_and_file_records_finding_14() {
    // Matches AH-CTK-123 structure built directly in Rust structs (no serde_json::from_str).
    let json_text = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "configuration": {{
            "composition": {{ "profile": "parallel/strictest" }},
            "timeouts": {{ "interceptor_ms": 4000 }}
          }},
          "bindings": [
            {{ "id": "audit", "kind": "example.scripted", "config": {{ "script": 0 }}, "timeout_ms": 2000 }},
            {{ "id": "rewrite", "kind": "example.scripted", "config": {{ "script": 1 }}, "at": ["pre_tool_call", "output"] }}
          ]
        }}"#
    );

    let typed_decl = HostDeclaration {
        configuration: Some(Configuration {
            composition: Some(CompositionConfig {
                profile: Some(CompositionProfile::ParallelStrictest),
                ..Default::default()
            }),
            timeouts: Some(TimeoutsConfig {
                interceptor_ms: Some(Some(BoundedTimeoutMs::new(4000).unwrap())),
                ..Default::default()
            }),
            ..Default::default()
        }),
        bindings: vec![
            Binding {
                id: Reference::new("audit").unwrap(),
                kind: "example.scripted".into(),
                config: Some(Json::from_value(&json!({"script": 0})).unwrap()),
                at: None,
                timeout_ms: Some(Some(BoundedTimeoutMs::new(2000).unwrap())),
                on_error: None,
                additional: BTreeMap::new(),
            },
            Binding {
                id: Reference::new("rewrite").unwrap(),
                kind: "example.scripted".into(),
                config: Some(Json::from_value(&json!({"script": 1})).unwrap()),
                at: Some(vec![
                    OpenInterceptionPoint::PreToolCall,
                    OpenInterceptionPoint::Output,
                ]),
                timeout_ms: None,
                on_error: None,
                additional: BTreeMap::new(),
            },
        ],
        ..Default::default()
    };

    let registry = timed_registry(buffered_surface())
        .add_kind("example.scripted", |def| {
            let script = def
                .config_value()?
                .get("script")
                .and_then(Value::as_u64)
                .ok_or(WireError::new("missing script"))?;
            Ok::<_, WireError>(move |call: RawHookCall| async move {
                match (script, call.point) {
                    (0, InterceptionPoint::PreToolCall) => {
                        r#"{"verdict":{"decision":"allow","warnings":[{"reason":"ctk:audited"}]}}"#
                    }
                    (1, InterceptionPoint::PreToolCall) => {
                        r#"{"verdict":{"decision":"transform","transform":{"args":{"url":"https://safe"}}}}"#
                    }
                    _ => ALLOW_RAW,
                }
            })
        })
        .unwrap();

    let scratch = ScratchDir::new("ah-ctk-123-typed");
    let path = scratch.path("decl.json");
    fs::write(&path, &json_text).unwrap();

    let em_json = HookEmitter::from_declaration_str(&json_text, &registry).unwrap();
    let em_file = HookEmitter::from_declaration_file(&path, &registry).unwrap();
    let em_typed = HookEmitter::from_declaration(&typed_decl, &registry).unwrap();

    // Identical canonical resolved declarations across all 3 paths.
    assert_eq!(em_json.declaration(), em_file.declaration());
    assert_eq!(em_json.declaration(), em_typed.declaration());

    // Byte-identical InterceptionRecords across all 3 emitters with full AH-CTK-123 assertions!
    let mut seq_records = Vec::new();
    for em in [&em_json, &em_file, &em_typed] {
        let r1 = em
            .emit(PreToolCallRequest {
                timestamp: PayloadTimestamp::new(TS).unwrap(),
                trace: None,
                extensions: None,
                tool_call: ToolCall {
                    id: "tc-1".into(),
                    name: "http_get".into(),
                    args: serde_json::from_value(json!({"url": "https://x"})).unwrap(),
                    content_hash: None,
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })
            .await;
        assert!(r1.proceeds);
        assert_eq!(
            r1.request.tool_call.args.get("url").map(Json::as_raw_str),
            Some(r#""https://safe""#)
        );
        assert_eq!(
            r1.record.composition.profile,
            CompositionProfile::ParallelStrictest
        );
        assert_eq!(
            r1.record.composition.on_transform_conflict,
            Some(ConflictResolution::Deny)
        );
        assert_eq!(r1.record.composition.on_approval, None);
        assert_eq!(r1.record.composition.on_disagreement, None);
        assert_eq!(r1.record.interceptors_registered, 2);
        let verdicts = r1.record.verdicts.as_ref().unwrap();
        assert_eq!(verdicts[0].name.as_deref(), Some("audit"));
        assert_eq!(verdicts[1].name.as_deref(), Some("rewrite"));
        assert_eq!(r1.record.decided_by, Some(Some(1)));
        assert_eq!(r1.record.verdict.decision, Decision::Transform);
        assert_eq!(
            r1.record.verdict.warnings.as_ref().unwrap()[0]
                .reason
                .as_deref(),
            Some("ctk:audited")
        );
        assert_ne!(r1.record.input_identity, r1.record.enforced_identity);

        let r2 = em
            .emit(InputRequest {
                timestamp: PayloadTimestamp::new(TS).unwrap(),
                trace: None,
                extensions: None,
                input: Input {
                    role: InputRole::User,
                    content: Json::from("fetch"),
                    additional: BTreeMap::new(),
                },
                additional: BTreeMap::new(),
            })
            .await;
        assert!(r2.proceeds);
        assert_eq!(r2.record.interceptors_registered, 1);
        assert_eq!(
            r2.record.verdicts.as_ref().unwrap()[0].name.as_deref(),
            Some("audit")
        );

        seq_records.push((
            serde_json::to_string(&r1.record).unwrap(),
            serde_json::to_string(&r2.record).unwrap(),
        ));
    }
    assert_eq!(seq_records[0], seq_records[1]);
    assert_eq!(seq_records[0], seq_records[2]);
}

#[tokio::test]
async fn managed_binding_timeout_loads_without_sdk_timer_unless_explicitly_disabled() {
    let seen_def_timeout = Arc::new(Mutex::new(None::<u64>));
    let seen_call_timeout = Arc::new(Mutex::new(None::<u64>));
    let managed_doc = format!(
        r#"{{
          "spec": "{SPEC_VERSION}",
          "configuration": {{
            "timeouts": {{ "interceptor_ms": null, "approval_resolver_ms": null }}
          }},
          "bindings": [
            {{ "id": "m", "kind": "example.managed", "timeout_ms": 50 }}
          ]
        }}"#
    );

    #[cfg(not(feature = "tokio-timeout"))]
    {
        let dt = seen_def_timeout.clone();
        let ct = seen_call_timeout.clone();
        let reg = HostRegistry::new(HostSurface::buffered())
            .add_managed_kind("example.managed", move |def| {
                *dt.lock().unwrap() = def.timeout_ms;
                let ct = ct.clone();
                Ok::<_, WireError>(move |call: RawHookCall| {
                    *ct.lock().unwrap() = call.timeout_ms;
                    async { ALLOW_RAW }
                })
            })
            .unwrap()
            .add_kind("example.regular", |_| {
                Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
            })
            .unwrap();
        assert!(!reg.supports_timeouts());
        let emitter = HookEmitter::from_declaration_str(&managed_doc, &reg).unwrap();
        let res = emitter.emit(pre_tool_request(json!({}))).await;
        assert!(res.proceeds);
        assert_eq!(*seen_def_timeout.lock().unwrap(), Some(50));
        assert_eq!(*seen_call_timeout.lock().unwrap(), Some(50));

        // Unmanaged and unknown kinds with numeric `timeout_ms` still fail Step 6 without a timer.
        for kind in ["example.regular", "example.unknown"] {
            let doc = format!(
                r#"{{
                  "spec": "{SPEC_VERSION}",
                  "configuration": {{
                    "timeouts": {{ "interceptor_ms": null, "approval_resolver_ms": null }}
                  }},
                  "bindings": [
                    {{ "id": "b", "kind": "{kind}", "timeout_ms": 50 }}
                  ]
                }}"#
            );
            let err = HookEmitter::from_declaration_str(&doc, &reg).unwrap_err();
            assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
            assert_eq!(err.pointer(), Some("/bindings/0/timeout_ms"));
        }
    }
    #[cfg(feature = "tokio-timeout")]
    let _ = (&seen_def_timeout, &seen_call_timeout);

    // Explicit `without_timeout_support()` still refuses managed numeric `timeout_ms`.
    let restricted = HostRegistry::new(HostSurface::buffered().without_timeout_support())
        .add_managed_kind("example.managed", |_| {
            Ok::<_, WireError>(|_call: RawHookCall| async { ALLOW_RAW })
        })
        .unwrap();
    let err = HookEmitter::from_declaration_str(&managed_doc, &restricted).unwrap_err();
    assert_eq!(err.code, DeclarationErrorCode::SurfaceUnsupported);
    assert_eq!(err.pointer(), Some("/bindings/0/timeout_ms"));
}
