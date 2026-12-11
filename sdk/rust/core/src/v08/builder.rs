// Copyright (c) Microsoft. All rights reserved.

use super::wire::{decode, encode, WireResult};
use super::*;
use futures_util::future::BoxFuture;
use serde::{de::DeserializeOwned, Serialize};
use std::any::TypeId;
use std::future::Future;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

mod sealed {
    pub trait Sealed {}
}

/// One of the eight generated request types.
pub trait HookRequest: sealed::Sealed + Serialize + DeserializeOwned + Send {
    const POINT: InterceptionPoint;
}

#[derive(Clone, Default, Debug)]
pub struct BindingOptions {
    /// Payload-free registration label (1–128 UTF-8 bytes).
    pub name: Option<String>,
    /// `None` inherits the default; `Some(None)` explicitly disables the timeout.
    pub timeout_ms: Option<Option<u64>>,
    pub on_error: Option<OnError>,
}

#[derive(Debug)]
pub struct RawHookCall {
    pub point: InterceptionPoint,
    pub request: Json,
    pub timeout_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub enum RawHookOutcome {
    RawJson(String),
    Json(Json),
    Failed,
    TimedOut,
    Cancelled,
    Invalid,
}

impl<T: Into<RawHookOutcome>, E> From<Result<T, E>> for RawHookOutcome {
    fn from(outcome: Result<T, E>) -> Self {
        outcome.map_or(Self::Failed, Into::into)
    }
}

impl From<Json> for RawHookOutcome {
    fn from(value: Json) -> Self {
        Self::Json(value)
    }
}
impl From<String> for RawHookOutcome {
    fn from(value: String) -> Self {
        Self::RawJson(value)
    }
}
impl From<&str> for RawHookOutcome {
    fn from(value: &str) -> Self {
        Self::RawJson(value.into())
    }
}

#[derive(Clone, Debug)]
pub struct ControlFailureNotice {
    pub index: usize,
    pub label: String,
    pub reason: SubstitutedFor,
    pub message: String,
    pub point: InterceptionPoint,
}

type Handler = dyn Fn(RawHookCall) -> BoxFuture<'static, RawHookOutcome> + Send + Sync;
type Notifier = dyn Fn(&ControlFailureNotice) -> WireResult<()> + Send + Sync;
type Sink = dyn Fn(&InterceptionRecord) -> WireResult<()> + Send + Sync;
type Redactor = dyn Fn(Json) -> WireResult<Json> + Send + Sync;

pub(super) struct RuntimeBinding {
    point_mask: u8,
    pub options: BindingOptions,
    pub handler: Box<Handler>,
}

const _: () = assert!(InterceptionPoint::ALL.len() <= u8::BITS as usize);

fn point_bit(point: InterceptionPoint) -> u8 {
    1 << point as u8
}

impl RuntimeBinding {
    pub(super) fn applies_to(&self, point: InterceptionPoint) -> bool {
        self.point_mask & point_bit(point) != 0
    }
}

pub struct HookEmitterBuilder {
    pub(super) bindings: Vec<RuntimeBinding>,
    pub(super) mode: Mode,
    pub(super) profile: CompositionProfile,
    pub(super) conflict: ConflictResolution,
    pub(super) on_approval: OnApproval,
    pub(super) provider: Option<Arc<dyn IdentityProvider>>,
    pub(super) default_timeout: Option<u64>,
    pub(super) approval_timeout: Option<Option<u64>>,
    pub(super) on_error: OnError,
    pub(super) posture: ToolSeamHostError,
    pub(super) resolver: Option<Box<dyn RawApprovalResolver>>,
    pub(super) redactor: Option<Box<Redactor>>,
    pub(super) notifier: Option<Box<Notifier>>,
    pub(super) sink: Option<Box<Sink>>,
}

impl Default for HookEmitterBuilder {
    fn default() -> Self {
        Self {
            bindings: Vec::new(),
            mode: Mode::Enforce,
            profile: CompositionProfile::SequentialFirstDeny,
            conflict: ConflictResolution::Deny,
            on_approval: OnApproval::Stop,
            provider: Some(Arc::new(JcsSha256IdentityProvider)),
            default_timeout: Some(5000),
            approval_timeout: None,
            on_error: OnError::Deny,
            posture: ToolSeamHostError::Continue,
            resolver: None,
            redactor: None,
            notifier: None,
            sink: None,
        }
    }
}

macro_rules! setting {
    ($name:ident, $field:ident, $ty:ty) => {
        pub fn $name(mut self, value: $ty) -> Self {
            self.$field = value;
            self
        }
    };
}

macro_rules! hooks {
    ($(($on:ident, $add:ident, $op:ident, $hook:ident, $req:ident, $res:ident)),+ $(,)?) => {
        $(impl sealed::Sealed for $req {}
        impl HookRequest for $req { const POINT: InterceptionPoint = Self::INTERCEPTION_POINT; })+
        impl HookEmitterBuilder {
            $(pub fn $on<F, Fut>(self, options: BindingOptions, handler: F) -> Self
                where F: Fn($req) -> Fut + Send + Sync + 'static, Fut: Future<Output=$res> + Send + 'static {
                self.typed(options, move |r| { let fut = handler(r); async move { Ok::<_, std::convert::Infallible>(fut.await) } })
            }
            pub fn $add<H: $hook + 'static>(self, options: BindingOptions, hook: H) -> Self {
                let hook = Arc::new(hook);
                self.typed(options, move |r| { let hook = hook.clone(); async move { hook.$op(r).await } })
            })+

            /// Bind one generated multi-point interceptor at every point.
            pub fn add_interceptor(self, options: BindingOptions, interceptor: impl Interceptor + 'static) -> Self {
                let hook = Arc::new(interceptor);
                self$(.$add(options.clone(), hook.clone()))+
            }
        }
    }
}

hooks! {
    (on_agent_startup, add_agent_startup_hook, agent_startup, AgentStartupHook, AgentStartupRequest, AgentStartupHookResponse),
    (on_input, add_input_hook, input, InputHook, InputRequest, InputHookResponse),
    (on_pre_model_call, add_pre_model_call_hook, pre_model_call, PreModelCallHook, PreModelCallRequest, PreModelHookResponse),
    (on_post_model_call, add_post_model_call_hook, post_model_call, PostModelCallHook, PostModelCallRequest, PostModelHookResponse),
    (on_pre_tool_call, add_pre_tool_call_hook, pre_tool_call, PreToolCallHook, PreToolCallRequest, PreToolHookResponse),
    (on_post_tool_call, add_post_tool_call_hook, post_tool_call, PostToolCallHook, PostToolCallRequest, PostToolHookResponse),
    (on_output, add_output_hook, output, OutputHook, OutputRequest, OutputHookResponse),
    (on_agent_shutdown, add_agent_shutdown_hook, agent_shutdown, AgentShutdownHook, AgentShutdownRequest, AgentShutdownHookResponse),
}

impl HookEmitterBuilder {
    pub fn new() -> Self {
        Self::default()
    }
    setting!(with_enforcement_mode, mode, Mode);
    setting!(with_composition_profile, profile, CompositionProfile);
    setting!(with_on_approval, on_approval, OnApproval);
    setting!(with_default_on_error, on_error, OnError);
    setting!(with_tool_seam_host_error, posture, ToolSeamHostError);

    /// Sets `on_transform_conflict` in [`CompositionProfile::ParallelStrictest`]
    /// or `on_disagreement` in [`CompositionProfile::ParallelUnanimous`].
    /// Sequential profiles ignore this setting.
    pub fn with_conflict_resolution(mut self, resolution: ConflictResolution) -> Self {
        self.conflict = resolution;
        self
    }

    pub fn with_identity_provider(self, provider: impl IdentityProvider) -> Self {
        self.with_shared_identity_provider(Some(Arc::new(provider)))
    }

    /// Install a resolved provider, or `None` for an explicitly unbound host.
    pub fn with_shared_identity_provider(
        mut self,
        provider: Option<Arc<dyn IdentityProvider>>,
    ) -> Self {
        self.provider = provider;
        self
    }
    pub fn without_identity_provider(self) -> Self {
        self.with_shared_identity_provider(None)
    }

    pub fn with_default_timeout_ms(mut self, ms: impl Into<Option<u64>>) -> Self {
        self.default_timeout = ms.into();
        self
    }
    pub fn with_approval_timeout_ms(mut self, ms: impl Into<Option<u64>>) -> Self {
        self.approval_timeout = Some(ms.into());
        self
    }
    pub fn with_on_control_failure(
        mut self,
        f: impl Fn(&ControlFailureNotice) -> WireResult<()> + Send + Sync + 'static,
    ) -> Self {
        self.notifier = Some(Box::new(f));
        self
    }
    pub fn with_record_sink(
        mut self,
        f: impl Fn(&InterceptionRecord) -> WireResult<()> + Send + Sync + 'static,
    ) -> Self {
        self.sink = Some(Box::new(f));
        self
    }
    pub fn with_approval_redactor(
        mut self,
        f: impl Fn(Json) -> WireResult<Json> + Send + Sync + 'static,
    ) -> Self {
        self.redactor = Some(Box::new(f));
        self
    }

    /// Register a raw handler at one point (`None` registers at every point).
    pub fn on_raw<F, Fut, O>(
        self,
        point: impl Into<Option<InterceptionPoint>>,
        options: BindingOptions,
        f: F,
    ) -> Self
    where
        F: Fn(RawHookCall) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = O> + Send + 'static,
        O: Into<RawHookOutcome>,
    {
        match point.into() {
            Some(p) => self.on_raw_at(&[p], options, f),
            None => self.on_raw_at(InterceptionPoint::ALL, options, f),
        }
    }

    /// Register a single handler for all points selected by a binding's `at` list.
    pub(super) fn on_raw_at<F, Fut, O>(
        mut self,
        points: &[InterceptionPoint],
        options: BindingOptions,
        f: F,
    ) -> Self
    where
        F: Fn(RawHookCall) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = O> + Send + 'static,
        O: Into<RawHookOutcome>,
    {
        self.bindings.push(RuntimeBinding {
            point_mask: points.iter().fold(0, |mask, &p| mask | point_bit(p)),
            options,
            handler: Box::new(move |call| {
                let fut = f(call);
                Box::pin(async move { fut.await.into() })
            }),
        });
        self
    }

    fn typed<R, S, F, Fut, E>(self, options: BindingOptions, f: F) -> Self
    where
        R: HookRequest,
        S: Serialize,
        F: Fn(R) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<S, E>> + Send + 'static,
    {
        let f = Arc::new(f);
        self.on_raw(R::POINT, options, move |call| {
            let f = f.clone();
            async move {
                match decode(&call.request) {
                    Ok(r) => match f(r).await {
                        Ok(v) => encode(&v).map_or(RawHookOutcome::Invalid, RawHookOutcome::Json),
                        Err(_) => RawHookOutcome::Failed,
                    },
                    Err(_) => RawHookOutcome::Invalid,
                }
            }
        })
    }

    pub fn build(self) -> WireResult<HookEmitter> {
        let name = self
            .provider
            .as_ref()
            .map(|p| {
                let name = catch_unwind(AssertUnwindSafe(|| p.provider_name().to_owned()))
                    .map_err(|_| WireError("identity provider name failed"))?;
                if p.as_ref().type_id() != TypeId::of::<JcsSha256IdentityProvider>()
                    && (name.starts_with("jcs")
                        || !name.starts_with(|c: char| c.is_ascii_lowercase())
                        || !name.bytes().all(|c| {
                            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')
                        }))
                {
                    return Err(WireError("invalid custom identity provider name"));
                }
                Ok(name)
            })
            .transpose()?;
        if !self.mode.is_known()
            || !self.profile.is_known()
            || !self.conflict.is_known()
            || !self.on_approval.is_known()
            || !self.on_error.is_known()
            || !self.posture.is_known()
        {
            return Err(WireError("unknown runtime setting"));
        }
        let bad_timeout = |ms: Option<u64>| ms.is_some_and(|n| !(1..=3_600_000).contains(&n));
        if bad_timeout(self.default_timeout)
            || bad_timeout(self.approval_timeout.flatten())
            || self.bindings.iter().any(|b| {
                bad_timeout(b.options.timeout_ms.flatten())
                    || b.options.on_error.as_ref().is_some_and(|e| !e.is_known())
                    || b.options
                        .name
                        .as_ref()
                        .is_some_and(|n| n.is_empty() || n.len() > 128)
            })
        {
            return Err(WireError("invalid binding options or timeout"));
        }
        Ok(HookEmitter {
            config: self,
            provider_name: name,
        })
    }
}
