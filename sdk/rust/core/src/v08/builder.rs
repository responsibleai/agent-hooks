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
    /// Omit to deny on failure (§6.3.1).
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

pub(super) type RawHandler =
    dyn Fn(RawHookCall) -> BoxFuture<'static, RawHookOutcome> + Send + Sync;
pub(super) type TimeoutTimer = dyn Fn(u64) -> BoxFuture<'static, ()> + Send + Sync;
type Notifier = dyn Fn(&ControlFailureNotice) -> WireResult<()> + Send + Sync;
pub(super) type Sink = dyn Fn(&InterceptionRecord) -> WireResult<()> + Send + Sync;
type Redactor = dyn Fn(Json) -> WireResult<Json> + Send + Sync;

pub(super) struct RuntimeBinding {
    point_mask: u8,
    pub managed: bool,
    pub options: BindingOptions,
    pub handler: Box<RawHandler>,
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
    default_timeout: Option<Option<u64>>,
    pub(super) approval_timeout: Option<Option<u64>>,
    pub(super) timer: Option<Arc<TimeoutTimer>>,
    pub(super) posture: ToolSeamHostError,
    pub(super) resolver: Option<Box<dyn RawApprovalResolver>>,
    pub(super) redactor: Option<Box<Redactor>>,
    pub(super) notifier: Option<Box<Notifier>>,
    pub(super) sink: Option<Arc<Sink>>,
    pub(super) record_buffer_limit: Option<Option<u64>>,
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
            default_timeout: None,
            approval_timeout: None,
            timer: None,
            posture: ToolSeamHostError::Continue,
            resolver: None,
            redactor: None,
            notifier: None,
            sink: None,
            record_buffer_limit: None,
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

    /// Sets the default deadline. Without an override, managed calls and
    /// builds with an SDK timer default to 5000 ms; other calls are unbounded.
    pub fn with_default_timeout_ms(mut self, ms: impl Into<Option<u64>>) -> Self {
        self.default_timeout = Some(ms.into());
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
    /// Installs a synchronous audit record sink.
    ///
    /// Sinks execute one record at a time per emitter in buffer retention order.
    /// Waiting for an in-flight sink blocks the calling thread (including async
    /// runtime workers), so keep callbacks fast and non-blocking (offload slow
    /// I/O via `try_send`) and never wait on another thread or lock held by code
    /// that emits or records on this emitter. Same-thread re-entrant records are
    /// queued FIFO up to 16 re-entrant sink calls per emission; overflow and
    /// thread-teardown records skip the sink and are retained when buffering is
    /// enabled.
    pub fn with_record_sink(
        mut self,
        f: impl Fn(&InterceptionRecord) -> WireResult<()> + Send + Sync + 'static,
    ) -> Self {
        self.sink = Some(Arc::new(f));
        self
    }

    /// Enables in-memory record retention. `None` is unbounded; a numeric limit
    /// must lie in `1..=MAX_SAFE_INTEGER` and never preallocates storage.
    /// Without this setting records are returned and delivered, but not retained.
    pub fn with_max_buffered_records(mut self, max: impl Into<Option<u64>>) -> Self {
        self.record_buffer_limit = Some(max.into());
        self
    }

    /// Installs an asynchronous sleep timer used to enforce numeric interceptor
    /// and approval-resolver deadlines (enabling runtime-agnostic timeout
    /// enforcement even without the `tokio-timeout` Cargo feature).
    pub fn with_timeout_timer<F, Fut>(mut self, timer: F) -> Self
    where
        F: Fn(u64) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.timer = Some(Arc::new(move |ms| Box::pin(timer(ms))));
        self
    }

    pub(super) fn with_shared_timeout_timer(mut self, timer: Option<Arc<TimeoutTimer>>) -> Self {
        self.timer = timer;
        self
    }

    fn has_timeout_timer(&self) -> bool {
        self.timer.is_some() || cfg!(feature = "tokio-timeout")
    }

    pub(super) fn resolve_timeout_ms(
        &self,
        override_ms: Option<Option<u64>>,
        managed: bool,
    ) -> Option<u64> {
        override_ms
            .or(self.default_timeout)
            .unwrap_or_else(|| (managed || self.has_timeout_timer()).then_some(5000))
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

    /// Register a managed raw handler (§7) that owns its own deadline and cleanup.
    /// The emitter passes the resolved `timeout_ms` on [`RawHookCall`] and does not
    /// wrap the handler in a second outer timer.
    pub fn on_managed_raw<F, Fut, O>(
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
        let points = match point.into() {
            Some(p) => vec![p],
            None => InterceptionPoint::ALL.to_vec(),
        };
        self.on_managed_boxed_raw_at(
            &points,
            options,
            Box::new(move |call| {
                let fut = f(call);
                Box::pin(async move { fut.await.into() })
            }),
        )
    }

    /// Register a single handler for all points selected by a binding's `at` list.
    pub(super) fn on_raw_at<F, Fut, O>(
        self,
        points: &[InterceptionPoint],
        options: BindingOptions,
        f: F,
    ) -> Self
    where
        F: Fn(RawHookCall) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = O> + Send + 'static,
        O: Into<RawHookOutcome>,
    {
        self.on_boxed_raw_at(
            points,
            options,
            Box::new(move |call| {
                let fut = f(call);
                Box::pin(async move { fut.await.into() })
            }),
        )
    }

    pub(super) fn on_boxed_raw_at(
        mut self,
        points: &[InterceptionPoint],
        options: BindingOptions,
        handler: Box<RawHandler>,
    ) -> Self {
        self.bindings.push(RuntimeBinding {
            point_mask: points.iter().fold(0, |mask, &p| mask | point_bit(p)),
            managed: false,
            options,
            handler,
        });
        self
    }

    pub(super) fn on_managed_boxed_raw_at(
        mut self,
        points: &[InterceptionPoint],
        options: BindingOptions,
        handler: Box<RawHandler>,
    ) -> Self {
        self.bindings.push(RuntimeBinding {
            point_mask: points.iter().fold(0, |mask, &p| mask | point_bit(p)),
            managed: true,
            options,
            handler,
        });
        self
    }

    pub(super) fn wrap_typed<R, S, F, Fut, E>(f: F) -> Arc<RawHandler>
    where
        R: HookRequest,
        S: Serialize,
        F: Fn(R) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<S, E>> + Send + 'static,
    {
        let f = Arc::new(f);
        Arc::new(move |call: RawHookCall| {
            let f = f.clone();
            Box::pin(async move {
                match decode(&call.request) {
                    Ok(r) => match f(r).await {
                        Ok(v) => encode(&v).map_or(RawHookOutcome::Invalid, RawHookOutcome::Json),
                        Err(_) => RawHookOutcome::Failed,
                    },
                    Err(_) => RawHookOutcome::Invalid,
                }
            })
        })
    }

    fn typed<R, S, F, Fut, E>(self, options: BindingOptions, f: F) -> Self
    where
        R: HookRequest,
        S: Serialize,
        F: Fn(R) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<S, E>> + Send + 'static,
    {
        let handler = Self::wrap_typed(f);
        self.on_boxed_raw_at(&[R::POINT], options, Box::new(move |call| handler(call)))
    }

    pub fn build(self) -> WireResult<HookEmitter> {
        self.build_with_declaration(None)
    }

    pub(super) fn build_with_declaration(
        mut self,
        resolved_declaration: Option<ResolvedDeclaration>,
    ) -> WireResult<HookEmitter> {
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
            || !self.posture.is_known()
        {
            return Err(WireError("unknown runtime setting"));
        }
        let bad_timeout = |ms: Option<u64>| ms.is_some_and(|n| !(1..=3_600_000).contains(&n));
        if self
            .record_buffer_limit
            .flatten()
            .is_some_and(|n| !(1..=MAX_SAFE_INTEGER).contains(&n))
        {
            return Err(WireError("invalid max_buffered_records bound"));
        }
        if bad_timeout(self.default_timeout.flatten())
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
        let approval_timeout = if self.resolver.is_some() {
            self.resolve_timeout_ms(self.approval_timeout, false)
        } else {
            self.approval_timeout.flatten()
        };
        if !self.has_timeout_timer()
            && (approval_timeout.is_some()
                || self.bindings.iter().any(|b| {
                    !b.managed
                        && self
                            .resolve_timeout_ms(b.options.timeout_ms, false)
                            .is_some()
                }))
        {
            return Err(WireError("numeric SDK timeout requires a timeout timer"));
        }
        let sink = self.sink.take();
        let record_buffer = self
            .record_buffer_limit
            .map(super::record::RecordBuffer::new)
            .map(std::sync::Mutex::new);
        Ok(HookEmitter {
            config: self,
            provider_name: name,
            resolved_declaration,
            record_delivery: std::sync::Mutex::new(()),
            record_sink: std::sync::RwLock::new(sink),
            record_buffer,
        })
    }
}
