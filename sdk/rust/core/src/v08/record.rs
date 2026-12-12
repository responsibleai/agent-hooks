// Copyright (c) Microsoft. All rights reserved.

use super::composition::Outcome;
use super::wire::{decode, Members};
use super::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn truncate(message: &str) -> String {
    if message.len() <= 256 {
        return message.into();
    }
    let mut end = 256 - '…'.len_utf8();
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &message[..end])
}

fn project(v: &HookVerdict) -> VerdictProjection {
    VerdictProjection {
        decision: v.decision.clone(),
        reason: v.reason.clone(),
        message: v.message.as_deref().map(truncate),
        warnings: (!v.warnings.is_empty()).then(|| {
            v.warnings
                .iter()
                .map(|w| WarningProjection {
                    reason: w.reason.clone(),
                    message: w.message.as_deref().map(truncate),
                    additional: Members::new(),
                })
                .collect()
        }),
        evidence: v.evidence.as_ref().map(|e| Evidence {
            artefact: e.artefact.clone(),
            verification_pointers: e.verification_pointers.clone(),
            additional: Members::new(),
        }),
        result_labels: (!v.result_labels.is_empty()).then(|| v.result_labels.clone()),
        approval: v.is_liftable.then(|| ApprovalPresence {
            additional: Members::new(),
        }),
        additional: Members::new(),
    }
}

impl HookEmitter {
    pub(super) fn record(
        &self,
        point: InterceptionPoint,
        fields: &Members,
        outcome: &Outcome,
        input_identity: Option<String>,
        enforced_identity: Option<String>,
        registered: usize,
    ) -> InterceptionRecord {
        let profile = &self.config.profile;
        let trace = fields
            .get("trace")
            .and_then(|j| decode::<Members>(j).ok())
            .and_then(|m| {
                let trace_id = m.get("trace_id").and_then(|j| decode(j).ok());
                let span_id = m.get("span_id").and_then(|j| decode(j).ok());
                (trace_id.is_some() || span_id.is_some()).then(|| Trace {
                    trace_id,
                    span_id,
                    additional: Members::new(),
                })
            });
        let record = InterceptionRecord {
            interception_point: OpenInterceptionPoint::from_wire(point.as_str()),
            mode: self.config.mode.clone(),
            verdict: project(&outcome.verdict),
            input_identity,
            enforced_identity,
            identity_provider: self.provider_name.clone(),
            timestamp: fields
                .get("timestamp")
                .and_then(|j| decode::<String>(j).ok())
                .filter(|s| is_valid_rfc3339_datetime(s)),
            trace,
            decided_by: Some(outcome.decided_by.map(|i| i as u64)),
            composition: InterceptionRecordComposition {
                profile: profile.clone(),
                on_approval: (*profile == CompositionProfile::SequentialFirstDeny)
                    .then(|| self.config.on_approval.clone()),
                on_disagreement: (*profile == CompositionProfile::ParallelUnanimous)
                    .then(|| self.config.conflict.clone()),
                on_transform_conflict: (*profile == CompositionProfile::ParallelStrictest)
                    .then(|| self.config.conflict.clone()),
                additional: Members::new(),
            },
            verdicts: (*profile != CompositionProfile::SequentialFirstDeny
                || !outcome.slots.is_empty())
            .then(|| outcome.slots.clone()),
            fold_truncated: outcome.truncated,
            resolved_by: outcome.resolved_by.clone(),
            interceptors_registered: registered as u64,
            additional: Members::new(),
        };
        if let Some(sink) = &self.config.sink {
            let _ = catch_unwind(AssertUnwindSafe(|| sink(&record)));
        }
        record
    }
}
