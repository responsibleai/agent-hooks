// Copyright (c) Microsoft. All rights reserved.

use agent_hooks::v08::Capability;
use agent_hooks_conformance::{load_vectors, run_vector, Status, Vector};
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::Path};

#[tokio::test(start_paused = true)]
async fn numbered_conformance_0_8() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../conformance/0.8/vectors");
    let vectors = load_vectors(&dir).unwrap();
    let mut skipped = Vec::new();
    let mut failures = Vec::new();
    let mut ran = BTreeSet::new();
    let mut passed = 0;
    for v in &vectors {
        assert!(ran.insert(&v.id), "duplicate {}", v.id);
        match run_vector(v).await {
            Ok(Status::Passed) => passed += 1,
            Ok(Status::Skipped(missing)) if missing == [Capability::IncrementalOutput] => {
                skipped.push(v.id.as_str())
            }

            Ok(other) => failures.push(format!("{}: unexpected status {other:?}", v.id)),
            Err(error) => failures.push(format!("{} ({}): {error}", v.id, v.title)),
        }
    }
    println!("Conformance (conformance/0.8/vectors): {} vectors, {} run, {passed} passed, {} skipped (capability: {}), 0 stale, {} failed",
        vectors.len(), ran.len(), skipped.len(), skipped.join(", "), failures.len());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(ran.len(), 117);
    assert_eq!(passed, 113);
    assert_eq!(
        skipped,
        ["AH-CTK-110", "AH-CTK-111", "AH-CTK-112", "AH-CTK-113"]
    );
}

#[test]
fn unknown_setup_or_expectation_is_not_a_capability_skip() {
    let original: Value = serde_json::from_str(include_str!(
        "../../../../conformance/0.8/vectors/AH-CTK-110-incremental-release-within-bound.json"
    ))
    .unwrap();
    for path in [
        "",
        "/expect",
        "/expect/interceptions/0",
        "/scenario",
        "/interceptor_script/0",
    ] {
        let mut fixture = original.clone();
        fixture.pointer_mut(path).unwrap()["unknown_ctk_field"] = true.into();
        let error = serde_json::from_str::<Vector>(&fixture.to_string())
            .err()
            .expect("unhandled CTK field was accepted");
        assert!(
            error
                .to_string()
                .contains("unknown field `unknown_ctk_field`"),
            "{error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn capped_buffer_preserves_sink_observations_on_every_loader() {
    let mut fixture: Value = serde_json::from_str(include_str!(
        "../../../../conformance/0.8/vectors/AH-CTK-140-declaration-max-buffered-at-bound.json"
    ))
    .unwrap();
    // Both required records have been evicted by shutdown. The expectations
    // must use actual sink deliveries while the SDK buffer retains only shutdown.
    fixture["host_declaration"]["configuration"]["records"]["max_buffered"] = 1.into();
    fixture["expect"]["records"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({"interception_point":"agent_startup"}));
    let vector = serde_json::from_str(&fixture.to_string()).unwrap();
    assert_eq!(run_vector(&vector).await.unwrap(), Status::Passed);
}
