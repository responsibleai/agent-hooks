// Copyright (c) Microsoft. All rights reserved.

use crate::{assert::Expect, Result};
use agent_hooks::v08::{
    Capability, CompositionProfile, ConflictResolution, InterceptionPoint, Mode, OnApproval,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{value::RawValue, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(crate) type Raw = Box<RawValue>;
pub(crate) type Predicates = BTreeMap<String, Value>;

// Unlike Option's normal deserializer this distinguishes omission from an explicit null.
pub(crate) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> std::result::Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vector {
    pub id: String,
    pub title: String,
    #[serde(rename = "introduced_in")]
    _introduced_in: String,
    #[serde(rename = "spec_clause")]
    _spec_clause: String,
    #[serde(rename = "part")]
    _part: Option<String>,
    #[serde(default)]
    pub(crate) capabilities: Vec<Capability>,
    pub(crate) scenario: Scenario,
    pub(crate) host_declaration: Option<Raw>,
    // Schema-test annotations, not instructions to the SDK to reject a document or verdict.
    #[serde(rename = "host_declaration_invalid")]
    _declaration_invalid: Option<bool>,
    pub(crate) mode: Option<Mode>,
    pub(crate) composition: Option<Composition>,
    #[serde(default, deserialize_with = "present")]
    pub(crate) identity_provider: Option<Option<String>>,
    pub(crate) interceptor_script: Option<Vec<Rule>>,
    pub(crate) interceptor_scripts: Option<Vec<Vec<Rule>>>,
    #[serde(default)]
    pub(crate) approval_script: Vec<ApprovalRule>,
    #[serde(default)]
    pub(crate) redact_for_approval: Vec<String>,
    pub(crate) expect: Expect,
}

/// Read the numbered bundle in the same order as scripts/vectors-for-bundle.py.
pub fn load_vectors(dir: &Path) -> Result<Vec<Vector>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            paths.push(path);
        }
    }
    paths.sort();
    if paths.is_empty() {
        return Err(format!("no vectors in {}", dir.display()).into());
    }
    let mut ids = BTreeSet::new();
    paths
        .into_iter()
        .map(|path| {
            let v: Vector = serde_json::from_slice(&fs::read(&path)?)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            if !v.id.starts_with("AH-CTK-")
                || !path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.starts_with(&format!("{}-", v.id)))
                || !ids.insert(v.id.clone())
            {
                return Err(format!(
                    "duplicate or mismatched vector id {} at {}",
                    v.id,
                    path.display()
                )
                .into());
            }
            Ok(v)
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Composition {
    pub profile: CompositionProfile,
    pub on_approval: Option<OnApproval>,
    pub on_disagreement: Option<ConflictResolution>,
    pub on_transform_conflict: Option<ConflictResolution>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scenario {
    pub input: Raw,
    #[serde(default)]
    pub tools: Vec<Tool>,
    pub model_script: Vec<ModelStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tool {
    pub name: String,
    #[serde(rename = "schema")]
    _schema: Option<Raw>,
    pub behavior: Vec<Behavior>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Behavior {
    pub when_args: Option<Value>,
    #[serde(rename = "return")]
    pub value: Raw,
    #[serde(default)]
    pub is_error: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelStep {
    pub respond: ModelResponse,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelResponse {
    pub content: Raw,
    pub tool_calls: Vec<Raw>,
    pub finish_reason: String,
    #[serde(skip_serializing)]
    pub stream: Option<Vec<String>>,
    #[serde(default, skip_serializing)]
    pub stream_truncated: bool,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    pub at: InterceptionPoint,
    #[serde(rename = "match", default)]
    pub predicates: Predicates,
    #[serde(rename = "return")]
    pub response: Option<Raw>,
    pub fault: Option<Fault>,
    #[serde(rename = "return_invalid")]
    _return_invalid: Option<bool>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Fault {
    Raise,
    Hang,
    Cancel,
    Mutate,
    MalformedVerdict,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApprovalRule {
    #[serde(rename = "match", default)]
    pub predicates: Predicates,
    pub resolve: Resolution,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Resolution {
    pub outcome: Option<String>,
    pub identity_override: Option<String>,
    #[serde(default)]
    pub echo_recomputed: bool,
    pub verdict: Option<Raw>,
    pub fault: Option<ResolverFault>,
    #[serde(rename = "verdict_invalid")]
    _verdict_invalid: Option<bool>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResolverFault {
    Raise,
}
