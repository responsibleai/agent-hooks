// Copyright (c) Microsoft. All rights reserved.

use crate::{
    harness::Run,
    scripts::Observed,
    vector::{present, Predicates},
    Result,
};
use agent_hooks::v08::{validate_wire_json, InterceptionPoint, Json, ToolSeamHostError};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expect {
    pub load: Option<ExpectedLoad>,
    #[serde(default = "yes")]
    sequence_strict: bool,
    #[serde(default)]
    interceptions: Vec<Interception>,
    #[serde(default)]
    interceptions_absent: Vec<InterceptionPoint>,
    run_outcome: Option<String>,
    run_outcome_by_posture: Option<ByPosture>,
    #[serde(default, deserialize_with = "present")]
    final_output: Option<Value>,
    tool_invocations: Option<Vec<Value>>,
    #[serde(default)]
    tool_not_invoked: Vec<String>,
    #[serde(default)]
    records: Vec<Record>,
    #[serde(default)]
    host_messages_must_contain: Vec<String>,
    identities_equal: Option<bool>,
    released_output: Option<String>,
    #[serde(default)]
    persisted_must_not_contain: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExpectedLoad {
    pub outcome: String,
    pub class: Option<String>,
    pub paths_equivalent: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ByPosture {
    posture: String,
    outcomes: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Interception {
    interception_point: InterceptionPoint,
    #[serde(default = "yes")]
    context_must_validate: bool,
    #[serde(default)]
    context: Predicates,
    #[serde(default)]
    context_must_contain: Vec<String>,
    #[serde(default)]
    context_must_not_contain: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    interception_point: InterceptionPoint,
    #[serde(default)]
    assert: Predicates,
    #[serde(default)]
    absent: Vec<String>,
    #[serde(default)]
    present: Vec<String>,
}

enum Segment<'a> {
    Key(&'a str),
    Index(usize),
}

fn segments(mut path: &str) -> Option<Vec<Segment<'_>>> {
    let mut parts = Vec::new();
    loop {
        let end = path.find(['.', '[']).unwrap_or(path.len());
        let (key, rest) = path.split_at(end);
        if key.is_empty()
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return None;
        }
        parts.push(Segment::Key(key));
        path = rest;
        while let Some(index) = path.strip_prefix('[') {
            let (index, rest) = index.split_once(']')?;
            if !index.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            parts.push(Segment::Index(index.parse().ok()?));
            path = rest;
        }
        if path.is_empty() {
            return Some(parts);
        }
        path = path.strip_prefix('.')?;
    }
}

fn lookup<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    segments(path)?.into_iter().try_fold(root, |v, s| match s {
        Segment::Key(k) => v.get(k),
        Segment::Index(i) => v.get(i),
    })
}

pub(crate) fn redact(root: &mut Value, path: &str) -> Option<()> {
    let node = segments(path)?.into_iter().try_fold(root, |v, s| match s {
        Segment::Key(k) => v.get_mut(k),
        Segment::Index(i) => v.get_mut(i),
    })?;
    *node = "[redacted]".into();
    Some(())
}

pub(crate) fn matches(root: &Value, predicates: &Predicates) -> bool {
    predicates
        .iter()
        .all(|(p, want)| lookup(root, p) == Some(want))
}

fn check_paths(root: &Value, predicates: &Predicates, where_: &str) -> Result<()> {
    for (p, want) in predicates {
        let got = lookup(root, p);
        if got != Some(want) {
            return Err(format!("{where_}.{p}: expected {want}, got {got:?}").into());
        }
    }
    Ok(())
}

impl Interception {
    fn check(&self, raw: &Json, context: &Value) -> Result<()> {
        let point = self.interception_point;
        if self.context_must_validate {
            validate_wire_json(point.metadata().schema_root, raw.as_raw_str())
                .map_err(|e| format!("{}: request schema: {e:?}", point.as_str()))?;
        }
        check_paths(context, &self.context, point.as_str())?;
        let text = serde_json::to_string(context)?;
        for needle in &self.context_must_contain {
            if !text.contains(needle) {
                return Err(format!("{}: missing {needle:?}", point.as_str()).into());
            }
        }
        for needle in &self.context_must_not_contain {
            if text.contains(needle) {
                return Err(format!("{}: contains {needle:?}", point.as_str()).into());
            }
        }
        Ok(())
    }
}

impl Expect {
    pub fn check(&self, run: &Run, observed: &Observed, posture: &ToolSeamHostError) -> Result<()> {
        let contexts: Vec<_> = observed
            .interceptions
            .iter()
            .map(Json::to_value)
            .collect::<std::result::Result<_, _>>()?;
        let mut iter = observed.interceptions.iter().zip(&contexts);
        for expected in &self.interceptions {
            let point = expected.interception_point.as_str();
            let pair = if self.sequence_strict {
                iter.next()
            } else {
                iter.find(|(_, v)| v["interception_point"] == point)
            };
            let (raw, ctx) = pair.ok_or_else(|| format!("missing {point} interception"))?;
            if ctx["interception_point"] != point {
                return Err(format!("expected {point}, got {}", ctx["interception_point"]).into());
            }
            expected.check(raw, ctx)?;
        }
        if self.sequence_strict && iter.next().is_some() {
            return Err("unexpected trailing interception".into());
        }
        for point in &self.interceptions_absent {
            if contexts
                .iter()
                .any(|c| c["interception_point"] == point.as_str())
            {
                return Err(format!("unexpected {} interception", point.as_str()).into());
            }
        }
        let outcome = match &self.run_outcome_by_posture {
            None => self.run_outcome.as_deref(),
            Some(by) => {
                let declared = match by.posture.as_str() {
                    "tool_seam_host_error" => posture.as_str(),
                    "on_error" => "deny",
                    other => return Err(format!("unknown run_outcome_by_posture {other}").into()),
                };
                Some(
                    by.outcomes
                        .get(declared)
                        .ok_or_else(|| format!("no outcome for {declared}"))?
                        .as_str(),
                )
            }
        };
        if outcome != Some(run.outcome) && !(outcome.is_none() && run.outcome == "error") {
            return Err(format!("run outcome: expected {outcome:?}, got {}", run.outcome).into());
        }
        if let Some(output) = &self.final_output {
            if output != &run.final_output {
                return Err(
                    format!("final_output: expected {output}, got {}", run.final_output).into(),
                );
            }
        }
        if let Some(tools) = &self.tool_invocations {
            if tools != &run.tool_invocations {
                return Err(format!(
                    "tool_invocations: expected {tools:?}, got {:?}",
                    run.tool_invocations
                )
                .into());
            }
        }
        for name in &self.tool_not_invoked {
            if run
                .tool_invocations
                .iter()
                .any(|t| t["name"].as_str() == Some(name))
            {
                return Err(format!("unexpected invocation of {name}").into());
            }
        }
        let mut records = observed.records.iter();
        for expected in &self.records {
            let point = expected.interception_point.as_str();
            let record = records
                .find(|r| r.interception_point.as_str() == point)
                .ok_or_else(|| format!("missing {point} record"))?;
            let value = serde_json::to_value(record)?;
            check_paths(&value, &expected.assert, &format!("record.{point}"))?;
            for path in &expected.absent {
                if lookup(&value, path).is_some() {
                    return Err(format!("record.{point}.{path} present").into());
                }
            }
            for path in &expected.present {
                if lookup(&value, path).is_none() {
                    return Err(format!("record.{point}.{path} absent").into());
                }
            }
        }
        if let Some(eq) = self.identities_equal {
            if observed.records.is_empty()
                || observed
                    .records
                    .iter()
                    .all(|r| r.input_identity == r.enforced_identity)
                    != eq
            {
                return Err(format!("identities_equal: expected {eq}").into());
            }
        }
        for needle in &self.host_messages_must_contain {
            if !observed.messages.iter().any(|m| m.contains(needle)) {
                return Err(format!("no host message contains {needle:?}").into());
            }
        }
        if let Some(want) = &self.released_output {
            if want != run.released_output() {
                return Err(format!(
                    "released_output: expected {want:?}, got {:?}",
                    run.released_output()
                )
                .into());
            }
        }
        for needle in &self.persisted_must_not_contain {
            if run.persisted().contains(needle) {
                return Err(format!("persisted output contains {needle:?}").into());
            }
        }
        Ok(())
    }
}
