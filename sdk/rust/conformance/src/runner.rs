// Copyright (c) Microsoft. All rights reserved.

use crate::{
    declaration::load_paths,
    harness::{self, Run},
    scripts::{Observed, Scripts},
    Result, Vector,
};
use agent_hooks::v08::*;
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Status {
    Passed,
    Skipped(Vec<Capability>),
}

pub async fn run_vector(v: &Vector) -> Result<Status> {
    let surface = HostSurface::from_capabilities([
        Capability::ModelCalls,
        Capability::ToolCalls,
        Capability::Int64Json,
        Capability::BigintJson,
        Capability::HostDeclaration,
    ]);
    let missing: Vec<_> = v
        .capabilities
        .iter()
        .filter(|c| !surface.capabilities().contains(c))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Ok(Status::Skipped(missing));
    }
    let scripts = Scripts::new(v)?;
    let paths = match &v.host_declaration {
        Some(raw) => {
            if v.mode.is_some() || v.composition.is_some() || v.identity_provider.is_some() {
                return Err("declaration and imperative configuration cannot be combined".into());
            }
            load_paths(raw, &scripts.registry(surface.clone())?)?
        }
        None => {
            if v.expect.load.is_some() {
                return Err("expect.load without a declaration".into());
            }
            vec![("builder", Ok(scripts.builder(v, &surface)?.build()?))]
        }
    };
    let mut baseline = None;
    for (path, load) in paths {
        let class = load.as_ref().err().map(|e| e.code.as_str());
        let actual = if load.is_ok() { "accepted" } else { "refused" };
        let expected = v.expect.load.as_ref();
        if actual != expected.map_or("accepted", |e| e.outcome.as_str())
            || expected
                .and_then(|e| e.class.as_deref())
                .is_some_and(|want| Some(want) != class)
            || expected.and_then(|e| e.paths_equivalent) == Some(false)
        {
            return Err(
                format!("{path}: unexpected load outcome {actual}, class {class:?}").into(),
            );
        }
        let (run, observed) = if let Ok(emitter) = load {
            let run = harness::run(&emitter, &v.scenario).await?;
            let observed = scripts.capture.take();
            check_buffer(&emitter, &observed, v)?;
            (run, observed)
        } else {
            let observed = scripts.capture.take();
            if observed != Observed::default() {
                return Err("declaration refusal produced observations".into());
            }
            (
                Run {
                    outcome: "error",
                    final_output: Value::Null,
                    tool_invocations: vec![],
                },
                observed,
            )
        };
        v.expect
            .check(&run, &observed, surface.tool_seam_host_error())
            .map_err(|e| format!("{path}: {e}"))?;
        // Compare actual execution as well as canonical forms/refusal classes.
        // Each construction gets a fresh emitter, buffer and scenario run.
        let observed_run = (run, observed);
        if let Some(first) = &baseline {
            if first != &observed_run {
                return Err(format!("observations differ between JSON and {path}").into());
            }
        } else {
            baseline = Some(observed_run);
        }
    }
    Ok(Status::Passed)
}

fn check_buffer(emitter: &HookEmitter, observed: &Observed, v: &Vector) -> Result<()> {
    let cap = emitter.max_buffered_records();
    if let Some(doc) = &v.host_declaration {
        let declared: Value = serde_json::from_str(doc.get())?;
        if let Some(limit) = declared.pointer("/configuration/records/max_buffered") {
            if limit != &Value::from(cap) {
                return Err("record buffer cap differs from declared max_buffered".into());
            }
        }
    }
    let count = observed.records.len();
    let retained = cap
        .and_then(|n| usize::try_from(n).ok())
        .map_or(count, |n| n.min(count));
    if emitter.dropped_records() != (count - retained) as u64
        || emitter.buffered_records() != observed.records[count - retained..]
    {
        return Err("record buffer differs from expected suffix of sink deliveries".into());
    }
    Ok(())
}
