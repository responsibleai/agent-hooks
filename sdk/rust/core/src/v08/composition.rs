// Copyright (c) Microsoft. All rights reserved.

use super::builder::RuntimeBinding;
use super::emitter::{bounded, CallError, TIMER_FAILURE_DETAIL};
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
    pub transformed: bool,
}

impl Outcome {
    pub fn failure(reason: &str, detail: Option<&str>) -> Self {
        Self {
            verdict: HookVerdict::failure(reason, detail, false),
            decided_by: None,
            slots: Vec::new(),
            truncated: None,
            resolved_by: None,
            transformed: false,
        }
    }

    fn new() -> Self {
        Self {
            verdict: HookVerdict::allow(),
            decided_by: None,
            slots: Vec::new(),
            truncated: None,
            resolved_by: None,
            transformed: false,
        }
    }

    fn finish(mut self, winner: HookVerdict, index: Option<usize>, pool: &[HookVerdict]) -> Self {
        self.verdict = winner.with_unions(pool);
        self.decided_by = index;
        self
    }
}

enum Failure {
    Interceptor(SubstitutedFor),
    Cancelled,
    TimerFault,
}

impl Failure {
    fn deny(&self) -> HookVerdict {
        let (reason, detail) = match self {
            Self::Interceptor(cause) => (cause.as_str(), None),
            Self::Cancelled => (HostErrorReason::InterceptorFailed.as_str(), None),
            Self::TimerFault => (
                HostErrorReason::InterceptorFailed.as_str(),
                Some(TIMER_FAILURE_DETAIL),
            ),
        };
        HookVerdict::failure(reason, detail, false)
    }
}

impl HookEmitter {
    async fn call(
        &self,
        point: InterceptionPoint,
        state: &Json,
        b: &RuntimeBinding,
    ) -> Result<HookVerdict, Failure> {
        let timeout_ms = self
            .config
            .resolve_timeout_ms(b.options.timeout_ms, b.managed);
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
                    .map_err(|_| CallError::Failed),
                Err(_) => Err(CallError::Failed),
            }
        } else {
            bounded(timeout_ms, self.config.timer.as_deref(), async {
                (b.handler)(call).await
            })
            .await
        };
        let invalid = |_| Failure::Interceptor(SubstitutedFor::VerdictInvalid);
        let raw = match raw {
            Ok(RawHookOutcome::RawJson(s)) => Json::from_raw_str(&s).map_err(invalid)?,
            Ok(RawHookOutcome::Json(v)) => v,
            Ok(RawHookOutcome::Invalid) => {
                return Err(Failure::Interceptor(SubstitutedFor::VerdictInvalid))
            }
            Ok(RawHookOutcome::TimedOut) | Err(CallError::Timeout) => {
                return Err(Failure::Interceptor(SubstitutedFor::InterceptorTimeout))
            }
            Ok(RawHookOutcome::Failed) | Err(CallError::Failed) => {
                return Err(Failure::Interceptor(SubstitutedFor::InterceptorFailed))
            }
            Ok(RawHookOutcome::Cancelled) => return Err(Failure::Cancelled),
            Err(CallError::TimerFault) => return Err(Failure::TimerFault),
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
                let mut v = failure.deny();
                if let (Failure::Interceptor(cause), Some(OnError::Continue), Some(notify)) =
                    (failure, &b.options.on_error, &self.config.notifier)
                {
                    let label = b
                        .options
                        .name
                        .clone()
                        .unwrap_or_else(|| format!("interceptor-{i}"));
                    let notice = ControlFailureNotice {
                        index: i,
                        message: format!("{label}: {}; host continued", cause.as_str()),
                        label,
                        reason: cause,
                        point,
                    };
                    if matches!(
                        catch_unwind(AssertUnwindSafe(|| notify(&notice))),
                        Ok(Ok(()))
                    ) {
                        v = HookVerdict::substitute(&notice.message);
                        substituted_for = Some(notice.reason);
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
                if v.decision == Decision::Transform {
                    match self.fold(point, state, &v) {
                        Ok(changed) => out.transformed |= changed,
                        Err(_) => {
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
                    }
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
                let allow = match pool.as_slice() {
                    [only] => only.clone(),
                    _ => HookVerdict::allow(),
                };
                return out.finish(allow, None, &pool);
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
            if parallel && max == 1 {
                match self.fold(point, state, &v) {
                    Ok(changed) => out.transformed |= changed,
                    Err(_) => {
                        return out.finish(
                            HookVerdict::failure(
                                HostErrorReason::TransformInvalid.as_str(),
                                None,
                                false,
                            ),
                            None,
                            &pool,
                        );
                    }
                }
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
