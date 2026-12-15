// Copyright (c) Microsoft. All rights reserved.

use super::builder::RuntimeBinding;
use super::emitter::bounded;
use super::verdict::gate;
use super::*;
use futures_util::future::join_all;
use futures_util::FutureExt;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub(super) struct Outcome {
    pub verdict: HookVerdict,
    pub decided_by: Option<usize>,
    pub slots: Vec<VerdictSlot>,
    pub truncated: Option<bool>,
    pub resolved_by: Option<ResolvedBy>,
}

impl Outcome {
    pub fn failure(reason: &str, detail: Option<&str>) -> Self {
        Self {
            verdict: HookVerdict::failure(reason, detail, false),
            decided_by: None,
            slots: Vec::new(),
            truncated: None,
            resolved_by: None,
        }
    }

    fn new() -> Self {
        Self {
            verdict: HookVerdict::allow(),
            decided_by: None,
            slots: Vec::new(),
            truncated: None,
            resolved_by: None,
        }
    }

    fn finish(mut self, winner: HookVerdict, index: Option<usize>, pool: &[HookVerdict]) -> Self {
        self.verdict = winner.with_unions(pool);
        self.decided_by = index;
        self
    }
}

struct Failure {
    cause: SubstitutedFor,
    cancelled: bool,
}

impl Failure {
    fn new(cause: SubstitutedFor) -> Self {
        Self {
            cause,
            cancelled: false,
        }
    }
}

impl HookEmitter {
    async fn call(
        &self,
        point: InterceptionPoint,
        state: &Json,
        b: &RuntimeBinding,
    ) -> Result<HookVerdict, Failure> {
        let timeout_ms = b.options.timeout_ms.unwrap_or(self.config.default_timeout);
        let call = RawHookCall {
            point,
            request: state.clone(),
            timeout_ms,
        };
        let raw = if b.managed {
            // §7: managed interceptors own their deadline and cleanup; the
            // emitter must not wrap them in a second outer timer.
            match catch_unwind(AssertUnwindSafe(|| (b.handler)(call))) {
                Ok(fut) => AssertUnwindSafe(fut)
                    .catch_unwind()
                    .await
                    .map_err(|_| super::emitter::CallError::Failed),
                Err(_) => Err(super::emitter::CallError::Failed),
            }
        } else {
            bounded(timeout_ms, self.config.timer.as_deref(), async {
                (b.handler)(call).await
            })
            .await
        };
        let invalid = |_| Failure::new(SubstitutedFor::VerdictInvalid);
        let raw = match raw {
            Ok(RawHookOutcome::RawJson(s)) => Json::from_raw_str(&s).map_err(invalid)?,
            Ok(RawHookOutcome::Json(v)) => v,
            Ok(RawHookOutcome::Invalid) => {
                return Err(Failure::new(SubstitutedFor::VerdictInvalid))
            }
            Ok(RawHookOutcome::TimedOut) => {
                return Err(Failure::new(SubstitutedFor::InterceptorTimeout))
            }
            Err(super::emitter::CallError::Timeout) => {
                return Err(Failure::new(SubstitutedFor::InterceptorTimeout))
            }
            Ok(RawHookOutcome::Cancelled) => {
                return Err(Failure {
                    cause: SubstitutedFor::InterceptorFailed,
                    cancelled: true,
                })
            }
            _ => return Err(Failure::new(SubstitutedFor::InterceptorFailed)),
        };
        gate(point, &raw).map_err(invalid)
    }

    fn settle(
        &self,
        point: InterceptionPoint,
        i: usize,
        b: &RuntimeBinding,
        result: Result<HookVerdict, Failure>,
    ) -> (HookVerdict, VerdictSlot) {
        let mut substituted_for = None;
        let verdict = match result {
            Ok(v) => v,
            Err(failure) => {
                let mut v = HookVerdict::failure(failure.cause.as_str(), None, false);
                if !failure.cancelled
                    && b.options.on_error.as_ref().unwrap_or(&self.config.on_error)
                        == &OnError::Continue
                {
                    if let Some(notify) = &self.config.notifier {
                        let label = b
                            .options
                            .name
                            .clone()
                            .unwrap_or_else(|| format!("interceptor-{i}"));
                        let message =
                            format!("{label}: {}; host continued", failure.cause.as_str());
                        let notice = ControlFailureNotice {
                            index: i,
                            label,
                            reason: failure.cause.clone(),
                            message,
                            point,
                        };
                        if matches!(
                            catch_unwind(AssertUnwindSafe(|| notify(&notice))),
                            Ok(Ok(()))
                        ) {
                            v = HookVerdict::substitute(&notice.message);
                            substituted_for = Some(failure.cause);
                        }
                    }
                }
                v
            }
        };
        let slot = VerdictSlot {
            index: i as u64,
            decision: verdict.decision.clone(),
            reason: verdict.reason.clone(),
            name: b.options.name.clone(),
            substituted_for,
            additional: Default::default(),
        };
        (verdict, slot)
    }

    pub(super) async fn compose(
        &self,
        point: InterceptionPoint,
        state: &mut Json,
        bindings: &[&RuntimeBinding],
    ) -> Outcome {
        if bindings.is_empty() {
            return Outcome::failure(HostErrorReason::NoInterceptor.as_str(), None);
        }
        let profile = &self.config.profile;
        let first = *profile == CompositionProfile::SequentialFirstDeny;
        let parallel = matches!(
            profile,
            CompositionProfile::ParallelStrictest | CompositionProfile::ParallelUnanimous
        );
        let mut out = Outcome::new();
        let mut pool = Vec::new();
        if parallel {
            let results = join_all(bindings.iter().map(|b| self.call(point, state, b))).await;
            // Completion order never determines notification, tie-breaking or record order.
            for (i, (b, r)) in bindings.iter().zip(results).enumerate() {
                let (v, slot) = self.settle(point, i, b, r);
                pool.push(v);
                out.slots.push(slot);
            }
        } else {
            for (i, b) in bindings.iter().enumerate() {
                let (v, slot) = self.settle(point, i, b, self.call(point, state, b).await);
                out.slots.push(slot);
                if v.decision == Decision::Transform && self.fold(point, state, &v).is_err() {
                    let failure = HookVerdict::failure(
                        HostErrorReason::TransformInvalid.as_str(),
                        None,
                        false,
                    );
                    if !first {
                        let slot = &mut out.slots[i];
                        slot.decision = Decision::Deny;
                        slot.reason = failure.reason.clone();
                    }
                    out.truncated = Some(i + 1 < bindings.len());
                    pool.push(v);
                    return out.finish(failure, None, &pool);
                }
                pool.push(v.clone());
                if first && v.decision == Decision::Deny {
                    out.truncated = Some(i + 1 < bindings.len());
                    let Some(resolution) = self.consult(point, state, &v).await else {
                        return out.finish(v, Some(i), &pool);
                    };
                    pool.push(resolution.clone());
                    let permit = resolution.decision == Decision::Allow;
                    out.resolved_by = Some(if permit {
                        ResolvedBy::Approval
                    } else {
                        ResolvedBy::Rejection
                    });
                    if !permit || self.config.on_approval == OnApproval::Stop {
                        let index = (!is_host_error(&resolution)).then_some(i);
                        return out.finish(resolution, index, &pool);
                    }
                }
            }
            if first {
                out.truncated = Some(false);
                // Resolutions are union sources but not registration slots.
                if let Some(i) = out
                    .slots
                    .iter()
                    .rposition(|s| s.decision == Decision::Transform)
                {
                    let v = pool
                        .iter()
                        .rfind(|v| v.decision == Decision::Transform)
                        .expect("recorded transform");
                    return out.finish(v.clone(), Some(i), &pool);
                }
                return out.finish(HookVerdict::allow(), None, &pool);
            }
        }

        let max = pool
            .iter()
            .map(HookVerdict::severity)
            .max()
            .expect("nonempty bindings");
        let top: Vec<_> = (0..pool.len())
            .filter(|&i| pool[i].severity() == max)
            .collect();
        let conflict = if *profile == CompositionProfile::ParallelUnanimous && max > 0 {
            Some(HostErrorReason::CompositionDisagreement)
        } else if parallel && max == 1 && top.len() > 1 {
            Some(HostErrorReason::TransformConflict)
        } else {
            None
        };
        let (mut combined, mut index) = if let Some(reason) = conflict {
            (
                HookVerdict::failure(
                    reason.as_str(),
                    None,
                    self.config.conflict == ConflictResolution::Approval,
                ),
                None,
            )
        } else {
            let i = if !parallel && max == 1 {
                *top.last().expect("winning transform")
            } else {
                top[0]
            };
            let v = pool[i].clone();
            if parallel && max == 1 && self.fold(point, state, &v).is_err() {
                return out.finish(
                    HookVerdict::failure(HostErrorReason::TransformInvalid.as_str(), None, false),
                    None,
                    &pool,
                );
            }
            (v, (max > 0).then_some(i))
        };
        combined = combined.with_unions(&pool);
        if let Some(resolution) = self.consult(point, state, &combined).await {
            out.resolved_by = Some(if resolution.decision == Decision::Allow {
                ResolvedBy::Approval
            } else {
                ResolvedBy::Rejection
            });
            if is_host_error(&resolution) {
                index = None;
            }
            pool.push(resolution.clone());
            combined = resolution.with_unions(&pool);
        }
        out.verdict = combined;
        out.decided_by = index;
        out
    }
}

fn is_host_error(v: &HookVerdict) -> bool {
    v.reason
        .as_deref()
        .and_then(HostErrorReason::from_wire)
        .is_some()
}
