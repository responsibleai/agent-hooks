// Copyright (c) Microsoft. All rights reserved.

use super::emitter::{bounded, CallError, TIMER_FAILURE_DETAIL};
use super::wire::{decode, encode, member, Members, WireResult};
use super::*;
use std::{
    future::Future,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Arc,
};

/// Raw approval seam for out-of-process and dynamic hosts. The emitter, not
/// the transport, checks identity echo and outcome/verdict consistency.
#[async_trait::async_trait]
pub trait RawApprovalResolver: Send + Sync {
    async fn resolve(&self, request: Json) -> Result<Json, WireError>;
}

#[async_trait::async_trait]
impl<F, Fut> RawApprovalResolver for F
where
    F: Fn(Json) -> Fut + Send + Sync,
    Fut: Future<Output = WireResult<Json>> + Send,
{
    async fn resolve(&self, request: Json) -> WireResult<Json> {
        self(request).await
    }
}

impl HookEmitterBuilder {
    pub fn with_raw_approval_resolver(
        mut self,
        resolver: impl RawApprovalResolver + 'static,
    ) -> Self {
        self.resolver = Some(Box::new(resolver));
        self
    }

    pub fn with_approval_resolver(self, resolver: impl ApprovalResolver + 'static) -> Self {
        let resolver = Arc::new(resolver);
        self.with_approval_handler(move |r| {
            let resolver = resolver.clone();
            async move {
                resolver
                    .resolve(r)
                    .await
                    .map_err(|_| WireError("approval resolver failed"))
            }
        })
    }

    /// Register a typed handler for liftable denies at points that allow approval.
    pub fn with_approval_handler<F, Fut>(self, resolver: F) -> Self
    where
        F: Fn(ApprovalRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<ApprovalResolution, WireError>> + Send + 'static,
    {
        let resolver = Arc::new(resolver);
        self.with_raw_approval_resolver(move |r: Json| {
            let resolver = resolver.clone();
            async move { encode(&resolver(decode(&r)?).await?) }
        })
    }
}

impl HookEmitter {
    pub(super) async fn consult(
        &self,
        point: InterceptionPoint,
        state: &Json,
        verdict: &HookVerdict,
    ) -> Option<HookVerdict> {
        if !verdict.is_liftable
            || self.config.mode != Mode::Enforce
            || !point.metadata().allows_escalate
        {
            return None;
        }
        let resolver = self.config.resolver.as_ref()?;
        let failed = |detail| {
            HookVerdict::failure(
                HostErrorReason::ApprovalResolverFailed.as_str(),
                detail,
                false,
            )
        };
        let presented = match &self.config.redactor {
            Some(redact) => match catch_unwind(AssertUnwindSafe(|| redact(state.clone()))) {
                Ok(Ok(view)) => view,
                _ => return Some(failed(None)),
            },
            None => state.clone(),
        };
        let identity = match self.identity(point, &presented) {
            Ok(id) => id,
            Err(_) => {
                return Some(HookVerdict::failure(
                    HostErrorReason::ContextInvalid.as_str(),
                    None,
                    false,
                ))
            }
        };
        let request = Members::from([
            ("context".into(), presented),
            ("interception_point".into(), point.as_str().into()),
            (
                "context_identity".into(),
                encode(&identity).expect("nullable string"),
            ),
            ("verdict".into(), verdict.raw.clone()),
        ]);
        let Ok(raw) = encode(&request) else {
            return Some(failed(None));
        };
        if ApprovalRequest::validate_wire(raw.as_raw_str()).is_err() {
            return Some(failed(None));
        }
        let limit = self
            .config
            .resolve_timeout_ms(self.config.approval_timeout, false);
        let resolution = match bounded(limit, self.config.timer.as_deref(), async {
            resolver.resolve(raw).await
        })
        .await
        {
            Ok(Ok(raw)) => raw,
            Err(CallError::Timeout) => return Some(failed(Some("timeout"))),
            Err(CallError::TimerFault) => return Some(failed(Some(TIMER_FAILURE_DETAIL))),
            Ok(Err(_)) | Err(CallError::Failed) => return Some(failed(None)),
        };
        let Ok(fields) = decode::<Members>(&resolution) else {
            return Some(failed(None));
        };
        if member(&fields, "context_identity").and_then(decode::<Option<String>>) != Ok(identity) {
            return Some(HookVerdict::failure(
                HostErrorReason::ApprovalIdentityMismatch.as_str(),
                None,
                false,
            ));
        }
        let outcome = fields.get("outcome").and_then(|v| decode::<String>(v).ok());
        match (outcome.as_deref(), fields.get("verdict")) {
            (Some("unresolved"), None) => Some(HookVerdict::failure(
                HostErrorReason::ApprovalUnresolved.as_str(),
                None,
                false,
            )),
            (Some("approve" | "reject"), Some(raw)) => {
                let result = (|| {
                    ApprovalResolution::validate_wire(resolution.as_raw_str())
                        .map_err(|_| WireError("invalid resolution verdict"))?;
                    super::canonical::check_finite_floats(&resolution)?;
                    super::verdict::check_evidence(&decode(raw)?)?;
                    HookVerdict::parse(raw.clone())
                })();
                Some(result.unwrap_or_else(|_| {
                    HookVerdict::failure(HostErrorReason::VerdictInvalid.as_str(), None, false)
                }))
            }
            _ => Some(failed(None)),
        }
    }
}
