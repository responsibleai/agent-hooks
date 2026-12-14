// Copyright (c) Microsoft. All rights reserved.

use super::builder::{RuntimeBinding, Sink, TimeoutTimer};
use super::composition::Outcome;
use super::record::RecordBuffer;
use super::wire::{
    decode, encode, is_finite_json_float, member, visit_numbers, Members, WireResult,
};
use super::*;
use futures_util::future::{select, Either};
use futures_util::FutureExt;
use std::future::Future;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::pin::pin;
use std::sync::{Arc, Mutex, RwLock};

#[derive(Debug)]
pub struct EmitResult<R> {
    pub proceeds: bool,
    pub request: R,
    pub verdict: HookVerdict,
    pub record: InterceptionRecord,
}

pub type RawEmitResult = EmitResult<Json>;

/// Immutable, shareable host runtime. Both entry points dispatch owned wire snapshots.
pub struct HookEmitter {
    pub(super) config: HookEmitterBuilder,
    pub(super) provider_name: Option<String>,
    pub(super) resolved_declaration: Option<ResolvedDeclaration>,
    pub(super) record_sink: RwLock<Option<Arc<Sink>>>,
    pub(super) record_buffer: Option<Mutex<RecordBuffer>>,
}

impl std::fmt::Debug for HookEmitter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HookEmitter")
            .field("mode", &self.config.mode)
            .field("profile", &self.config.profile)
            .field("bindings", &self.config.bindings.len())
            .field("sealed", &self.resolved_declaration.is_some())
            .finish()
    }
}

#[derive(Clone, Copy)]
pub(super) enum CallError {
    Failed,
    Timeout,
    TimerFault,
}

pub(super) const TIMER_FAILURE_DETAIL: &str = "timeout timer failed";

pub(super) async fn bounded<T>(
    timeout_ms: Option<u64>,
    timer: Option<&TimeoutTimer>,
    work: impl Future<Output = T>,
) -> Result<T, CallError> {
    let work = AssertUnwindSafe(work).catch_unwind();
    if let Some(ms) = timeout_ms {
        if let Some(sleep_fn) = timer {
            let sleep = catch_unwind(AssertUnwindSafe(|| sleep_fn(ms)))
                .map_err(|_| CallError::TimerFault)?;
            let sleep = AssertUnwindSafe(sleep).catch_unwind();
            let work = pin!(work);
            let sleep = pin!(sleep);
            return match select(work, sleep).await {
                Either::Left((res, _)) => res.map_err(|_| CallError::Failed),
                Either::Right((Ok(()), _)) => Err(CallError::Timeout),
                Either::Right((Err(_), _)) => Err(CallError::TimerFault),
            };
        }
        #[cfg(feature = "tokio-timeout")]
        {
            let timed = catch_unwind(AssertUnwindSafe(|| {
                tokio::time::timeout(std::time::Duration::from_millis(ms), work)
            }))
            .map_err(|_| CallError::TimerFault)?;
            return AssertUnwindSafe(timed)
                .catch_unwind()
                .await
                .map_err(|_| CallError::TimerFault)?
                .map_err(|_| CallError::Timeout)?
                .map_err(|_| CallError::Failed);
        }
        #[cfg(not(feature = "tokio-timeout"))]
        return Err(CallError::TimerFault);
    }
    work.await.map_err(|_| CallError::Failed)
}

pub(super) fn validate_request(point: InterceptionPoint, raw: &Json) -> WireResult<()> {
    validate_wire_json(point.metadata().schema_root, raw.as_raw_str())
        .map_err(|_| WireError("invalid hook request schema"))?;
    // Check native field ranges as well as schema constraints before a typed
    // or raw handler gets control; keep arbitrary JSON members in token form.
    decode::<AgentContext>(raw)?;
    visit_numbers(raw.as_raw_str(), |token| {
        if token.contains(['.', 'e', 'E']) && !is_finite_json_float(token) {
            Err(WireError("nonrepresentable context float"))
        } else {
            Ok(())
        }
    })
}

impl HookEmitter {
    pub fn builder() -> HookEmitterBuilder {
        HookEmitterBuilder::new()
    }
    pub fn enforcement_mode(&self) -> &Mode {
        &self.config.mode
    }
    pub fn tool_seam_host_error(&self) -> &ToolSeamHostError {
        &self.config.posture
    }

    fn active(&self, point: InterceptionPoint) -> Vec<&RuntimeBinding> {
        self.config
            .bindings
            .iter()
            .filter(|b| b.applies_to(point))
            .collect()
    }

    pub(super) fn identity(
        &self,
        point: InterceptionPoint,
        request: &Json,
    ) -> WireResult<Option<String>> {
        self.config
            .provider
            .as_ref()
            .map(|p| {
                catch_unwind(AssertUnwindSafe(|| p.compute(point, request)))
                    .map_err(|_| WireError("identity provider panicked"))?
                    .map_err(|error| {
                        if self.provider_name.as_deref() == Some("jcs-sha256") {
                            error
                        } else {
                            WireError("custom identity provider failed")
                        }
                    })
            })
            .transpose()
    }

    pub async fn emit<R: HookRequest>(&self, request: R) -> EmitResult<R> {
        let Ok(raw) = encode(&request) else {
            let outcome = Outcome::failure(
                HostErrorReason::ContextInvalid.as_str(),
                Some("cannot serialize hook request"),
            );
            let record = self.record(
                R::POINT,
                &Members::new(),
                &outcome,
                None,
                None,
                self.active(R::POINT).len(),
            );
            return EmitResult {
                proceeds: self.config.mode == Mode::EvaluateOnly,
                request,
                verdict: outcome.verdict,
                record,
            };
        };
        let result = self.dispatch_request(Some(R::POINT), raw.clone()).await;
        // A committed fold has already passed both the schema and native codec.
        let effective = if raw == result.request {
            request
        } else {
            decode(&result.request).expect("validated whole-member replacement")
        };
        EmitResult {
            proceeds: result.proceeds,
            request: effective,
            verdict: result.verdict,
            record: result.record,
        }
    }

    /// Invalid wire input yields a recorded deny, not a transport exception.
    /// When no JSON snapshot exists, `request` is JSON null.
    pub async fn emit_raw(&self, raw_json: &str) -> RawEmitResult {
        let request = Json::from_raw_str(raw_json)
            .unwrap_or_else(|_| Json::from_raw_str("null").expect("literal"));
        self.dispatch_request(None, request).await
    }

    async fn dispatch_request(
        &self,
        known_point: Option<InterceptionPoint>,
        mut state: Json,
    ) -> RawEmitResult {
        let fields = decode::<Members>(&state).unwrap_or_default();
        let parsed = known_point.or_else(|| {
            fields
                .get("interception_point")
                .and_then(|v| decode(v).ok())
        });
        let point = parsed.unwrap_or(InterceptionPoint::AgentStartup);
        let active = parsed.map(|p| self.active(p)).unwrap_or_default();
        let initial = parsed
            .ok_or(WireError("missing or invalid interception point"))
            .and_then(|p| {
                validate_request(p, &state)?;
                self.identity(p, &state)
            });
        let (input, mut outcome) = match initial {
            Err(e) => (
                None,
                Outcome::failure(HostErrorReason::ContextInvalid.as_str(), Some(e.message())),
            ),
            Ok(input) => (input, self.compose(point, &mut state, &active).await),
        };
        let enforced = if input.is_none() || self.config.mode == Mode::EvaluateOnly {
            input.clone()
        } else {
            match self.identity(point, &state) {
                Ok(id) => id,
                Err(e) => {
                    if outcome.verdict.decision != Decision::Deny {
                        outcome.verdict = HookVerdict::failure(
                            HostErrorReason::ContextInvalid.as_str(),
                            Some(e.message()),
                            false,
                        )
                        .with_unions(std::slice::from_ref(&outcome.verdict));
                        outcome.decided_by = None;
                    }
                    None
                }
            }
        };
        let record = self.record(point, &fields, &outcome, input, enforced, active.len());
        EmitResult {
            proceeds: self.config.mode == Mode::EvaluateOnly
                || outcome.verdict.decision != Decision::Deny,
            request: state,
            verdict: outcome.verdict,
            record,
        }
    }

    /// Record a host-side projection failure. `detail` must identify only a
    /// failure type or path, never the content that failed to project.
    pub fn record_host_failure(
        &self,
        point: InterceptionPoint,
        detail: Option<&str>,
        timestamp: Option<&str>,
    ) -> InterceptionRecord {
        let mut fields = Members::new();
        if let Some(ts) = timestamp {
            fields.insert("timestamp".into(), ts.into());
        }
        self.record(
            point,
            &fields,
            &Outcome::failure(HostErrorReason::ContextInvalid.as_str(), detail),
            None,
            None,
            self.active(point).len(),
        )
    }

    pub(super) fn fold(
        &self,
        point: InterceptionPoint,
        state: &mut Json,
        verdict: &HookVerdict,
    ) -> WireResult<()> {
        let target = point
            .metadata()
            .transform_target
            .ok_or(WireError("no transform target"))?;
        fn replace(state: &Json, path: &[&str], value: Json) -> WireResult<Json> {
            let Some((key, rest)) = path.split_first() else {
                return Ok(value);
            };
            let mut fields: Members = decode(state)?;
            let next = replace(member(&fields, key)?, rest, value)?;
            fields.insert((*key).into(), next);
            encode(&fields)
        }
        let candidate = replace(state, target.path, verdict.replacement(point)?)?;
        validate_request(point, &candidate)?;
        if self.config.mode == Mode::Enforce {
            *state = candidate;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use InterceptionPoint::{Input, PreToolCall};

    #[test]
    fn multi_point_binding_is_shared_only_by_its_selected_points() {
        let emitter = HookEmitter::builder()
            .on_raw_at(
                &[Input, PreToolCall],
                BindingOptions::default(),
                |_| async { RawHookOutcome::Failed },
            )
            .build()
            .unwrap();
        let registration = &emitter.config.bindings[0];
        for &point in InterceptionPoint::ALL {
            let active = emitter.active(point);
            if matches!(point, Input | PreToolCall) {
                assert!(
                    matches!(active.as_slice(), [binding] if std::ptr::eq(*binding, registration))
                );
            } else {
                assert!(active.is_empty());
            }
        }
    }
}
