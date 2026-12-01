// Copyright (c) Microsoft. All rights reserved.

//! Shared by the integration tests: the specification bundles this
//! build supports, one per [`SpecVersion`] (VERSIONING.md). A test
//! that reads an inventory or a schema runs once per bundle.

#![allow(dead_code)]

use agent_hooks::SpecVersion;
use std::path::{Path, PathBuf};

/// Absolute path of a file in the bundle of `spec`.
pub fn spec_path(spec: SpecVersion, name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(spec.bundle_dir())
        .join(name)
}

/// A file of the bundle of `spec`, read at test time.
pub fn spec_file(spec: SpecVersion, name: &str) -> String {
    let path = spec_path(spec, name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The codes of a reserved vocabulary of `spec`, in inventory order. A
/// TypeSpec bundle generates the vocabulary as the `enum` of
/// `schema/generated/<root>.json`; the frozen 0.1 bundle keeps a
/// hand-maintained `legacy` inventory whose `key` array holds `{id}`
/// entries.
pub fn vocabulary(spec: SpecVersion, root: &str, legacy: &str, key: &str) -> Vec<String> {
    let generated = format!("schema/generated/{root}.json");
    let (name, ids) = if spec_path(spec, &generated).exists() {
        (generated, "enum")
    } else {
        (legacy.to_owned(), key)
    };
    let document: serde_json::Value =
        serde_json::from_str(&spec_file(spec, &name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    document[ids]
        .as_array()
        .unwrap_or_else(|| panic!("{name}: no {ids} array"))
        .iter()
        .map(|v| {
            v.as_str()
                .or_else(|| v["id"].as_str())
                .unwrap_or_else(|| panic!("{name}: entry is not a code"))
                .to_owned()
        })
        .collect()
}
