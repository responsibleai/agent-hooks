// Copyright (c) Microsoft. All rights reserved.

use super::wire::{decode, encode, member, Members, WireResult};
use super::*;
use std::collections::HashSet;

/// Full in-process decision. Only the separately projected record is suitable for audit.
#[derive(Clone, Debug)]
pub struct HookVerdict {
    pub decision: Decision,
    pub reason: Option<String>,
    pub message: Option<String>,
    pub warnings: Vec<WarningProjection>,
    pub result_labels: Vec<String>,
    pub evidence: Option<Evidence>,
    pub is_liftable: bool,
    pub raw: Json,
}

impl HookVerdict {
    pub(super) fn parse(raw: Json) -> WireResult<Self> {
        let fields: Members = decode(&raw)?;
        let optional = |key| fields.get(key).map(decode::<String>).transpose();
        let decision: Decision = decode(member(&fields, "decision")?)?;
        Ok(Self {
            is_liftable: decision == Decision::Deny && fields.contains_key("approval"),
            decision,
            reason: optional("reason")?,
            message: optional("message")?,
            warnings: fields
                .get("warnings")
                .map(decode)
                .transpose()?
                .unwrap_or_default(),
            result_labels: fields
                .get("result_labels")
                .map(decode)
                .transpose()?
                .unwrap_or_default(),
            evidence: fields.get("evidence").map(decode).transpose()?,
            raw,
        })
    }

    fn synthetic(fields: serde_json::Value) -> Self {
        Self::parse(Json::from_value(&fields).expect("shallow host verdict"))
            .expect("typed host verdict")
    }

    pub(super) fn allow() -> Self {
        Self::synthetic(serde_json::json!({"decision":"allow"}))
    }

    pub(super) fn failure(reason: &str, detail: Option<&str>, liftable: bool) -> Self {
        let mut fields = serde_json::json!({"decision":"deny","reason":reason});
        if let Some(message) = detail {
            fields["message"] = message.into();
        }
        if liftable {
            fields["approval"] = serde_json::json!({});
        }
        Self::synthetic(fields)
    }

    pub(super) fn substitute(message: &str) -> Self {
        Self::synthetic(
            serde_json::json!({"decision":"allow","warnings":[{"reason":HostWarningReason::ControlFailed.as_str(),"message":message}]}),
        )
    }

    pub(super) fn severity(&self) -> u8 {
        match self.decision {
            Decision::Allow => 0,
            Decision::Transform => 1,
            Decision::Deny if self.is_liftable => 2,
            _ => 3,
        }
    }

    pub(super) fn replacement(&self, point: InterceptionPoint) -> WireResult<Json> {
        let fields: Members = decode(&self.raw)?;
        let transform: Members = decode(member(&fields, "transform")?)?;
        let target = point
            .metadata()
            .transform_target
            .ok_or(WireError("no transform target"))?;
        member(&transform, target.member).cloned()
    }

    pub(super) fn with_unions(mut self, pool: &[Self]) -> Self {
        let mut warnings = HashSet::new();
        let mut labels = HashSet::new();
        self.warnings = pool
            .iter()
            .flat_map(|v| &v.warnings)
            .filter(|w| warnings.insert((&w.reason, &w.message)))
            .cloned()
            .collect();
        self.result_labels = pool
            .iter()
            .filter(|v| self.decision != Decision::Deny && v.decision != Decision::Deny)
            .flat_map(|v| &v.result_labels)
            .filter(|s| labels.insert(*s))
            .cloned()
            .collect();
        let mut fields: Members = decode(&self.raw).expect("validated verdict object");
        if !self.warnings.is_empty() {
            fields.insert(
                "warnings".into(),
                encode(&self.warnings).expect("validated warnings at original depth"),
            );
        }
        fields.remove("result_labels");
        if !self.result_labels.is_empty() {
            fields.insert(
                "result_labels".into(),
                encode(&self.result_labels).expect("string labels"),
            );
        }
        self.raw = encode(&fields).expect("members moved at original depth");
        self
    }
}

fn within_cap(value: Option<&Json>, cap: usize) -> WireResult<()> {
    if let Some(value) = value {
        if JsonCanonicalizer::canonicalize(value)?.len() > cap {
            return Err(WireError("metadata exceeds canonical byte limit"));
        }
    }
    Ok(())
}

pub(super) fn check_evidence(fields: &Members) -> WireResult<()> {
    within_cap(fields.get("evidence"), 10 * 1024)
}

pub(super) fn gate(point: InterceptionPoint, response: &Json) -> WireResult<HookVerdict> {
    validate_wire_json(point.metadata().response_schema_root, response.as_raw_str())
        .map_err(|_| WireError("invalid hook response"))?;
    let mut envelope: Members = decode(response)?;
    let verdict = HookVerdict::parse(member(&envelope, "verdict")?.clone())?;
    within_cap(envelope.get("extensions"), 64 * 1024)?;
    let mut fields: Members = decode(&verdict.raw)?;
    check_evidence(&fields)?;
    // The replacement is candidate context, not response metadata: its finite-float
    // check runs during fold validation (`host_error:transform_invalid`, non-continuable
    // under §5.1.2.4 / §6.3.1), and its safe-integer domain is checked on enforced
    // identity (§10.2, AH-CTK-095). Outside `extensions` and `evidence`, only finite
    // floats are enforced here so unknown members with large integers never alter
    // enforcement (§4.5).
    if verdict.decision == Decision::Transform {
        let target = point
            .metadata()
            .transform_target
            .ok_or(WireError("forbidden transform"))?;
        let mut transform: Members = decode(member(&fields, "transform")?)?;
        transform.remove(target.member);
        fields.insert("transform".into(), encode(&transform)?);
        envelope.insert("verdict".into(), encode(&fields)?);
        super::canonical::check_finite_floats(&encode(&envelope)?)?;
    } else {
        super::canonical::check_finite_floats(response)?;
    }
    Ok(verdict)
}
