// Copyright (c) Microsoft. All rights reserved.

use super::builder::{RawHandler, TimeoutTimer};
use super::wire::{
    check_json_detailed, decode, encode, is_finite_json_float, visit_numbers, Object, Wire,
    WireResult,
};
use super::*;
use futures_util::future::BoxFuture;
use futures_util::FutureExt;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::value::RawValue;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::future::Future;
use std::io::Read as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

/// Largest declaration document accepted by the text and file paths (1 MiB, §7.7.3).
pub const MAX_DECLARATION_BYTES: usize = 1 << 20;

/// Deepest container nesting accepted in a host declaration document (§7.7.3).
pub const MAX_DECLARATION_DEPTH: usize = 32;

const MAX_EXPOSURE_BOUND_CHARS: usize = 512;
const MAX_REFUSAL_DETAIL_CHARS: usize = 512;
const DEFAULT_INTERCEPTOR_TIMEOUT_MS: u64 = 5000;

const FLOOR_POINTS: [InterceptionPoint; 4] = [
    InterceptionPoint::AgentStartup,
    InterceptionPoint::Input,
    InterceptionPoint::Output,
    InterceptionPoint::AgentShutdown,
];

const ALL_KNOBS: [&str; 3] = ["on_approval", "on_transform_conflict", "on_disagreement"];

// ---- errors ------------------------------------------------------------------

/// A payload-free finding explaining why a host declaration was refused (§7.7.6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclarationFinding {
    /// Sanitized RFC 6901 JSON Pointer into the declaration document
    /// (empty string for document-level findings).
    pub pointer: String,
    /// Payload-free description of the refusal reason (at most 512 characters).
    pub detail: String,
}

impl DeclarationFinding {
    fn new(pointer: &str, detail: impl Into<String>) -> Self {
        Self {
            pointer: sanitize_pointer(SchemaRoot::HostDeclaration, pointer),
            detail: truncate_chars(detail.into(), MAX_REFUSAL_DETAIL_CHARS),
        }
    }

    fn new_sanitized(pointer: String, detail: impl Into<String>) -> Self {
        Self {
            pointer,
            detail: truncate_chars(detail.into(), MAX_REFUSAL_DETAIL_CHARS),
        }
    }
}

/// Returned when registering an invalid or reserved binding kind on [`HostRegistry`] (§7.7.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistryError {
    pub detail: String,
}

impl RegistryError {
    fn new(detail: impl Into<String>) -> Self {
        Self {
            detail: detail.into(),
        }
    }
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.detail)
    }
}

impl std::error::Error for RegistryError {}

/// Returned when a host declaration is refused during staged validation (§7.7.6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclarationError {
    pub code: DeclarationErrorCode,
    pub findings: Vec<DeclarationFinding>,
    /// Populated for [`DeclarationErrorCode::SpecUnsupported`].
    pub accepted: Vec<String>,
}

impl DeclarationError {
    fn single(code: DeclarationErrorCode, pointer: &str, detail: impl Into<String>) -> Self {
        Self {
            code,
            findings: vec![DeclarationFinding::new(pointer, detail)],
            accepted: Vec::new(),
        }
    }

    fn spec_unsupported(detail: impl Into<String>) -> Self {
        Self {
            code: DeclarationErrorCode::SpecUnsupported,
            findings: vec![DeclarationFinding::new("/spec", detail)],
            accepted: vec![SPEC_VERSION.to_owned()],
        }
    }

    fn many(code: DeclarationErrorCode, findings: Vec<DeclarationFinding>) -> Self {
        Self {
            code,
            findings,
            accepted: Vec::new(),
        }
    }

    /// First non-empty sanitized JSON Pointer among [`Self::findings`], if any.
    pub fn pointer(&self) -> Option<&str> {
        self.findings
            .iter()
            .find(|f| !f.pointer.is_empty())
            .map(|f| f.pointer.as_str())
    }
}

impl fmt::Display for DeclarationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.code.as_str())?;
        if !self.findings.is_empty() {
            formatter.write_str(": ")?;
            for (idx, finding) in self.findings.iter().enumerate() {
                if idx > 0 {
                    formatter.write_str("; ")?;
                }
                let ptr = if finding.pointer.is_empty() {
                    "/"
                } else {
                    finding.pointer.as_str()
                };
                write!(formatter, "{ptr} {}", finding.detail)?;
            }
        }
        Ok(())
    }
}

impl std::error::Error for DeclarationError {}

// ---- host surface ------------------------------------------------------------

type ExposureBoundValidator = dyn Fn(&str) -> bool + Send + Sync;

/// Describes what the host runtime can honor (§13.1); a declaration's surface
/// must be a subset of it.
#[derive(Clone)]
pub struct HostSurface {
    capabilities: Vec<Capability>,
    explicit_points: Option<Vec<InterceptionPoint>>,
    profiles: ProfileSupport,
    tool_seam_host_error: ToolSeamHostError,
    exposure_bound: Option<String>,
    exposure_bound_validator: Option<Arc<ExposureBoundValidator>>,
    allow_timeouts: bool,
}

impl fmt::Debug for HostSurface {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HostSurface")
            .field("capabilities", &self.capabilities)
            .field("explicit_points", &self.explicit_points)
            .field("profiles", &self.profiles)
            .field("tool_seam_host_error", &self.tool_seam_host_error)
            .field("exposure_bound", &self.exposure_bound)
            .field(
                "has_exposure_bound_validator",
                &self.exposure_bound_validator.is_some(),
            )
            .field("supports_timeouts", &self.supports_timeouts())
            .finish()
    }
}

impl PartialEq for HostSurface {
    fn eq(&self, other: &Self) -> bool {
        self.capabilities == other.capabilities
            && self.explicit_points == other.explicit_points
            && self.profiles == other.profiles
            && self.tool_seam_host_error == other.tool_seam_host_error
            && self.exposure_bound == other.exposure_bound
            && self.allow_timeouts == other.allow_timeouts
    }
}

impl Eq for HostSurface {}

impl Default for HostSurface {
    fn default() -> Self {
        Self::buffered()
    }
}

fn full_profile_support() -> ProfileSupport {
    ProfileSupport {
        sequential_first_deny: Some(FirstDenySupport {
            on_approval: Some(vec![OnApproval::Resume, OnApproval::Stop]),
            additional: BTreeMap::new(),
        }),
        sequential_run_all: Some(RunAllSupport {
            additional: BTreeMap::new(),
        }),
        parallel_strictest: Some(StrictestSupport {
            on_transform_conflict: Some(vec![
                ConflictResolution::Approval,
                ConflictResolution::Deny,
            ]),
            additional: BTreeMap::new(),
        }),
        parallel_unanimous: Some(UnanimousSupport {
            on_disagreement: Some(vec![ConflictResolution::Approval, ConflictResolution::Deny]),
            additional: BTreeMap::new(),
        }),
        additional: BTreeMap::new(),
    }
}

fn normalize_capabilities(caps: impl IntoIterator<Item = Capability>) -> Vec<Capability> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for cap in caps {
        if seen.insert(cap.as_str().to_owned()) {
            out.push(cap);
        }
    }
    out.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    out
}

fn normalize_points(points: impl IntoIterator<Item = InterceptionPoint>) -> Vec<InterceptionPoint> {
    let set: HashSet<InterceptionPoint> = points.into_iter().collect();
    InterceptionPoint::ALL
        .iter()
        .copied()
        .filter(|p| set.contains(p))
        .collect()
}

impl HostSurface {
    /// Default buffered surface: model and tool calls with 64-bit and big-integer
    /// JSON, buffered output, all four composition profiles, `continue` tool-seam
    /// posture, and this build's timeout enforcement support.
    pub fn buffered() -> Self {
        Self::from_capabilities([
            Capability::HostDeclaration,
            Capability::ModelCalls,
            Capability::ToolCalls,
            Capability::ParallelToolCalls,
            Capability::MultiTurn,
            Capability::Int64Json,
            Capability::BigintJson,
        ])
    }

    /// Unbuffered streaming host surface enforcing `exposure_bound` (§12.1a).
    /// Includes [`Capability::Streaming`]; a declaration that omits `surface`
    /// inherits this bound and resolves to `buffered_output: false`.
    pub fn unbuffered(exposure_bound: impl Into<String>) -> Self {
        Self::buffered()
            .with_capability(Capability::Streaming)
            .with_exposure_bound(exposure_bound)
    }

    /// Derives the host surface from its capability set: includes the §3.2 floor
    /// points plus the model and tool pairs implied by `ModelCalls` / `ToolCalls`.
    pub fn from_capabilities(capabilities: impl IntoIterator<Item = Capability>) -> Self {
        Self {
            capabilities: normalize_capabilities(capabilities),
            explicit_points: None,
            profiles: full_profile_support(),
            tool_seam_host_error: ToolSeamHostError::Continue,
            exposure_bound: None,
            exposure_bound_validator: None,
            allow_timeouts: true,
        }
    }

    /// Explicitly overrides the interception points emitted by the host.
    pub fn with_interception_points(
        mut self,
        points: impl IntoIterator<Item = InterceptionPoint>,
    ) -> Self {
        self.explicit_points = Some(normalize_points(points));
        self
    }

    /// Replaces the host's supported capabilities.
    pub fn with_capabilities(mut self, capabilities: impl IntoIterator<Item = Capability>) -> Self {
        self.capabilities = normalize_capabilities(capabilities);
        self
    }

    /// Adds one capability to the host surface.
    pub fn with_capability(mut self, capability: Capability) -> Self {
        if !self.capabilities.contains(&capability) {
            self.capabilities.push(capability);
            self.capabilities.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        }
        self
    }

    /// Removes one capability from the host surface.
    pub fn without_capability(mut self, capability: &Capability) -> Self {
        self.capabilities.retain(|c| c != capability);
        self
    }

    /// Sets the composition profiles and knob values supported by the host.
    pub fn with_profiles(mut self, profiles: ProfileSupport) -> Self {
        self.profiles = profiles;
        self
    }

    /// Sets the tool-seam host-error posture implemented by the host (§13.1).
    pub fn with_tool_seam_host_error(mut self, posture: ToolSeamHostError) -> Self {
        self.tool_seam_host_error = posture;
        self
    }

    /// Sets the exposure bound enforced for unbuffered caller-bound output (§12.1a).
    pub fn with_exposure_bound(mut self, exposure_bound: impl Into<String>) -> Self {
        self.exposure_bound = Some(exposure_bound.into());
        self
    }

    /// Clears any exposure bound, restoring buffered default posture unless
    /// [`Capability::IncrementalOutput`] is declared.
    pub fn without_exposure_bound(mut self) -> Self {
        self.exposure_bound = None;
        self
    }

    /// Installs a confirmation predicate for explicit unbuffered declarations'
    /// `surface.exposure_bound` (§12.1a). When unset, explicit unbuffered
    /// declarations must match [`Self::exposure_bound`] exactly.
    pub fn with_exposure_bound_validator<F>(mut self, validator: F) -> Self
    where
        F: Fn(&str) -> bool + Send + Sync + 'static,
    {
        self.exposure_bound_validator = Some(Arc::new(validator));
        self
    }

    /// Restricts this surface so numeric execution timeouts are refused even
    /// when a timer runtime is compiled or registered (§7.7.6). Timeout support
    /// can only be restricted here; it cannot be falsely claimed without an
    /// active timer implementation (`tokio-timeout` or [`HostRegistry::with_timeout_timer`]).
    pub fn without_timeout_support(mut self) -> Self {
        self.allow_timeouts = false;
        self
    }

    /// Interception points emitted by the host in §3 lifecycle order.
    pub fn interception_points(&self) -> Vec<InterceptionPoint> {
        if let Some(points) = &self.explicit_points {
            return points.clone();
        }
        let has_model = self.capabilities.contains(&Capability::ModelCalls);
        let has_tool = self.capabilities.contains(&Capability::ToolCalls);
        InterceptionPoint::ALL
            .iter()
            .copied()
            .filter(|point| match point {
                InterceptionPoint::PreModelCall | InterceptionPoint::PostModelCall => has_model,
                InterceptionPoint::PreToolCall | InterceptionPoint::PostToolCall => has_tool,
                _ => true,
            })
            .collect()
    }

    pub fn capabilities(&self) -> &[Capability] {
        &self.capabilities
    }

    pub fn profiles(&self) -> &ProfileSupport {
        &self.profiles
    }

    pub fn tool_seam_host_error(&self) -> &ToolSeamHostError {
        &self.tool_seam_host_error
    }

    pub fn exposure_bound(&self) -> Option<&str> {
        self.exposure_bound.as_deref()
    }

    pub fn is_buffered(&self) -> bool {
        self.exposure_bound.is_none() && !self.capabilities.contains(&Capability::IncrementalOutput)
    }

    /// Whether this surface supports numeric execution timeouts using the
    /// compiled `tokio-timeout` runtime. A [`HostRegistry`] may additionally
    /// install a runtime-agnostic timer via [`HostRegistry::with_timeout_timer`].
    pub fn supports_timeouts(&self) -> bool {
        self.allow_timeouts && cfg!(feature = "tokio-timeout")
    }

    pub(super) fn allows_timeouts(&self) -> bool {
        self.allow_timeouts
    }

    fn confirms_exposure_bound(&self, declared: &str) -> bool {
        if let Some(validator) = &self.exposure_bound_validator {
            matches!(
                catch_unwind(AssertUnwindSafe(|| validator(declared))),
                Ok(true)
            )
        } else {
            self.exposure_bound.as_deref() == Some(declared)
        }
    }
}

// ---- binding definitions, raw interceptors, and typed hooks ------------------

/// Resolved metadata and opaque `config` passed to a kind validator or factory (§7.7.5).
///
/// [`fmt::Debug`] redacts [`Self::config`] so secret values do not leak into debug logs.
#[derive(Clone, Eq, PartialEq)]
pub struct BindingDefinition {
    /// Unique binding identifier (also stamped on `verdicts[].name`).
    pub id: String,
    /// Registered binding kind name.
    pub kind: String,
    /// Opaque configuration in RFC 8785 form (`{}` when omitted, `null` when
    /// explicit). The resolved declaration itself retains the original JSON.
    pub config: Json,
    /// Resolved interception points this binding runs at (in §3 lifecycle order).
    pub at: Vec<InterceptionPoint>,
    /// Resolved per-binding timeout in milliseconds (`None` is unbounded).
    pub timeout_ms: Option<u64>,
    /// Resolved failure posture for this binding.
    pub on_error: OnError,
    /// Optional informative `host` block from the declaration.
    pub host: Option<Host>,
    /// Selected specification version (`SPEC_VERSION`).
    pub spec: String,
}

impl fmt::Debug for BindingDefinition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BindingDefinition")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("config", &"<redacted>")
            .field("at", &self.at)
            .field("timeout_ms", &self.timeout_ms)
            .field("on_error", &self.on_error)
            .field("host", &self.host)
            .field("spec", &self.spec)
            .finish()
    }
}

impl BindingDefinition {
    /// Parses canonical JSON into a `serde_json::Value`. A large binary64 number
    /// may have integer spelling in RFC 8785 even though it needs a float here.
    pub fn config_value(&self) -> Result<serde_json::Value, WireError> {
        self.config.to_value_lossy()
    }
}

/// Raw wire-JSON interceptor for out-of-process, scripted, and dynamic hosts.
#[async_trait::async_trait]
pub trait RawInterceptor: Send + Sync {
    async fn intercept(&self, call: RawHookCall) -> RawHookOutcome;
}

#[async_trait::async_trait]
impl<F, Fut, O> RawInterceptor for F
where
    F: Fn(RawHookCall) -> Fut + Send + Sync,
    Fut: Future<Output = O> + Send,
    O: Into<RawHookOutcome>,
{
    async fn intercept(&self, call: RawHookCall) -> RawHookOutcome {
        self(call).await.into()
    }
}

#[async_trait::async_trait]
impl RawInterceptor for Arc<dyn RawInterceptor> {
    async fn intercept(&self, call: RawHookCall) -> RawHookOutcome {
        (**self).intercept(call).await
    }
}

#[async_trait::async_trait]
impl RawInterceptor for Box<dyn RawInterceptor> {
    async fn intercept(&self, call: RawHookCall) -> RawHookOutcome {
        (**self).intercept(call).await
    }
}

/// A typed hook binding returned by a [`HostRegistry`] hook-kind factory.
///
/// Covers either all eight points (via [`TypedHook::from_interceptor`]) or an
/// explicit subset of per-point hook implementations. During declaration
/// loading, every point in the binding's resolved `at` set must be covered or
/// the binding is refused with [`DeclarationErrorCode::BindingRejected`].
/// For a hook that owns deadline and cleanup, use [`HostRegistry::add_managed_kind`]
/// and return a [`RawHookOutcome`] instead.
pub struct TypedHook {
    handlers: [Option<Arc<RawHandler>>; 8],
}

impl Default for TypedHook {
    fn default() -> Self {
        Self::new()
    }
}

impl TypedHook {
    pub fn new() -> Self {
        Self {
            handlers: [None, None, None, None, None, None, None, None],
        }
    }

    pub fn supports(&self, point: InterceptionPoint) -> bool {
        self.handlers[point as usize].is_some()
    }

    fn into_handler(
        self,
        bound_points: &[InterceptionPoint],
        kind: &str,
        index: usize,
    ) -> Result<Box<RawHandler>, DeclarationError> {
        if self.handlers.iter().all(Option::is_none) {
            return Err(reject_binding(
                index,
                format!("the {kind} hook implements no per-point hook interface"),
            ));
        }
        for &point in bound_points {
            if !self.supports(point) {
                return Err(reject_binding(
                    index,
                    format!("the {kind} hook does not implement {}", point.as_str()),
                ));
            }
        }
        let handlers = self.handlers;
        Ok(Box::new(move |call: RawHookCall| {
            let point = call.point;
            match &handlers[point as usize] {
                Some(handler) => handler(call),
                None => Box::pin(async { RawHookOutcome::Failed }),
            }
        }))
    }
}

macro_rules! typed_hook_methods {
    ($(($on:ident, $with:ident, $op:ident, $hook:ident, $req:ident, $res:ident)),+ $(,)?) => {
        impl TypedHook {
            $(
                pub fn $on<F, Fut>(mut self, handler: F) -> Self
                where
                    F: Fn($req) -> Fut + Send + Sync + 'static,
                    Fut: Future<Output = $res> + Send + 'static,
                {
                    let wrapped = HookEmitterBuilder::wrap_typed(move |r| {
                        let fut = handler(r);
                        async move { Ok::<_, std::convert::Infallible>(fut.await) }
                    });
                    self.handlers[$req::INTERCEPTION_POINT as usize] = Some(wrapped);
                    self
                }

                pub fn $with<H: $hook + 'static>(mut self, hook: H) -> Self {
                    let hook = Arc::new(hook);
                    let wrapped = HookEmitterBuilder::wrap_typed(move |r| {
                        let hook = hook.clone();
                        async move { hook.$op(r).await }
                    });
                    self.handlers[$req::INTERCEPTION_POINT as usize] = Some(wrapped);
                    self
                }
            )+

            /// Builds a `TypedHook` covering all eight points from one composite [`Interceptor`].
            pub fn from_interceptor(interceptor: impl Interceptor + 'static) -> Self {
                let hook = Arc::new(interceptor);
                Self::new()$(.$with(hook.clone()))+
            }
        }
    };
}

typed_hook_methods! {
    (on_agent_startup, with_agent_startup_hook, agent_startup, AgentStartupHook, AgentStartupRequest, AgentStartupHookResponse),
    (on_input, with_input_hook, input, InputHook, InputRequest, InputHookResponse),
    (on_pre_model_call, with_pre_model_call_hook, pre_model_call, PreModelCallHook, PreModelCallRequest, PreModelHookResponse),
    (on_post_model_call, with_post_model_call_hook, post_model_call, PostModelCallHook, PostModelCallRequest, PostModelHookResponse),
    (on_pre_tool_call, with_pre_tool_call_hook, pre_tool_call, PreToolCallHook, PreToolCallRequest, PreToolHookResponse),
    (on_post_tool_call, with_post_tool_call_hook, post_tool_call, PostToolCallHook, PostToolCallRequest, PostToolHookResponse),
    (on_output, with_output_hook, output, OutputHook, OutputRequest, OutputHookResponse),
    (on_agent_shutdown, with_agent_shutdown_hook, agent_shutdown, AgentShutdownHook, AgentShutdownRequest, AgentShutdownHookResponse),
}

// ---- resolved declaration ----------------------------------------------------

/// Canonical resolved Spec 0.8 host declaration (§7.7.3, §7.7.7).
///
/// Every default is filled, legacy and unknown members are dropped, sets are
/// sorted (interception points in §3 lifecycle order, other sets lexically),
/// and opaque `bindings[].config` and `extensions` are preserved verbatim.
///
/// [`PartialEq`] and [`Eq`] compare the RFC 8785 canonical JSON bytes
/// ([`Self::canonical_json`]), so declarations differing only in opaque key
/// order or whitespace compare equal (§7.7.7). [`fmt::Debug`] redacts opaque
/// `bindings[].config` and `extensions` values.
#[derive(Clone)]
pub struct ResolvedDeclaration {
    declaration: HostDeclaration,
    json: Json,
    canonical: String,
}

impl PartialEq for ResolvedDeclaration {
    fn eq(&self, other: &Self) -> bool {
        self.canonical == other.canonical
    }
}

impl Eq for ResolvedDeclaration {}

impl fmt::Debug for ResolvedDeclaration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let binding_ids: Vec<&str> = self
            .declaration
            .bindings
            .iter()
            .map(|b| b.id.as_str())
            .collect();
        let extension_keys: Vec<&str> = self
            .declaration
            .extensions
            .as_ref()
            .map(|ext| ext.keys().map(String::as_str).collect())
            .unwrap_or_default();
        formatter
            .debug_struct("ResolvedDeclaration")
            .field("spec", &SPEC_VERSION)
            .field("id", &self.declaration.id)
            .field("host", &self.declaration.host)
            .field("configuration", &self.declaration.configuration)
            .field("surface", &self.declaration.surface)
            .field("binding_ids", &binding_ids)
            .field("extension_keys", &extension_keys)
            .finish()
    }
}

impl ResolvedDeclaration {
    /// Read-only view of the resolved typed declaration.
    pub fn as_declaration(&self) -> &HostDeclaration {
        &self.declaration
    }

    /// Returns a fresh owned copy of the resolved typed declaration.
    pub fn to_declaration(&self) -> HostDeclaration {
        self.declaration.clone()
    }

    /// Read-only view of the resolved wire JSON token.
    pub fn as_json(&self) -> &Json {
        &self.json
    }

    /// Returns a fresh owned copy of the resolved wire JSON token.
    pub fn to_json(&self) -> Json {
        self.json.clone()
    }

    /// RFC 8785 canonical JSON of the resolved declaration (§7.7.7 oracle).
    pub fn canonical_json(&self) -> &str {
        &self.canonical
    }
}

// ---- host registry -----------------------------------------------------------

type ConfigValidator = dyn Fn(&BindingDefinition) -> Result<(), ()> + Send + Sync;
type SyncRawFactory = dyn Fn(&BindingDefinition) -> Result<Box<RawHandler>, ()> + Send + Sync;
type SyncHookFactory = dyn Fn(&BindingDefinition) -> Result<TypedHook, ()> + Send + Sync;
type AsyncRawFactory =
    dyn Fn(BindingDefinition) -> BoxFuture<'static, Result<Box<RawHandler>, ()>> + Send + Sync;
type AsyncHookFactory =
    dyn Fn(BindingDefinition) -> BoxFuture<'static, Result<TypedHook, ()>> + Send + Sync;
type SharedNotifier = dyn Fn(&ControlFailureNotice) -> WireResult<()> + Send + Sync;
type SharedSink = dyn Fn(&InterceptionRecord) -> WireResult<()> + Send + Sync;
type SharedRedactor = dyn Fn(Json) -> WireResult<Json> + Send + Sync;

enum KindFactory {
    SyncRaw(Arc<SyncRawFactory>),
    SyncHook(Arc<SyncHookFactory>),
    AsyncRaw(Arc<AsyncRawFactory>),
    AsyncHook(Arc<AsyncHookFactory>),
}

impl KindFactory {
    fn is_async(&self) -> bool {
        matches!(self, Self::AsyncRaw(_) | Self::AsyncHook(_))
    }
}

struct KindRegistration {
    factory: KindFactory,
    validate_config: Option<Arc<ConfigValidator>>,
    managed: bool,
}

struct NamedIdentityProvider {
    name: String,
    inner: Arc<dyn IdentityProvider>,
}

impl IdentityProvider for NamedIdentityProvider {
    fn provider_name(&self) -> &str {
        &self.name
    }

    fn compute(&self, point: InterceptionPoint, request: &Json) -> WireResult<String> {
        self.inner.compute(point, request)
    }
}

struct SharedApprovalResolver(Arc<dyn RawApprovalResolver>);

#[async_trait::async_trait]
impl RawApprovalResolver for SharedApprovalResolver {
    async fn resolve(&self, request: Json) -> WireResult<Json> {
        self.0.resolve(request).await
    }
}

/// The named runtime components a host declaration may reference (§7.7).
///
/// Ordinary hosts construct a registry with [`HostRegistry::new`], which refuses
/// the reserved `agent_hooks.*` and `ctk.*` kind namespaces (§7.7.5). Conformance
/// runners use [`HostRegistry::for_conformance`] to permit `ctk.*`.
///
/// # Panic-hook hygiene
///
/// Declaration loading catches panics inside kind validators and factories via
/// `std::panic::catch_unwind` so panic payloads never appear in
/// [`DeclarationError`]. Rust's default process panic hook still prints panic
/// messages to stderr before unwinding; hosts requiring secret-free stderr logs
/// should install a custom process panic hook (`std::panic::set_hook`) or return
/// `Err` instead of panicking with configuration values.
pub struct HostRegistry {
    surface: HostSurface,
    allow_ctk_kinds: bool,
    kinds: HashMap<String, KindRegistration>,
    identity_providers: HashMap<String, Arc<dyn IdentityProvider>>,
    approval_resolvers: HashMap<String, Arc<dyn RawApprovalResolver>>,
    approval_redactors: HashMap<String, Arc<SharedRedactor>>,
    notifier: Option<Arc<SharedNotifier>>,
    sink: Option<Arc<SharedSink>>,
    timer: Option<Arc<TimeoutTimer>>,
}

impl Default for HostRegistry {
    fn default() -> Self {
        Self::new(HostSurface::default())
    }
}

impl fmt::Debug for HostRegistry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HostRegistry")
            .field("surface", &self.surface)
            .field("allow_ctk_kinds", &self.allow_ctk_kinds)
            .field("kinds", &self.kinds.keys().collect::<Vec<_>>())
            .field(
                "identity_providers",
                &self.identity_providers.keys().collect::<Vec<_>>(),
            )
            .field(
                "approval_resolvers",
                &self.approval_resolvers.keys().collect::<Vec<_>>(),
            )
            .field(
                "approval_redactors",
                &self.approval_redactors.keys().collect::<Vec<_>>(),
            )
            .field("has_notifier", &self.notifier.is_some())
            .field("has_sink", &self.sink.is_some())
            .field("supports_timeouts", &self.supports_timeouts())
            .finish()
    }
}

fn wrap_raw_interceptor(interceptor: impl RawInterceptor + 'static) -> Box<RawHandler> {
    let interceptor = Arc::new(interceptor);
    Box::new(move |call: RawHookCall| {
        let interceptor = interceptor.clone();
        Box::pin(async move { interceptor.intercept(call).await })
    })
}

fn wrap_validator<V, Ev>(validate_config: V) -> Arc<ConfigValidator>
where
    V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
{
    Arc::new(move |def| validate_config(def).map_err(|_| ()))
}

fn is_valid_kind_grammar(kind: &str) -> bool {
    if kind.is_empty() || kind.chars().count() > 128 {
        return false;
    }
    let mut segments = 0usize;
    for segment in kind.split('.') {
        let mut bytes = segment.bytes();
        let Some(first) = bytes.next() else {
            return false;
        };
        if !first.is_ascii_lowercase() {
            return false;
        }
        if !bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
        {
            return false;
        }
        segments += 1;
    }
    segments >= 2
}

impl HostRegistry {
    /// Creates a registry over the host's declared runtime surface.
    /// Rejects binding kinds under the reserved `agent_hooks.*` and `ctk.*`
    /// namespaces (§7.7.5).
    pub fn new(surface: HostSurface) -> Self {
        Self {
            surface,
            allow_ctk_kinds: false,
            kinds: HashMap::new(),
            identity_providers: HashMap::new(),
            approval_resolvers: HashMap::new(),
            approval_redactors: HashMap::new(),
            notifier: None,
            sink: None,
            timer: None,
        }
    }

    /// Creates a conformance-kit registry over `surface` that permits registering
    /// `ctk.*` binding kinds while still refusing `agent_hooks.*` (§7.7.5).
    pub fn for_conformance(surface: HostSurface) -> Self {
        Self {
            allow_ctk_kinds: true,
            ..Self::new(surface)
        }
    }

    pub fn surface(&self) -> &HostSurface {
        &self.surface
    }

    /// Returns `true` iff this registry can genuinely enforce numeric execution
    /// deadlines (either via the `tokio-timeout` feature or an installed
    /// [`Self::with_timeout_timer`], unless restricted by
    /// [`HostSurface::without_timeout_support`]).
    pub fn supports_timeouts(&self) -> bool {
        self.surface.allows_timeouts() && (cfg!(feature = "tokio-timeout") || self.timer.is_some())
    }

    /// Restricts this registry so numeric execution timeouts are refused even
    /// when a timer runtime is compiled or registered (§7.7.6).
    pub fn without_timeout_support(mut self) -> Self {
        self.surface = self.surface.without_timeout_support();
        self
    }

    /// Installs a real asynchronous sleep timer used to enforce numeric
    /// interceptor and approval-resolver deadlines (enabling runtime-agnostic
    /// timeout enforcement without the `tokio-timeout` Cargo feature).
    pub fn with_timeout_timer<F, Fut>(mut self, timer: F) -> Self
    where
        F: Fn(u64) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.timer = Some(Arc::new(move |ms| Box::pin(timer(ms))));
        self
    }

    fn validate_kind_name(&self, kind: &str) -> Result<(), RegistryError> {
        if !is_valid_kind_grammar(kind) {
            return Err(RegistryError::new(
                "kind must match ^[a-z][a-z0-9_-]*(\\.[a-z][a-z0-9_-]*)+$ and be at most 128 characters (see spec §7.7.5)",
            ));
        }
        let head = kind.split('.').next().unwrap_or("");
        if head == "agent_hooks" {
            return Err(RegistryError::new(
                "kind uses the reserved 'agent_hooks' namespace (see spec §7.7.5)",
            ));
        }
        if head == "ctk" && !self.allow_ctk_kinds {
            return Err(RegistryError::new(
                "kind uses the reserved 'ctk' namespace; use HostRegistry::for_conformance (see spec §7.7.5)",
            ));
        }
        Ok(())
    }

    fn insert_kind(
        &mut self,
        kind: String,
        registration: KindRegistration,
    ) -> Result<(), RegistryError> {
        self.validate_kind_name(&kind)?;
        self.kinds.insert(kind, registration);
        Ok(())
    }

    /// Registers a synchronous factory instantiating raw wire interceptors for `kind`.
    pub fn add_kind<F, I, E>(
        mut self,
        kind: impl Into<String>,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        F: Fn(&BindingDefinition) -> Result<I, E> + Send + Sync + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::SyncRaw(Arc::new(move |def| {
                    factory(def).map(wrap_raw_interceptor).map_err(|_| ())
                })),
                validate_config: None,
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers a synchronous raw-interceptor factory with a `validate_config`
    /// callback invoked during both `validate_declaration*` and `from_declaration*`
    /// before factory instantiation.
    pub fn add_kind_with_validator<V, Ev, F, I, E>(
        mut self,
        kind: impl Into<String>,
        validate_config: V,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
        F: Fn(&BindingDefinition) -> Result<I, E> + Send + Sync + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::SyncRaw(Arc::new(move |def| {
                    factory(def).map(wrap_raw_interceptor).map_err(|_| ())
                })),
                validate_config: Some(wrap_validator(validate_config)),
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers a synchronous factory for a **managed** interceptor kind (§7).
    /// Managed interceptors receive the resolved `timeout_ms` on [`BindingDefinition`]
    /// and [`RawHookCall`] and own their own deadline and cleanup; the emitter does
    /// not wrap them in a second outer timer.
    pub fn add_managed_kind<F, I, E>(
        mut self,
        kind: impl Into<String>,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        F: Fn(&BindingDefinition) -> Result<I, E> + Send + Sync + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::SyncRaw(Arc::new(move |def| {
                    factory(def).map(wrap_raw_interceptor).map_err(|_| ())
                })),
                validate_config: None,
                managed: true,
            },
        )?;
        Ok(self)
    }

    /// Registers a synchronous managed-interceptor factory with a `validate_config` callback (§7).
    pub fn add_managed_kind_with_validator<V, Ev, F, I, E>(
        mut self,
        kind: impl Into<String>,
        validate_config: V,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
        F: Fn(&BindingDefinition) -> Result<I, E> + Send + Sync + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::SyncRaw(Arc::new(move |def| {
                    factory(def).map(wrap_raw_interceptor).map_err(|_| ())
                })),
                validate_config: Some(wrap_validator(validate_config)),
                managed: true,
            },
        )?;
        Ok(self)
    }

    /// Registers an asynchronous factory instantiating raw wire interceptors for `kind`.
    pub fn add_async_kind<F, Fut, I, E>(
        mut self,
        kind: impl Into<String>,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        F: Fn(BindingDefinition) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<I, E>> + Send + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::AsyncRaw(Arc::new(move |def| {
                    let fut = factory(def);
                    Box::pin(async move { fut.await.map(wrap_raw_interceptor).map_err(|_| ()) })
                })),
                validate_config: None,
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers an asynchronous raw-interceptor factory with a `validate_config` callback.
    pub fn add_async_kind_with_validator<V, Ev, F, Fut, I, E>(
        mut self,
        kind: impl Into<String>,
        validate_config: V,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
        F: Fn(BindingDefinition) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<I, E>> + Send + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::AsyncRaw(Arc::new(move |def| {
                    let fut = factory(def);
                    Box::pin(async move { fut.await.map(wrap_raw_interceptor).map_err(|_| ()) })
                })),
                validate_config: Some(wrap_validator(validate_config)),
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers an asynchronous factory for a **managed** interceptor kind (§7).
    pub fn add_async_managed_kind<F, Fut, I, E>(
        mut self,
        kind: impl Into<String>,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        F: Fn(BindingDefinition) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<I, E>> + Send + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::AsyncRaw(Arc::new(move |def| {
                    let fut = factory(def);
                    Box::pin(async move { fut.await.map(wrap_raw_interceptor).map_err(|_| ()) })
                })),
                validate_config: None,
                managed: true,
            },
        )?;
        Ok(self)
    }

    /// Registers an asynchronous managed-interceptor factory with a `validate_config` callback (§7).
    pub fn add_async_managed_kind_with_validator<V, Ev, F, Fut, I, E>(
        mut self,
        kind: impl Into<String>,
        validate_config: V,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
        F: Fn(BindingDefinition) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<I, E>> + Send + 'static,
        I: RawInterceptor + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::AsyncRaw(Arc::new(move |def| {
                    let fut = factory(def);
                    Box::pin(async move { fut.await.map(wrap_raw_interceptor).map_err(|_| ()) })
                })),
                validate_config: Some(wrap_validator(validate_config)),
                managed: true,
            },
        )?;
        Ok(self)
    }

    /// Registers a synchronous factory instantiating a [`TypedHook`] for `kind`.
    pub fn add_hook_kind<F, E>(
        mut self,
        kind: impl Into<String>,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        F: Fn(&BindingDefinition) -> Result<TypedHook, E> + Send + Sync + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::SyncHook(Arc::new(move |def| factory(def).map_err(|_| ()))),
                validate_config: None,
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers a synchronous [`TypedHook`] factory with a `validate_config` callback.
    pub fn add_hook_kind_with_validator<V, Ev, F, E>(
        mut self,
        kind: impl Into<String>,
        validate_config: V,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
        F: Fn(&BindingDefinition) -> Result<TypedHook, E> + Send + Sync + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::SyncHook(Arc::new(move |def| factory(def).map_err(|_| ()))),
                validate_config: Some(wrap_validator(validate_config)),
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers an asynchronous factory instantiating a [`TypedHook`] for `kind`.
    pub fn add_async_hook_kind<F, Fut, E>(
        mut self,
        kind: impl Into<String>,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        F: Fn(BindingDefinition) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<TypedHook, E>> + Send + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::AsyncHook(Arc::new(move |def| {
                    let fut = factory(def);
                    Box::pin(async move { fut.await.map_err(|_| ()) })
                })),
                validate_config: None,
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers an asynchronous [`TypedHook`] factory with a `validate_config` callback.
    pub fn add_async_hook_kind_with_validator<V, Ev, F, Fut, E>(
        mut self,
        kind: impl Into<String>,
        validate_config: V,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
        F: Fn(BindingDefinition) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<TypedHook, E>> + Send + 'static,
    {
        self.insert_kind(
            kind.into(),
            KindRegistration {
                factory: KindFactory::AsyncHook(Arc::new(move |def| {
                    let fut = factory(def);
                    Box::pin(async move { fut.await.map_err(|_| ()) })
                })),
                validate_config: Some(wrap_validator(validate_config)),
                managed: false,
            },
        )?;
        Ok(self)
    }

    /// Registers a synchronous factory instantiating a full-lifecycle [`Interceptor`] for `kind`.
    pub fn add_interceptor_kind<F, I, E>(
        self,
        kind: impl Into<String>,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        F: Fn(&BindingDefinition) -> Result<I, E> + Send + Sync + 'static,
        I: Interceptor + 'static,
    {
        self.add_hook_kind(kind, move |def| {
            factory(def).map(TypedHook::from_interceptor)
        })
    }

    /// Registers a synchronous [`Interceptor`] factory with a `validate_config` callback.
    pub fn add_interceptor_kind_with_validator<V, Ev, F, I, E>(
        self,
        kind: impl Into<String>,
        validate_config: V,
        factory: F,
    ) -> Result<Self, RegistryError>
    where
        V: Fn(&BindingDefinition) -> Result<(), Ev> + Send + Sync + 'static,
        F: Fn(&BindingDefinition) -> Result<I, E> + Send + Sync + 'static,
        I: Interceptor + 'static,
    {
        self.add_hook_kind_with_validator(kind, validate_config, move |def| {
            factory(def).map(TypedHook::from_interceptor)
        })
    }

    /// Registers a named custom context identity provider referenced by
    /// `configuration.identity_provider`.
    pub fn add_identity_provider(
        mut self,
        name: impl Into<String>,
        provider: impl IdentityProvider + 'static,
    ) -> Self {
        let name = name.into();
        let wrapped = Arc::new(NamedIdentityProvider {
            name: name.clone(),
            inner: Arc::new(provider),
        });
        self.identity_providers.insert(name, wrapped);
        self
    }

    /// Registers a named typed [`ApprovalResolver`] referenced by
    /// `configuration.approval.resolver`.
    pub fn add_approval_resolver(
        self,
        name: impl Into<String>,
        resolver: impl ApprovalResolver + 'static,
    ) -> Self {
        let resolver = Arc::new(resolver);
        self.add_approval_handler(name, move |req| {
            let resolver = resolver.clone();
            async move {
                resolver
                    .resolve(req)
                    .await
                    .map_err(|_| WireError::new("approval resolver failed"))
            }
        })
    }

    /// Registers a named typed approval resolver closure referenced by
    /// `configuration.approval.resolver`.
    pub fn add_approval_handler<F, Fut>(mut self, name: impl Into<String>, resolver: F) -> Self
    where
        F: Fn(ApprovalRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<ApprovalResolution, WireError>> + Send + 'static,
    {
        let resolver = Arc::new(resolver);
        self.approval_resolvers.insert(
            name.into(),
            Arc::new(move |raw: Json| {
                let resolver = resolver.clone();
                async move { encode(&resolver(decode(&raw)?).await?) }
            }),
        );
        self
    }

    /// Registers a named raw wire-JSON [`RawApprovalResolver`] referenced by
    /// `configuration.approval.resolver`.
    pub fn add_raw_approval_resolver(
        mut self,
        name: impl Into<String>,
        resolver: impl RawApprovalResolver + 'static,
    ) -> Self {
        self.approval_resolvers
            .insert(name.into(), Arc::new(resolver));
        self
    }

    /// Registers a named approval redactor referenced by `configuration.approval.redactor`.
    pub fn add_approval_redactor<F>(mut self, name: impl Into<String>, redactor: F) -> Self
    where
        F: Fn(Json) -> Result<Json, WireError> + Send + Sync + 'static,
    {
        self.approval_redactors
            .insert(name.into(), Arc::new(redactor));
        self
    }

    /// Registers the control-failure notifier required whenever any binding
    /// resolves to `on_error: continue` (§6.3.1).
    pub fn on_control_failure<F>(mut self, notifier: F) -> Self
    where
        F: Fn(&ControlFailureNotice) -> Result<(), WireError> + Send + Sync + 'static,
    {
        self.notifier = Some(Arc::new(notifier));
        self
    }

    /// Installs the audit record sink used by emitters constructed from this
    /// registry.
    ///
    /// Sinks run synchronously, one record at a time per emitter (the sink
    /// closure is shared across emitters built from the same registry), in
    /// buffer retention order. A slow sink blocks calling threads on that
    /// emitter (including async runtime workers) and must not wait on another
    /// thread or lock held by code that records on the same emitter. Same-thread
    /// re-entrant records are queued FIFO up to 16 re-entrant sink calls per
    /// emission; overflow and thread-teardown records skip the sink and are
    /// retained when buffering is enabled.
    pub fn with_record_sink<F>(mut self, sink: F) -> Self
    where
        F: Fn(&InterceptionRecord) -> Result<(), WireError> + Send + Sync + 'static,
    {
        self.sink = Some(Arc::new(sink));
        self
    }

    /// Validates and resolves a declaration JSON document (§7.7.6) without
    /// invoking binding factories. Registered `validate_config` callbacks run
    /// in binding order.
    pub fn validate_declaration_str(
        &self,
        json: &str,
    ) -> Result<ResolvedDeclaration, DeclarationError> {
        validate_str(json, self)
    }

    /// Validates and resolves a declaration file on disk (§7.7.6) without
    /// invoking binding factories.
    pub fn validate_declaration_file(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<ResolvedDeclaration, DeclarationError> {
        let text = read_document(path.as_ref())?;
        validate_str(&text, self)
    }

    /// Validates and resolves a typed [`HostDeclaration`] (§7.7.6) without
    /// invoking binding factories.
    pub fn validate_declaration(
        &self,
        declaration: &HostDeclaration,
    ) -> Result<ResolvedDeclaration, DeclarationError> {
        let text = serialize_declaration(declaration)?;
        validate_str(&text, self)
    }
}

// ---- HookEmitter declaration entrypoints -------------------------------------

impl HookEmitter {
    /// Validates and resolves a declaration JSON document without instantiating
    /// binding factories.
    pub fn validate_declaration_str(
        json: &str,
        registry: &HostRegistry,
    ) -> Result<ResolvedDeclaration, DeclarationError> {
        registry.validate_declaration_str(json)
    }

    /// Validates and resolves a declaration file on disk without instantiating
    /// binding factories.
    pub fn validate_declaration_file(
        path: impl AsRef<Path>,
        registry: &HostRegistry,
    ) -> Result<ResolvedDeclaration, DeclarationError> {
        registry.validate_declaration_file(path)
    }

    /// Validates and resolves a typed [`HostDeclaration`] without instantiating
    /// binding factories.
    pub fn validate_declaration(
        declaration: &HostDeclaration,
        registry: &HostRegistry,
    ) -> Result<ResolvedDeclaration, DeclarationError> {
        registry.validate_declaration(declaration)
    }

    /// Builds and seals a [`HookEmitter`] from a host declaration JSON document (§7.7).
    pub fn from_declaration_str(
        json: &str,
        registry: &HostRegistry,
    ) -> Result<Self, DeclarationError> {
        load_sync(json, registry)
    }

    /// Builds and seals a [`HookEmitter`] from a host declaration file on disk (§7.7).
    pub fn from_declaration_file(
        path: impl AsRef<Path>,
        registry: &HostRegistry,
    ) -> Result<Self, DeclarationError> {
        let text = read_document(path.as_ref())?;
        load_sync(&text, registry)
    }

    /// Builds and seals a [`HookEmitter`] from a typed [`HostDeclaration`] (§7.7).
    pub fn from_declaration(
        declaration: &HostDeclaration,
        registry: &HostRegistry,
    ) -> Result<Self, DeclarationError> {
        let text = serialize_declaration(declaration)?;
        load_sync(&text, registry)
    }

    /// Asynchronously builds and seals a [`HookEmitter`] from a host declaration
    /// JSON document, supporting both synchronous and asynchronous kind factories.
    pub async fn from_declaration_str_async(
        json: &str,
        registry: &HostRegistry,
    ) -> Result<Self, DeclarationError> {
        load_async(json, registry).await
    }

    /// Asynchronously builds and seals a [`HookEmitter`] from a host declaration
    /// file on disk, supporting both synchronous and asynchronous kind factories.
    pub async fn from_declaration_file_async(
        path: impl AsRef<Path>,
        registry: &HostRegistry,
    ) -> Result<Self, DeclarationError> {
        let text = read_document(path.as_ref())?;
        load_async(&text, registry).await
    }

    /// Asynchronously builds and seals a [`HookEmitter`] from a typed
    /// [`HostDeclaration`], supporting both synchronous and asynchronous kind factories.
    pub async fn from_declaration_async(
        declaration: &HostDeclaration,
        registry: &HostRegistry,
    ) -> Result<Self, DeclarationError> {
        let text = serialize_declaration(declaration)?;
        load_async(&text, registry).await
    }

    /// Returns the immutable resolved declaration when built through a
    /// declaration loader, or `None` when built programmatically.
    pub fn declaration(&self) -> Option<&ResolvedDeclaration> {
        self.resolved_declaration.as_ref()
    }

    /// Returns `true` when this emitter was sealed from a host declaration (§7.7.7).
    pub fn is_sealed(&self) -> bool {
        self.resolved_declaration.is_some()
    }
}

// ---- staged §7.7.6 pipeline --------------------------------------------------

struct PreparedBinding {
    definition: BindingDefinition,
    options: BindingOptions,
    bound_points: Vec<InterceptionPoint>,
}

struct Prepared {
    builder: HookEmitterBuilder,
    bindings: Vec<PreparedBinding>,
    resolved: ResolvedDeclaration,
}

fn validate_str(
    text: &str,
    registry: &HostRegistry,
) -> Result<ResolvedDeclaration, DeclarationError> {
    let prepared = prepare(text, registry)?;
    for (index, binding) in prepared.bindings.iter().enumerate() {
        let registration = &registry.kinds[&binding.definition.kind];
        run_validator(index, &binding.definition, registration)?;
    }
    Ok(prepared.resolved)
}

fn invoke_sync<T>(
    index: usize,
    kind: &str,
    work: impl FnOnce() -> Result<T, ()>,
) -> Result<T, DeclarationError> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(val)) => Ok(val),
        Ok(Err(())) => Err(reject_binding(
            index,
            format!("the {kind} factory rejected the binding"),
        )),
        Err(_) => Err(reject_binding(
            index,
            format!("the {kind} factory panicked"),
        )),
    }
}

async fn invoke_async<T>(
    index: usize,
    kind: &str,
    make_fut: impl FnOnce() -> BoxFuture<'static, Result<T, ()>>,
) -> Result<T, DeclarationError> {
    let fut = match catch_unwind(AssertUnwindSafe(make_fut)) {
        Ok(fut) => fut,
        Err(_) => {
            return Err(reject_binding(
                index,
                format!("the {kind} factory panicked"),
            ));
        }
    };
    match AssertUnwindSafe(fut).catch_unwind().await {
        Ok(Ok(val)) => Ok(val),
        Ok(Err(())) => Err(reject_binding(
            index,
            format!("the {kind} factory rejected the binding"),
        )),
        Err(_) => Err(reject_binding(
            index,
            format!("the {kind} factory panicked"),
        )),
    }
}

fn load_sync(text: &str, registry: &HostRegistry) -> Result<HookEmitter, DeclarationError> {
    let mut prepared = prepare(text, registry)?;
    for (index, binding) in prepared.bindings.iter().enumerate() {
        if registry.kinds[&binding.definition.kind].factory.is_async() {
            return Err(reject_binding(
                index,
                format!(
                    "binding kind {} requires async loading; call from_declaration*_async instead",
                    binding.definition.kind
                ),
            ));
        }
    }
    for (index, binding) in prepared.bindings.into_iter().enumerate() {
        let registration = &registry.kinds[&binding.definition.kind];
        run_validator(index, &binding.definition, registration)?;
        let kind = &binding.definition.kind;
        let handler = match &registration.factory {
            KindFactory::SyncRaw(factory) => {
                invoke_sync(index, kind, || factory(&binding.definition))?
            }
            KindFactory::SyncHook(factory) => {
                let hook = invoke_sync(index, kind, || factory(&binding.definition))?;
                hook.into_handler(&binding.bound_points, kind, index)?
            }
            KindFactory::AsyncRaw(_) | KindFactory::AsyncHook(_) => {
                unreachable!("async kinds rejected before instantiation")
            }
        };
        prepared.builder = if registration.managed {
            prepared.builder.on_managed_boxed_raw_at(
                &binding.bound_points,
                binding.options,
                handler,
            )
        } else {
            prepared
                .builder
                .on_boxed_raw_at(&binding.bound_points, binding.options, handler)
        };
    }
    finalize_emitter(prepared.builder, prepared.resolved, registry)
}

async fn load_async(text: &str, registry: &HostRegistry) -> Result<HookEmitter, DeclarationError> {
    let mut prepared = prepare(text, registry)?;
    for (index, binding) in prepared.bindings.into_iter().enumerate() {
        let registration = &registry.kinds[&binding.definition.kind];
        run_validator(index, &binding.definition, registration)?;
        let kind = &binding.definition.kind;
        let handler = match &registration.factory {
            KindFactory::SyncRaw(factory) => {
                invoke_sync(index, kind, || factory(&binding.definition))?
            }
            KindFactory::AsyncRaw(factory) => {
                invoke_async(index, kind, || factory(binding.definition.clone())).await?
            }
            KindFactory::SyncHook(factory) => {
                let hook = invoke_sync(index, kind, || factory(&binding.definition))?;
                hook.into_handler(&binding.bound_points, kind, index)?
            }
            KindFactory::AsyncHook(factory) => {
                let hook =
                    invoke_async(index, kind, || factory(binding.definition.clone())).await?;
                hook.into_handler(&binding.bound_points, kind, index)?
            }
        };
        prepared.builder = if registration.managed {
            prepared.builder.on_managed_boxed_raw_at(
                &binding.bound_points,
                binding.options,
                handler,
            )
        } else {
            prepared
                .builder
                .on_boxed_raw_at(&binding.bound_points, binding.options, handler)
        };
    }
    finalize_emitter(prepared.builder, prepared.resolved, registry)
}

fn finalize_emitter(
    mut builder: HookEmitterBuilder,
    resolved: ResolvedDeclaration,
    registry: &HostRegistry,
) -> Result<HookEmitter, DeclarationError> {
    if let Some(notifier) = &registry.notifier {
        let notifier = notifier.clone();
        builder = builder.with_on_control_failure(move |notice| notifier(notice));
    }
    if let Some(sink) = &registry.sink {
        let sink = sink.clone();
        builder = builder.with_record_sink(move |record| sink(record));
    }
    builder.build_with_declaration(Some(resolved)).map_err(|_| {
        DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            "failed to construct emitter",
        )
    })
}

fn run_validator(
    index: usize,
    definition: &BindingDefinition,
    registration: &KindRegistration,
) -> Result<(), DeclarationError> {
    let Some(validate) = &registration.validate_config else {
        return Ok(());
    };
    match catch_unwind(AssertUnwindSafe(|| validate(definition))) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(())) => Err(reject_binding(
            index,
            format!("the {} validator rejected the binding", definition.kind),
        )),
        Err(_) => Err(reject_binding(
            index,
            format!("the {} validator panicked", definition.kind),
        )),
    }
}

fn reject_binding(index: usize, detail: String) -> DeclarationError {
    DeclarationError::single(
        DeclarationErrorCode::BindingRejected,
        &format!("/bindings/{index}"),
        detail,
    )
}

// ---- step 1: read file -------------------------------------------------------

#[cfg(unix)]
const fn unix_o_nonblock() -> Option<i32> {
    // Matches Linux uapi asm-generic/fcntl.h (0x800 default across Linux/Android
    // architectures including m68k, with MIPS and SPARC overrides) without adding
    // a libc dependency to core (which would modify Python/TypeScript lockfiles).
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "mips",
            target_arch = "mips32r6",
            target_arch = "mips64",
            target_arch = "mips64r6",
        )
    ))]
    {
        return Some(0x80);
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(target_arch = "sparc", target_arch = "sparc64")
    ))]
    {
        return Some(0x4000);
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        not(any(
            target_arch = "mips",
            target_arch = "mips32r6",
            target_arch = "mips64",
            target_arch = "mips64r6",
            target_arch = "sparc",
            target_arch = "sparc64",
        ))
    ))]
    {
        return Some(0x800);
    }
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly",
    ))]
    {
        return Some(0x4);
    }
    #[cfg(any(target_os = "solaris", target_os = "illumos"))]
    {
        return Some(0x80);
    }
    #[allow(unreachable_code)]
    None
}

fn open_regular_nonblocking(path: &Path) -> std::io::Result<std::fs::File> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    if let Some(flag) = unix_o_nonblock() {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(flag);
    }
    opts.open(path)
}

fn read_document(path: &Path) -> Result<String, DeclarationError> {
    let unreadable =
        |detail: String| DeclarationError::single(DeclarationErrorCode::Unreadable, "", detail);
    // Reject non-regular files (FIFOs, sockets, directories, devices) before open() can block.
    let pre_meta = std::fs::metadata(path)
        .map_err(|e| unreadable(format!("the declaration cannot be read: {:?}", e.kind())))?;
    if !pre_meta.is_file() {
        return Err(unreadable("the declaration is not a regular file".into()));
    }
    if pre_meta.len() > MAX_DECLARATION_BYTES as u64 {
        return Err(unreadable(format!(
            "the declaration exceeds {MAX_DECLARATION_BYTES} bytes"
        )));
    }
    let file = open_regular_nonblocking(path)
        .map_err(|e| unreadable(format!("the declaration cannot be read: {:?}", e.kind())))?;
    // Re-verify the opened descriptor in case the path changed between metadata() and open().
    let meta = file
        .metadata()
        .map_err(|e| unreadable(format!("the declaration cannot be read: {:?}", e.kind())))?;
    if !meta.is_file() {
        return Err(unreadable("the declaration is not a regular file".into()));
    }
    if meta.len() > MAX_DECLARATION_BYTES as u64 {
        return Err(unreadable(format!(
            "the declaration exceeds {MAX_DECLARATION_BYTES} bytes"
        )));
    }
    let mut bytes = Vec::new();
    file.take(MAX_DECLARATION_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| unreadable(format!("the declaration cannot be read: {:?}", e.kind())))?;
    if bytes.len() > MAX_DECLARATION_BYTES {
        return Err(unreadable(format!(
            "the declaration exceeds {MAX_DECLARATION_BYTES} bytes"
        )));
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(unreadable(
            "the declaration starts with a byte order mark".into(),
        ));
    }
    String::from_utf8(bytes).map_err(|_| unreadable("the declaration is not valid UTF-8".into()))
}

// ---- typed HostDeclaration serialization -------------------------------------

fn serialize_declaration(declaration: &HostDeclaration) -> Result<String, DeclarationError> {
    if let Ok(text) = serde_json::to_string(declaration) {
        return Ok(text);
    }
    // Fall back to lenient schema-field emission so typed out-of-range
    // `records.max_buffered` or `BufferedSurface { buffered_output: Some(false) }`
    // reach Step 4 (`invalid_field`) identically to the JSON text path while still
    // refusing real structural serialization faults (`additional` collisions /
    // depth overflow) as `malformed`.
    serde_json::to_string(&LenientHostDeclaration(declaration)).map_err(|_| {
        DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            "not a valid I-JSON document",
        )
    })
}

struct LenientHostDeclaration<'a>(&'a HostDeclaration);
struct LenientConfiguration<'a>(&'a Configuration);
struct LenientRecordsConfig<'a>(&'a RecordsConfig);
struct LenientSurface<'a>(&'a Surface);

fn check_no_collisions<E: serde::ser::Error>(
    additional: &BTreeMap<String, Json>,
    known: &[&str],
) -> Result<(), E> {
    if known.iter().any(|k| additional.contains_key(*k)) {
        return Err(E::custom("additional field collides with contract field"));
    }
    Ok(())
}

impl Serialize for LenientHostDeclaration<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let d = self.0;
        check_no_collisions(
            &d.additional,
            &[
                "configuration",
                "bindings",
                "$schema",
                "spec",
                "id",
                "host",
                "surface",
                "extensions",
            ],
        )?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(cfg) = &d.configuration {
            map.serialize_entry("configuration", &LenientConfiguration(cfg))?;
        }
        map.serialize_entry("bindings", &d.bindings)?;
        if let Some(schema) = &d.schema {
            map.serialize_entry("$schema", schema)?;
        }
        map.serialize_entry("spec", SPEC_VERSION)?;
        if let Some(id) = &d.id {
            map.serialize_entry("id", id)?;
        }
        if let Some(host) = &d.host {
            map.serialize_entry("host", host)?;
        }
        if let Some(surface) = &d.surface {
            map.serialize_entry("surface", &LenientSurface(surface))?;
        }
        if let Some(ext) = &d.extensions {
            map.serialize_entry("extensions", ext)?;
        }
        for (k, v) in &d.additional {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl Serialize for LenientConfiguration<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let c = self.0;
        check_no_collisions(
            &c.additional,
            &[
                "mode",
                "composition",
                "identity_provider",
                "approval",
                "posture",
                "timeouts",
                "records",
                "failure",
            ],
        )?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(v) = &c.mode {
            map.serialize_entry("mode", v)?;
        }
        if let Some(v) = &c.composition {
            map.serialize_entry("composition", v)?;
        }
        if let Some(v) = &c.identity_provider {
            map.serialize_entry("identity_provider", v)?;
        }
        if let Some(v) = &c.approval {
            map.serialize_entry("approval", v)?;
        }
        if let Some(v) = &c.posture {
            map.serialize_entry("posture", v)?;
        }
        if let Some(v) = &c.timeouts {
            map.serialize_entry("timeouts", v)?;
        }
        if let Some(v) = &c.records {
            map.serialize_entry("records", &LenientRecordsConfig(v))?;
        }
        if let Some(v) = &c.failure {
            map.serialize_entry("failure", v)?;
        }
        for (k, v) in &c.additional {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl Serialize for LenientRecordsConfig<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let r = self.0;
        check_no_collisions(&r.additional, &["max_buffered"])?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(v) = &r.max_buffered {
            map.serialize_entry("max_buffered", v)?;
        }
        for (k, v) in &r.additional {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl Serialize for LenientSurface<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Surface::Buffered(s) => {
                // Keep generated prohibited key `exposure_bound` forbidden so a typed
                // BufferedSurface with additional["exposure_bound"] can never silently
                // serialize and load as an UnbufferedSurface.
                check_no_collisions(
                    &s.additional,
                    &[
                        "interception_points",
                        "capabilities",
                        "profiles",
                        "buffered_output",
                        "exposure_bound",
                    ],
                )?;
                let mut map = serializer.serialize_map(None)?;
                if let Some(v) = &s.interception_points {
                    map.serialize_entry("interception_points", v)?;
                }
                if let Some(v) = &s.capabilities {
                    map.serialize_entry("capabilities", v)?;
                }
                if let Some(v) = &s.profiles {
                    map.serialize_entry("profiles", v)?;
                }
                if let Some(v) = &s.buffered_output {
                    map.serialize_entry("buffered_output", v)?;
                }
                for (k, v) in &s.additional {
                    map.serialize_entry(k, v)?;
                }
                map.end()
            }
            Surface::Unbuffered(s) => s.serialize(serializer),
        }
    }
}

// ---- steps 2–8: parse, validate, resolve -------------------------------------

/// Unified effective surface resolved once from the declaration and host
/// surface, then shared across Step 5, Step 6, and `ResolvedDeclaration`.
struct EffectiveSurface {
    points: Vec<InterceptionPoint>,
    point_set: HashSet<InterceptionPoint>,
    capabilities: Vec<Capability>,
    cap_set: HashSet<Capability>,
    profiles: Option<ProfileSupport>,
    buffered_output: bool,
    exposure_bound: Option<String>,
    omitted_surface: bool,
    omitted_points: bool,
    omitted_capabilities: bool,
    inherited_unknown_host_cap: bool,
}

impl EffectiveSurface {
    fn resolve(
        surface_obj: Option<&Object>,
        profiles_obj: Option<&Object>,
        host: &HostSurface,
        host_point_set: &HashSet<InterceptionPoint>,
    ) -> Self {
        let omitted_surface = surface_obj.is_none();
        let omitted_points = surface_obj.is_some_and(|s| !s.contains_key("interception_points"));
        let omitted_capabilities = surface_obj.is_some_and(|s| !s.contains_key("capabilities"));
        let caps_inherited = omitted_surface || omitted_capabilities;

        let point_set: HashSet<InterceptionPoint> = surface_obj
            .and_then(|s| s.get("interception_points"))
            .map(known_point_set)
            .unwrap_or_else(|| host_point_set.clone());
        let points = normalize_points(point_set.iter().copied());

        let inherited_unknown_host_cap =
            caps_inherited && host.capabilities().iter().any(|c| !c.is_known());
        let capabilities: Vec<Capability> = surface_obj
            .and_then(|s| s.get("capabilities"))
            .map(known_capability_list)
            .unwrap_or_else(|| {
                normalize_capabilities(host.capabilities().iter().filter(|c| c.is_known()).cloned())
            });
        let cap_set: HashSet<Capability> = capabilities.iter().cloned().collect();

        let exposure_bound: Option<String> = match surface_obj {
            None => host.exposure_bound().map(str::to_owned),
            Some(s) => s.get("exposure_bound").and_then(|v| String::decode(v).ok()),
        };

        let buffered_output: bool = match surface_obj {
            None => exposure_bound.is_none() && !cap_set.contains(&Capability::IncrementalOutput),
            Some(s) => s
                .get("buffered_output")
                .and_then(|v| bool::decode(v).ok())
                .unwrap_or(true),
        };

        let profiles = match profiles_obj {
            Some(stated) => Some(resolve_profile_support(stated)),
            None => Some(normalize_profile_support(host.profiles())),
        };

        Self {
            points,
            point_set,
            capabilities,
            cap_set,
            profiles,
            buffered_output,
            exposure_bound,
            omitted_surface,
            omitted_points,
            omitted_capabilities,
            inherited_unknown_host_cap,
        }
    }

    fn into_wire_surface(self) -> Surface {
        let points = Some(
            self.points
                .into_iter()
                .map(OpenInterceptionPoint::from)
                .collect(),
        );
        let capabilities = Some(self.capabilities);
        if self.buffered_output {
            Surface::Buffered(Box::new(BufferedSurface {
                interception_points: points,
                capabilities,
                profiles: self.profiles,
                buffered_output: Some(true),
                additional: BTreeMap::new(),
            }))
        } else {
            Surface::Unbuffered(Box::new(UnbufferedSurface {
                interception_points: points,
                capabilities,
                profiles: self.profiles,
                exposure_bound: self
                    .exposure_bound
                    .expect("step 6 guarantees exposure_bound when unbuffered"),
                additional: BTreeMap::new(),
            }))
        }
    }
}

fn prepare(text: &str, registry: &HostRegistry) -> Result<Prepared, DeclarationError> {
    // Step 2: parse & structural bounds.
    let (raw, doc) = parse_document(text)?;

    // Step 3: spec version.
    match doc.get("spec").and_then(|v| String::decode(v).ok()) {
        Some(ref s) if s == SPEC_VERSION => {}
        _ => {
            return Err(DeclarationError::spec_unsupported(format!(
                "must be \"{SPEC_VERSION}\""
            )));
        }
    }

    // Step 4: schema constraints, strict integer spelling, document-wide safe-integer range.
    check_fields(text, &raw, &doc)?;

    // Extract objects that Step 4 already verified to have valid structural types.
    let host = &registry.surface;
    let host_points = host.interception_points();
    let host_point_set: HashSet<InterceptionPoint> = host_points.iter().copied().collect();

    let surface_obj = doc.get("surface").and_then(|v| Object::parse(v).ok());
    let cfg_obj = doc.get("configuration").and_then(|v| Object::parse(v).ok());
    let composition_obj = cfg_obj
        .as_ref()
        .and_then(|c| c.get("composition"))
        .and_then(|v| Object::parse(v).ok());
    let profiles_obj = surface_obj
        .as_ref()
        .and_then(|s| s.get("profiles"))
        .and_then(|v| Object::parse(v).ok());
    let binding_raws: Vec<Box<RawValue>> = doc
        .get("bindings")
        .and_then(|v| serde_json::from_str(v.get()).ok())
        .unwrap_or_default();
    let binding_objs: Vec<Object> = binding_raws
        .iter()
        .filter_map(|b| Object::parse(b).ok())
        .collect();

    let effective_surface = EffectiveSurface::resolve(
        surface_obj.as_ref(),
        profiles_obj.as_ref(),
        host,
        &host_point_set,
    );

    let profile_raw = composition_obj
        .as_ref()
        .and_then(|c| c.get("profile"))
        .and_then(|v| String::decode(v).ok());
    let parsed_profile = profile_raw.as_deref().map(CompositionProfile::from_wire);
    let profile_known = match &parsed_profile {
        None => Some(CompositionProfile::SequentialFirstDeny),
        Some(p) if p.is_known() => Some(p.clone()),
        Some(_) => None,
    };
    let consulted_knob = profile_known.as_ref().and_then(knob_for_profile);

    // Step 5: internal consistency.
    check_consistency(
        &effective_surface,
        profiles_obj.as_ref(),
        composition_obj.as_ref(),
        profile_known.as_ref(),
        consulted_knob,
        &binding_objs,
    )?;

    // Resolve timeouts & failure posture before Step 6 so Step 6 checks filled defaults too.
    let timeouts_obj = cfg_obj
        .as_ref()
        .and_then(|c| c.get("timeouts"))
        .and_then(|v| Object::parse(v).ok());
    let interceptor_timeout_ms = resolve_timeout(
        timeouts_obj.as_ref(),
        "interceptor_ms",
        Some(DEFAULT_INTERCEPTOR_TIMEOUT_MS),
    );
    let approval_timeout_ms = resolve_timeout(
        timeouts_obj.as_ref(),
        "approval_resolver_ms",
        interceptor_timeout_ms,
    );

    let failure_obj = cfg_obj
        .as_ref()
        .and_then(|c| c.get("failure"))
        .and_then(|v| Object::parse(v).ok());
    let default_on_error = resolve_on_error_default(failure_obj.as_ref());

    let posture_obj = cfg_obj
        .as_ref()
        .and_then(|c| c.get("posture"))
        .and_then(|v| Object::parse(v).ok());
    let posture_raw = posture_obj
        .as_ref()
        .and_then(|p| p.get("tool_seam_host_error"))
        .and_then(|v| String::decode(v).ok());

    // Step 6: host surface & capability support (including unknown values with no fallback).
    check_host_support(
        host,
        &host_point_set,
        &effective_surface,
        surface_obj.as_ref(),
        profiles_obj.as_ref(),
        composition_obj.as_ref(),
        profile_raw.as_deref(),
        profile_known.as_ref(),
        consulted_knob,
        posture_raw.as_deref(),
        interceptor_timeout_ms,
        approval_timeout_ms,
        registry.supports_timeouts(),
        &registry.kinds,
        &default_on_error,
        &binding_objs,
        registry.notifier.is_some(),
    )?;

    // Safe to unwrap resolved enums now that Step 6 passed.
    let resolved_profile = profile_known.unwrap_or(CompositionProfile::SequentialFirstDeny);
    let resolved_mode = cfg_obj
        .as_ref()
        .and_then(|c| c.get("mode"))
        .and_then(|v| String::decode(v).ok())
        .map(Mode::from)
        .filter(Mode::is_known)
        .unwrap_or(Mode::Enforce);
    let resolved_posture = posture_raw
        .map(ToolSeamHostError::from)
        .filter(ToolSeamHostError::is_known)
        .unwrap_or(ToolSeamHostError::Continue);
    let resolved_on_approval = if consulted_knob == Some("on_approval") {
        composition_obj
            .as_ref()
            .and_then(|c| c.get("on_approval"))
            .and_then(|v| String::decode(v).ok())
            .map(OnApproval::from)
            .filter(OnApproval::is_known)
            .unwrap_or(OnApproval::Stop)
    } else {
        OnApproval::Stop
    };
    let resolved_conflict = match consulted_knob {
        Some("on_transform_conflict") => composition_obj
            .as_ref()
            .and_then(|c| c.get("on_transform_conflict"))
            .and_then(|v| String::decode(v).ok())
            .map(ConflictResolution::from)
            .filter(ConflictResolution::is_known)
            .unwrap_or(ConflictResolution::Deny),
        Some("on_disagreement") => composition_obj
            .as_ref()
            .and_then(|c| c.get("on_disagreement"))
            .and_then(|v| String::decode(v).ok())
            .map(ConflictResolution::from)
            .filter(ConflictResolution::is_known)
            .unwrap_or(ConflictResolution::Deny),
        _ => ConflictResolution::Deny,
    };

    // Step 7: named references (identity provider, approval resolver, approval redactor).
    let identity_provider_name: Option<String> =
        match cfg_obj.as_ref().and_then(|c| c.get("identity_provider")) {
            None => Some("jcs-sha256".to_owned()),
            Some(raw_val) if raw_val.get() == "null" => None,
            Some(raw_val) => String::decode(raw_val).ok(),
        };

    let approval_obj = cfg_obj
        .as_ref()
        .and_then(|c| c.get("approval"))
        .and_then(|v| Object::parse(v).ok());
    let resolver_name = approval_obj
        .as_ref()
        .and_then(|a| a.get("resolver"))
        .filter(|v| v.get() != "null")
        .and_then(|v| String::decode(v).ok());
    let redactor_name = approval_obj
        .as_ref()
        .and_then(|a| a.get("redactor"))
        .filter(|v| v.get() != "null")
        .and_then(|v| String::decode(v).ok());

    let max_buffered = cfg_obj
        .as_ref()
        .and_then(|c| c.get("records"))
        .and_then(|v| Object::parse(v).ok())
        .and_then(|r| {
            r.get("max_buffered")
                .filter(|v| v.get() != "null")
                .and_then(|v| u64::decode(v).ok())
        });

    let mut builder = HookEmitterBuilder::new()
        .with_enforcement_mode(resolved_mode.clone())
        .with_tool_seam_host_error(resolved_posture.clone())
        .with_composition_profile(resolved_profile.clone())
        .with_on_approval(resolved_on_approval.clone())
        .with_conflict_resolution(resolved_conflict.clone())
        .with_default_timeout_ms(interceptor_timeout_ms)
        .with_approval_timeout_ms(approval_timeout_ms)
        .with_shared_timeout_timer(registry.timer.clone())
        .with_max_buffered_records(max_buffered);

    let mut ref_findings = Vec::new();
    match identity_provider_name.as_deref() {
        None => {
            builder = builder.without_identity_provider();
        }
        Some("jcs-sha256") => {
            builder = builder.with_identity_provider(JcsSha256IdentityProvider);
        }
        Some(custom) => match registry.identity_providers.get(custom) {
            Some(provider) => {
                builder = builder.with_shared_identity_provider(Some(provider.clone()));
            }
            None => ref_findings.push(DeclarationFinding::new(
                "/configuration/identity_provider",
                format!("no identity provider named {custom} is registered"),
            )),
        },
    }
    if let Some(ref name) = resolver_name {
        match registry.approval_resolvers.get(name) {
            Some(resolver) => {
                builder =
                    builder.with_raw_approval_resolver(SharedApprovalResolver(resolver.clone()));
            }
            None => ref_findings.push(DeclarationFinding::new(
                "/configuration/approval/resolver",
                format!("no approval resolver named {name} is registered"),
            )),
        }
    }
    if let Some(ref name) = redactor_name {
        match registry.approval_redactors.get(name) {
            Some(redactor) => {
                let redactor = redactor.clone();
                builder = builder.with_approval_redactor(move |req| redactor(req));
            }
            None => ref_findings.push(DeclarationFinding::new(
                "/configuration/approval/redactor",
                format!("no approval redactor named {name} is registered"),
            )),
        }
    }
    if !ref_findings.is_empty() {
        return Err(DeclarationError::many(
            DeclarationErrorCode::ReferenceUnresolved,
            ref_findings,
        ));
    }

    // Step 8: binding kinds (all checked before any validator or factory runs).
    let mut kind_findings = Vec::new();
    for (index, binding) in binding_objs.iter().enumerate() {
        if let Some(kind) = binding.get("kind").and_then(|v| String::decode(v).ok()) {
            if !registry.kinds.contains_key(&kind) {
                kind_findings.push(DeclarationFinding::new(
                    &format!("/bindings/{index}/kind"),
                    format!("no factory is registered for kind {kind}"),
                ));
            }
        }
    }
    if !kind_findings.is_empty() {
        return Err(DeclarationError::many(
            DeclarationErrorCode::KindUnknown,
            kind_findings,
        ));
    }

    // Build canonical ResolvedDeclaration and prepared binding contexts from the
    // unified EffectiveSurface.
    let resolved_host: Option<Host> = doc
        .get("host")
        .and_then(|v| Object::parse(v).ok())
        .and_then(|h| {
            let name = h.get("name").and_then(|v| String::decode(v).ok())?;
            let version = h.get("version").and_then(|v| String::decode(v).ok());
            Some(Host {
                name,
                version,
                additional: BTreeMap::new(),
            })
        });

    let resolved_id = doc.get("id").and_then(|v| String::decode(v).ok());
    let resolved_extensions = doc
        .get("extensions")
        .and_then(|v| Extensions::decode(v).ok())
        .unwrap_or_else(Extensions::new);

    let ordered_surface_points = effective_surface.points.clone();
    let resolved_surface = effective_surface.into_wire_surface();

    let resolved_composition = CompositionConfig {
        profile: Some(resolved_profile.clone()),
        on_approval: (resolved_profile == CompositionProfile::SequentialFirstDeny)
            .then_some(resolved_on_approval),
        on_transform_conflict: (resolved_profile == CompositionProfile::ParallelStrictest)
            .then_some(resolved_conflict.clone()),
        on_disagreement: (resolved_profile == CompositionProfile::ParallelUnanimous)
            .then_some(resolved_conflict),
        additional: BTreeMap::new(),
    };

    let empty_config = Json::from_raw_str("{}").expect("empty object literal");
    let mut prepared_bindings = Vec::with_capacity(binding_objs.len());
    let mut resolved_bindings = Vec::with_capacity(binding_objs.len());

    for (index, binding) in binding_objs.iter().enumerate() {
        let id = binding
            .get("id")
            .and_then(|v| String::decode(v).ok())
            .expect("step 4 validated binding.id");
        let kind = binding
            .get("kind")
            .and_then(|v| String::decode(v).ok())
            .expect("step 4 validated binding.kind");
        let config = match binding.get("config") {
            Some(raw_cfg) => Json::decode(raw_cfg).expect("step 2 validated config JSON"),
            None => empty_config.clone(),
        };
        let at_points = binding
            .get("at")
            .map(known_point_set)
            .map(normalize_points)
            .unwrap_or_else(|| ordered_surface_points.clone());
        let has_explicit_timeout = binding.contains_key("timeout_ms");
        let binding_timeout_ms = if has_explicit_timeout {
            resolve_timeout(Some(binding), "timeout_ms", interceptor_timeout_ms)
        } else {
            interceptor_timeout_ms
        };
        let explicit_on_error = binding_on_error(binding);
        let binding_resolved_on_error = explicit_on_error
            .clone()
            .unwrap_or_else(|| default_on_error.clone());

        let factory_config = JsonCanonicalizer::canonicalize(&config)
            .and_then(|text| Json::from_raw_str(&text))
            .map_err(|_| {
                DeclarationError::single(
                    DeclarationErrorCode::InvalidField,
                    &format!("/bindings/{index}/config"),
                    "binding config cannot be canonicalized",
                )
            })?;
        let definition = BindingDefinition {
            id: id.clone(),
            kind: kind.clone(),
            config: factory_config,
            at: at_points.clone(),
            timeout_ms: binding_timeout_ms,
            on_error: binding_resolved_on_error.clone(),
            host: resolved_host.clone(),
            spec: SPEC_VERSION.to_owned(),
        };
        let options = BindingOptions {
            name: Some(id.clone()),
            timeout_ms: if has_explicit_timeout {
                Some(binding_timeout_ms)
            } else {
                None
            },
            on_error: Some(binding_resolved_on_error.clone()),
        };
        prepared_bindings.push(PreparedBinding {
            definition,
            options,
            bound_points: at_points.clone(),
        });
        resolved_bindings.push(Binding {
            id: Reference::new(id).expect("step 4 validated Reference"),
            kind,
            config: Some(config),
            at: Some(
                at_points
                    .into_iter()
                    .map(OpenInterceptionPoint::from)
                    .collect(),
            ),
            timeout_ms: Some(
                binding_timeout_ms.map(|ms| BoundedTimeoutMs::new(ms).expect("validated timeout")),
            ),
            on_error: Some(binding_resolved_on_error),
            additional: BTreeMap::new(),
        });
    }

    let resolved_declaration = HostDeclaration {
        configuration: Some(Configuration {
            mode: Some(resolved_mode),
            composition: Some(resolved_composition),
            identity_provider: Some(identity_provider_name),
            approval: Some(ApprovalConfig {
                resolver: Some(resolver_name),
                redactor: Some(redactor_name),
                additional: BTreeMap::new(),
            }),
            posture: Some(PostureConfig {
                tool_seam_host_error: Some(resolved_posture),
                additional: BTreeMap::new(),
            }),
            timeouts: Some(TimeoutsConfig {
                interceptor_ms: Some(
                    interceptor_timeout_ms
                        .map(|ms| BoundedTimeoutMs::new(ms).expect("validated timeout")),
                ),
                approval_resolver_ms: Some(
                    approval_timeout_ms
                        .map(|ms| BoundedTimeoutMs::new(ms).expect("validated timeout")),
                ),
                additional: BTreeMap::new(),
            }),
            records: Some(RecordsConfig {
                max_buffered: Some(max_buffered),
                additional: BTreeMap::new(),
            }),
            failure: Some(FailureConfig {
                on_error: Some(default_on_error),
                additional: BTreeMap::new(),
            }),
            additional: BTreeMap::new(),
        }),
        bindings: resolved_bindings,
        schema: None,
        id: resolved_id,
        host: resolved_host,
        surface: Some(resolved_surface),
        extensions: Some(resolved_extensions),
        additional: BTreeMap::new(),
    };

    let resolved_json = encode(&resolved_declaration).map_err(|_| {
        DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            "cannot serialize resolved declaration",
        )
    })?;
    let canonical = JsonCanonicalizer::canonicalize(&resolved_json).map_err(|_| {
        DeclarationError::single(
            DeclarationErrorCode::InvalidField,
            "",
            "resolved declaration cannot be canonicalized (see spec §7.7.6)",
        )
    })?;

    Ok(Prepared {
        builder,
        bindings: prepared_bindings,
        resolved: ResolvedDeclaration {
            declaration: resolved_declaration,
            json: resolved_json,
            canonical,
        },
    })
}

fn parse_document(text: &str) -> Result<(Box<RawValue>, Object), DeclarationError> {
    if text.len() > MAX_DECLARATION_BYTES {
        return Err(DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            format!(
                "the document is {} bytes; the bound is {MAX_DECLARATION_BYTES}",
                text.len()
            ),
        ));
    }
    let raw: Box<RawValue> = serde_json::from_str(text).map_err(|_| {
        DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            "not a valid I-JSON document",
        )
    })?;
    if let Err(code) = check_json_detailed(raw.get(), MAX_DECLARATION_DEPTH) {
        let detail = match code {
            "duplicate_key" => "the document contains a duplicate object key",
            "max_depth" => "the document exceeds the maximum nesting depth of 32",
            "unicode" => "the document contains an unpaired UTF-16 surrogate",
            _ => "not a valid I-JSON document",
        };
        return Err(DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            detail,
        ));
    }
    let object = Object::parse(&raw).map_err(|_| {
        DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            "the document root is not a JSON object",
        )
    })?;
    // Reject truly non-finite float overflow (e.g. 1e400) at Step 2 as malformed I-JSON.
    // Finite decimal underflow (e.g. 1e-400) passes Step 2 so Step 3 (`spec_unsupported`)
    // preserves cross-SDK precedence before Step 4 enforces the exact binary64 domain.
    visit_numbers(raw.get(), |token| {
        if token.contains(['.', 'e', 'E']) {
            match token.parse::<f64>() {
                Ok(n) if n.is_finite() => Ok(()),
                _ => Err(WireError::new("non-finite JSON number")),
            }
        } else {
            Ok(())
        }
    })
    .map_err(|_| {
        DeclarationError::single(
            DeclarationErrorCode::Malformed,
            "",
            "the document contains a non-finite JSON number",
        )
    })?;
    Ok((raw, object))
}

fn check_fields(text: &str, raw: &RawValue, doc: &Object) -> Result<(), DeclarationError> {
    let mut findings = Vec::new();
    let mut seen_schema = HashSet::new();
    let mut seen_pointers = HashSet::new();
    if let Err(errors) = validate_wire_json(SchemaRoot::HostDeclaration, text) {
        for err in errors {
            let pointer = sanitize_pointer(SchemaRoot::HostDeclaration, &err.pointer);
            if seen_schema.insert((pointer.clone(), err.code)) {
                seen_pointers.insert(pointer.clone());
                findings.push(DeclarationFinding::new_sanitized(
                    pointer,
                    schema_error_detail(err.code),
                ));
            }
        }
    }
    check_strict_integer_tokens(doc, &mut findings, &mut seen_pointers);
    scan_number_domain(raw, DeclNode::Root, "", &mut findings, &mut seen_pointers);
    if findings.is_empty() {
        Ok(())
    } else {
        Err(DeclarationError::many(
            DeclarationErrorCode::InvalidField,
            findings,
        ))
    }
}

fn schema_error_detail(code: &'static str) -> &'static str {
    match code {
        "required" => "is required",
        "type" => "has an invalid type",
        "pattern" => "does not match the required pattern",
        "minimum" => "is below the minimum value",
        "maximum" => "exceeds the maximum value",
        "minLength" => "is shorter than the minimum length",
        "maxLength" => "exceeds the maximum length",
        "minItems" => "has too few items",
        "maxItems" => "has too many items",
        "uniqueItems" => "must not contain duplicate items",
        "not" => "is not permitted here",
        "propertyNames" => "contains an invalid property name",
        "const" => "has an invalid constant value",
        other => other,
    }
}

fn check_strict_integer_tokens(
    doc: &Object,
    findings: &mut Vec<DeclarationFinding>,
    seen_pointers: &mut HashSet<String>,
) {
    if let Some(cfg_raw) = doc.get("configuration") {
        if let Ok(cfg) = Object::parse(cfg_raw) {
            if let Some(timeouts_raw) = cfg.get("timeouts") {
                if let Ok(timeouts) = Object::parse(timeouts_raw) {
                    check_strict_int_member(
                        &timeouts,
                        "interceptor_ms",
                        "/configuration/timeouts/interceptor_ms",
                        findings,
                        seen_pointers,
                    );
                    check_strict_int_member(
                        &timeouts,
                        "approval_resolver_ms",
                        "/configuration/timeouts/approval_resolver_ms",
                        findings,
                        seen_pointers,
                    );
                }
            }
            if let Some(records_raw) = cfg.get("records") {
                if let Ok(records) = Object::parse(records_raw) {
                    check_strict_int_member(
                        &records,
                        "max_buffered",
                        "/configuration/records/max_buffered",
                        findings,
                        seen_pointers,
                    );
                }
            }
        }
    }
    if let Some(bindings_raw) = doc.get("bindings") {
        if let Ok(bindings) = serde_json::from_str::<Vec<Box<RawValue>>>(bindings_raw.get()) {
            for (index, item) in bindings.iter().enumerate() {
                if let Ok(binding) = Object::parse(item) {
                    check_strict_int_member(
                        &binding,
                        "timeout_ms",
                        &format!("/bindings/{index}/timeout_ms"),
                        findings,
                        seen_pointers,
                    );
                }
            }
        }
    }
}

fn check_strict_int_member(
    parent: &Object,
    key: &str,
    pointer: &str,
    findings: &mut Vec<DeclarationFinding>,
    seen_pointers: &mut HashSet<String>,
) {
    if let Some(raw) = parent.get(key) {
        let token = raw.get();
        if matches!(token.as_bytes().first(), Some(b'-' | b'0'..=b'9'))
            && token.contains(['.', 'e', 'E'])
            && seen_pointers.insert(pointer.to_owned())
        {
            findings.push(DeclarationFinding::new_sanitized(
                pointer.to_owned(),
                "integer members must be written without a fraction or exponent (see spec §7.7.3)",
            ));
        }
    }
}

/// Finite container-aware schema state for linear-time document number scanning.
/// Only schema-declared object keys and genuine JSON array indices extend `safe_path`,
/// so caller-controlled object keys (including numeric keys like `"0"` on wrong-type
/// containers) can never enter a [`DeclarationFinding`] pointer.
#[derive(Clone, Copy, Eq, PartialEq)]
enum DeclNode {
    Root,
    Host,
    Configuration,
    Composition,
    Approval,
    Posture,
    Failure,
    Timeouts,
    Records,
    Surface,
    ProfileSupport,
    FirstDenySupport,
    RunAllSupport,
    StrictestSupport,
    UnanimousSupport,
    BindingsArray,
    Binding,
    StringArray,
    Opaque,
}

fn step_decl_object(node: DeclNode, key: &str) -> Option<(&'static str, DeclNode)> {
    match (node, key) {
        (DeclNode::Root, "spec") => Some(("spec", DeclNode::Opaque)),
        (DeclNode::Root, "$schema") => Some(("$schema", DeclNode::Opaque)),
        (DeclNode::Root, "id") => Some(("id", DeclNode::Opaque)),
        (DeclNode::Root, "host") => Some(("host", DeclNode::Host)),
        (DeclNode::Root, "configuration") => Some(("configuration", DeclNode::Configuration)),
        (DeclNode::Root, "surface") => Some(("surface", DeclNode::Surface)),
        (DeclNode::Root, "bindings") => Some(("bindings", DeclNode::BindingsArray)),
        (DeclNode::Root, "extensions") => Some(("extensions", DeclNode::Opaque)),
        (DeclNode::Host, "name") => Some(("name", DeclNode::Opaque)),
        (DeclNode::Host, "version") => Some(("version", DeclNode::Opaque)),
        (DeclNode::Configuration, "mode") => Some(("mode", DeclNode::Opaque)),
        (DeclNode::Configuration, "composition") => Some(("composition", DeclNode::Composition)),
        (DeclNode::Configuration, "identity_provider") => {
            Some(("identity_provider", DeclNode::Opaque))
        }
        (DeclNode::Configuration, "approval") => Some(("approval", DeclNode::Approval)),
        (DeclNode::Configuration, "posture") => Some(("posture", DeclNode::Posture)),
        (DeclNode::Configuration, "failure") => Some(("failure", DeclNode::Failure)),
        (DeclNode::Configuration, "timeouts") => Some(("timeouts", DeclNode::Timeouts)),
        (DeclNode::Configuration, "records") => Some(("records", DeclNode::Records)),
        (DeclNode::Composition, "profile") => Some(("profile", DeclNode::Opaque)),
        (DeclNode::Composition, "on_approval") => Some(("on_approval", DeclNode::Opaque)),
        (DeclNode::Composition, "on_disagreement") => Some(("on_disagreement", DeclNode::Opaque)),
        (DeclNode::Composition, "on_transform_conflict") => {
            Some(("on_transform_conflict", DeclNode::Opaque))
        }
        (DeclNode::Approval, "resolver") => Some(("resolver", DeclNode::Opaque)),
        (DeclNode::Approval, "redactor") => Some(("redactor", DeclNode::Opaque)),
        (DeclNode::Posture, "tool_seam_host_error") => {
            Some(("tool_seam_host_error", DeclNode::Opaque))
        }
        (DeclNode::Failure, "on_error") => Some(("on_error", DeclNode::Opaque)),
        (DeclNode::Timeouts, "interceptor_ms") => Some(("interceptor_ms", DeclNode::Opaque)),
        (DeclNode::Timeouts, "approval_resolver_ms") => {
            Some(("approval_resolver_ms", DeclNode::Opaque))
        }
        (DeclNode::Records, "max_buffered") => Some(("max_buffered", DeclNode::Opaque)),
        (DeclNode::Surface, "interception_points") => {
            Some(("interception_points", DeclNode::StringArray))
        }
        (DeclNode::Surface, "capabilities") => Some(("capabilities", DeclNode::StringArray)),
        (DeclNode::Surface, "profiles") => Some(("profiles", DeclNode::ProfileSupport)),
        (DeclNode::Surface, "buffered_output") => Some(("buffered_output", DeclNode::Opaque)),
        (DeclNode::Surface, "exposure_bound") => Some(("exposure_bound", DeclNode::Opaque)),
        (DeclNode::ProfileSupport, "sequential/first_deny") => {
            Some(("sequential~1first_deny", DeclNode::FirstDenySupport))
        }
        (DeclNode::ProfileSupport, "sequential/run_all") => {
            Some(("sequential~1run_all", DeclNode::RunAllSupport))
        }
        (DeclNode::ProfileSupport, "parallel/strictest") => {
            Some(("parallel~1strictest", DeclNode::StrictestSupport))
        }
        (DeclNode::ProfileSupport, "parallel/unanimous") => {
            Some(("parallel~1unanimous", DeclNode::UnanimousSupport))
        }
        (DeclNode::FirstDenySupport, "on_approval") => Some(("on_approval", DeclNode::StringArray)),
        (DeclNode::StrictestSupport, "on_transform_conflict") => {
            Some(("on_transform_conflict", DeclNode::StringArray))
        }
        (DeclNode::UnanimousSupport, "on_disagreement") => {
            Some(("on_disagreement", DeclNode::StringArray))
        }
        (DeclNode::Binding, "id") => Some(("id", DeclNode::Opaque)),
        (DeclNode::Binding, "kind") => Some(("kind", DeclNode::Opaque)),
        (DeclNode::Binding, "config") => Some(("config", DeclNode::Opaque)),
        (DeclNode::Binding, "at") => Some(("at", DeclNode::StringArray)),
        (DeclNode::Binding, "timeout_ms") => Some(("timeout_ms", DeclNode::Opaque)),
        (DeclNode::Binding, "on_error") => Some(("on_error", DeclNode::Opaque)),
        _ => None,
    }
}

fn scan_opaque_numbers(
    raw_text: &str,
    safe_path: &str,
    findings: &mut Vec<DeclarationFinding>,
    seen_pointers: &mut HashSet<String>,
) {
    if seen_pointers.contains(safe_path) {
        return;
    }
    const INT_MSG: &str = "an integer lies outside ±(2^53 - 1) (see spec §7.7.6)";
    const FLOAT_MSG: &str =
        "a floating-point number underflows the binary64 domain (see spec §7.7.6)";
    if let Err(err) = visit_numbers(raw_text, |token| {
        if !token.contains(['.', 'e', 'E']) {
            parse_strict_safe_int(token)
                .map(|_| ())
                .map_err(|_| WireError::new(INT_MSG))
        } else if !is_finite_json_float(token) {
            Err(WireError::new(FLOAT_MSG))
        } else {
            Ok(())
        }
    }) {
        if seen_pointers.insert(safe_path.to_owned()) {
            findings.push(DeclarationFinding::new_sanitized(
                safe_path.to_owned(),
                err.message(),
            ));
        }
    }
}

struct StreamKey<'de>(std::borrow::Cow<'de, str>);

impl<'de> serde::Deserialize<'de> for StreamKey<'de> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyVisitor;

        impl<'de> serde::de::Visitor<'de> for KeyVisitor {
            type Value = StreamKey<'de>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object key")
            }

            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Self::Value, E> {
                Ok(StreamKey(std::borrow::Cow::Borrowed(v)))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(StreamKey(std::borrow::Cow::Owned(v.to_owned())))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
                Ok(StreamKey(std::borrow::Cow::Owned(v)))
            }
        }

        deserializer.deserialize_str(KeyVisitor)
    }
}

struct ObjectScanVisitor<'a> {
    node: DeclNode,
    safe_path: &'a str,
    findings: &'a mut Vec<DeclarationFinding>,
    seen_pointers: &'a mut HashSet<String>,
}

impl<'de> serde::de::Visitor<'de> for ObjectScanVisitor<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON object")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<StreamKey<'de>>()? {
            let value = map.next_value::<&'de RawValue>()?;
            match step_decl_object(self.node, &key.0) {
                Some((escaped_seg, child_node)) => {
                    let child_path = format!("{}/{escaped_seg}", self.safe_path);
                    scan_number_domain(
                        value,
                        child_node,
                        &child_path,
                        self.findings,
                        self.seen_pointers,
                    );
                }
                None => {
                    scan_opaque_numbers(
                        value.get(),
                        self.safe_path,
                        self.findings,
                        self.seen_pointers,
                    );
                }
            }
        }
        Ok(())
    }
}

struct ArrayScanVisitor<'a> {
    elem_node: DeclNode,
    safe_path: &'a str,
    findings: &'a mut Vec<DeclarationFinding>,
    seen_pointers: &'a mut HashSet<String>,
}

impl<'de> serde::de::Visitor<'de> for ArrayScanVisitor<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON array")
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let mut index = 0usize;
        while let Some(item) = seq.next_element::<&'de RawValue>()? {
            let child_path = format!("{}/{index}", self.safe_path);
            scan_number_domain(
                item,
                self.elem_node,
                &child_path,
                self.findings,
                self.seen_pointers,
            );
            index += 1;
        }
        Ok(())
    }
}

fn scan_number_domain(
    raw: &RawValue,
    node: DeclNode,
    safe_path: &str,
    findings: &mut Vec<DeclarationFinding>,
    seen_pointers: &mut HashSet<String>,
) {
    let text = raw.get();
    if node == DeclNode::Opaque {
        scan_opaque_numbers(text, safe_path, findings, seen_pointers);
        return;
    }
    match text.as_bytes().first() {
        Some(b'{') => {
            if matches!(node, DeclNode::BindingsArray | DeclNode::StringArray) {
                scan_opaque_numbers(text, safe_path, findings, seen_pointers);
                return;
            }
            let mut de = serde_json::Deserializer::from_str(text);
            let _ = serde::Deserializer::deserialize_map(
                &mut de,
                ObjectScanVisitor {
                    node,
                    safe_path,
                    findings,
                    seen_pointers,
                },
            );
        }
        Some(b'[') => {
            let elem_node = match node {
                DeclNode::BindingsArray => DeclNode::Binding,
                DeclNode::StringArray => DeclNode::Opaque,
                _ => {
                    scan_opaque_numbers(text, safe_path, findings, seen_pointers);
                    return;
                }
            };
            let mut de = serde_json::Deserializer::from_str(text);
            let _ = serde::Deserializer::deserialize_seq(
                &mut de,
                ArrayScanVisitor {
                    elem_node,
                    safe_path,
                    findings,
                    seen_pointers,
                },
            );
        }
        Some(b'-' | b'0'..=b'9') => {
            scan_opaque_numbers(text, safe_path, findings, seen_pointers);
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn check_consistency(
    effective: &EffectiveSurface,
    profiles_obj: Option<&Object>,
    composition_obj: Option<&Object>,
    profile_known: Option<&CompositionProfile>,
    consulted_knob: Option<&'static str>,
    bindings: &[Object],
) -> Result<(), DeclarationError> {
    let mut findings = Vec::new();
    let points = &effective.point_set;
    let caps = &effective.cap_set;
    let buffered = effective.buffered_output;
    let omitted_caps = effective.omitted_capabilities;
    let omitted_points = effective.omitted_points;

    let bad_points = |findings: &mut Vec<DeclarationFinding>, detail: String| {
        let msg = if omitted_points {
            format!(
                "the document omits surface.interception_points and inherits the host's interception points; {detail}"
            )
        } else {
            detail
        };
        findings.push(DeclarationFinding::new("/surface/interception_points", msg));
    };
    let bad_caps = |findings: &mut Vec<DeclarationFinding>, detail: &str| {
        let msg = if omitted_caps {
            format!(
                "the document omits surface.capabilities and inherits the host's capabilities; {detail}"
            )
        } else {
            detail.to_owned()
        };
        findings.push(DeclarationFinding::new("/surface/capabilities", msg));
    };

    for point in FLOOR_POINTS {
        if !points.contains(&point) {
            bad_points(
                &mut findings,
                format!("the §3.2 floor requires {}", point.as_str()),
            );
        }
    }
    let has_pre_model = points.contains(&InterceptionPoint::PreModelCall);
    let has_post_model = points.contains(&InterceptionPoint::PostModelCall);
    if has_pre_model != has_post_model {
        bad_points(
            &mut findings,
            "the model points are omitted together or not at all (see spec §3.2)".to_owned(),
        );
    }
    let has_pre_tool = points.contains(&InterceptionPoint::PreToolCall);
    let has_post_tool = points.contains(&InterceptionPoint::PostToolCall);
    if has_pre_tool != has_post_tool {
        bad_points(
            &mut findings,
            "the tool points are omitted together or not at all (see spec §3.2)".to_owned(),
        );
    }
    let model = has_pre_model && has_post_model;
    let tool = has_pre_tool && has_post_tool;

    if caps.contains(&Capability::ModelCalls) != model {
        bad_caps(
            &mut findings,
            "model_calls is listed iff both model points are listed (see spec §3.2)",
        );
    }
    if caps.contains(&Capability::ToolCalls) != tool {
        bad_caps(
            &mut findings,
            "tool_calls is listed iff both tool points are listed (see spec §3.2)",
        );
    }
    if caps.contains(&Capability::IncrementalOutput) {
        if buffered {
            bad_caps(
                &mut findings,
                "incremental_output requires buffered_output: false (see spec §12.1)",
            );
        }
        if !model {
            bad_caps(
                &mut findings,
                "incremental_output is mediated at post_model_call and requires model calls (see spec §7.7.4)",
            );
        }
    }

    // Knob and surface.profiles checks depend on a recognized profile;
    // an unknown profile is refused at Step 6 while profile-independent checks still run.
    if let Some(profile) = profile_known {
        for other in ALL_KNOBS {
            if Some(other) != consulted_knob
                && composition_obj.is_some_and(|c| c.contains_key(other))
            {
                findings.push(DeclarationFinding::new(
                    &format!("/configuration/composition/{other}"),
                    format!(
                        "{} does not consult {other}; the member is refused, not cleared",
                        profile.as_str()
                    ),
                ));
            }
        }
        if let Some(profiles) = profiles_obj {
            match profiles
                .get(profile.as_str())
                .and_then(|v| Object::parse(v).ok())
            {
                None => {
                    findings.push(DeclarationFinding::new(
                        "/configuration/composition/profile",
                        format!("{} is not in surface.profiles", profile.as_str()),
                    ));
                }
                Some(support) => {
                    if let Some(knob) = consulted_knob {
                        let unknown_on_approval =
                            knob == "on_approval" && is_unknown_on_approval(composition_obj);
                        if !unknown_on_approval {
                            let fallback = knob_default(knob);
                            let raw = composition_obj
                                .and_then(|c| c.get(knob))
                                .and_then(|v| String::decode(v).ok());
                            let effective_val = raw
                                .as_deref()
                                .filter(|v| is_defined_knob_value(knob, v))
                                .unwrap_or(fallback);
                            let allowed: Vec<String> = match support.get(knob) {
                                Some(arr_raw) => decode_string_array(arr_raw),
                                None => vec![fallback.to_owned()],
                            };
                            if !allowed.iter().any(|v| v == effective_val) {
                                findings.push(DeclarationFinding::new(
                                    &format!("/configuration/composition/{knob}"),
                                    format!(
                                        "{effective_val} is not in surface.profiles for {}",
                                        profile.as_str()
                                    ),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    let mut seen_ids = HashSet::new();
    for (index, binding) in bindings.iter().enumerate() {
        if let Some(id) = binding.get("id").and_then(|v| String::decode(v).ok()) {
            if !seen_ids.insert(id) {
                findings.push(DeclarationFinding::new(
                    &format!("/bindings/{index}/id"),
                    "binding ids are unique",
                ));
            }
        }
        if let Some(at_raw) = binding.get("at") {
            for point in normalize_points(known_point_set(at_raw)) {
                if !points.contains(&point) {
                    let detail = if effective.omitted_surface || effective.omitted_points {
                        format!(
                            "{} is not in surface.interception_points (inherited from host surface)",
                            point.as_str()
                        )
                    } else {
                        format!("{} is not in surface.interception_points", point.as_str())
                    };
                    findings.push(DeclarationFinding::new(
                        &format!("/bindings/{index}/at"),
                        detail,
                    ));
                }
            }
        }
    }

    if findings.is_empty() {
        Ok(())
    } else {
        Err(DeclarationError::many(
            DeclarationErrorCode::Inconsistent,
            findings,
        ))
    }
}

#[allow(clippy::too_many_arguments)]
fn check_host_support(
    host: &HostSurface,
    host_point_set: &HashSet<InterceptionPoint>,
    effective: &EffectiveSurface,
    surface_obj: Option<&Object>,
    profiles_obj: Option<&Object>,
    composition_obj: Option<&Object>,
    profile_raw: Option<&str>,
    profile_known: Option<&CompositionProfile>,
    consulted_knob: Option<&'static str>,
    posture_raw: Option<&str>,
    interceptor_timeout_ms: Option<u64>,
    approval_timeout_ms: Option<u64>,
    supports_timeouts: bool,
    kinds: &HashMap<String, KindRegistration>,
    default_on_error: &OnError,
    bindings: &[Object],
    has_notifier: bool,
) -> Result<(), DeclarationError> {
    let mut findings = Vec::new();

    // Unknown values with no §4.5 fail-safe fallback.
    if profile_known.is_none() && profile_raw.is_some() {
        findings.push(DeclarationFinding::new(
            "/configuration/composition/profile",
            "the composition profile is not defined by this version (see spec §4.5)",
        ));
    }
    if let Some(surface) = surface_obj {
        if let Some(raw_points) = surface.get("interception_points") {
            flag_unknown_array_values(
                raw_points,
                |s| InterceptionPoint::from_wire(s).is_some(),
                "/surface/interception_points",
                &mut findings,
            );
        }
        if let Some(raw_caps) = surface.get("capabilities") {
            flag_unknown_array_values(
                raw_caps,
                |s| Capability::from_wire(s).is_known(),
                "/surface/capabilities",
                &mut findings,
            );
        }
    }
    if let Some(profiles) = profiles_obj {
        for (key, support_raw) in profiles.iter() {
            let parsed = CompositionProfile::from_wire(key);
            if !parsed.is_known() {
                continue;
            }
            if let Ok(support) = Object::parse(support_raw) {
                if let Some(knob) = knob_for_profile(&parsed) {
                    if let Some(values_raw) = support.get(knob) {
                        let ptr = format!("{}/{knob}", child_pointer("/surface/profiles", key));
                        flag_unknown_array_values(
                            values_raw,
                            |s| is_defined_knob_value(knob, s),
                            &ptr,
                            &mut findings,
                        );
                    }
                }
            }
        }
    }
    if consulted_knob == Some("on_approval") && is_unknown_on_approval(composition_obj) {
        findings.push(DeclarationFinding::new(
            "/configuration/composition/on_approval",
            "the on_approval value is not defined by this version and has no fallback (see spec §4.5)",
        ));
    }
    let posture_parsed = posture_raw.map(ToolSeamHostError::from_wire);
    let posture_is_unknown = posture_parsed.as_ref().is_some_and(|p| !p.is_known());
    if posture_is_unknown {
        findings.push(DeclarationFinding::new(
            "/configuration/posture/tool_seam_host_error",
            "the posture value is not defined by this version (see spec §4.5)",
        ));
    }
    for (index, binding) in bindings.iter().enumerate() {
        if let Some(at_raw) = binding.get("at") {
            flag_unknown_array_values(
                at_raw,
                |s| InterceptionPoint::from_wire(s).is_some(),
                &format!("/bindings/{index}/at"),
                &mut findings,
            );
        }
    }

    // Subset checks against host's runtime surface.
    for &point in &effective.points {
        if !host_point_set.contains(&point) {
            findings.push(DeclarationFinding::new(
                "/surface/interception_points",
                format!("the host does not emit {}", point.as_str()),
            ));
        }
    }
    for cap in &effective.capabilities {
        if !host.capabilities().contains(cap) {
            findings.push(DeclarationFinding::new(
                "/surface/capabilities",
                format!("the host does not have capability {}", cap.as_str()),
            ));
        }
    }
    if effective.inherited_unknown_host_cap {
        findings.push(DeclarationFinding::new(
            "/surface/capabilities",
            "the host surface contains a capability not defined by this version (see spec §4.5)",
        ));
    }

    // Check stated surface.profiles and resolved composition against host.profiles().
    if let Some(profiles) = profiles_obj {
        for (key, support_raw) in profiles.iter() {
            let parsed = CompositionProfile::from_wire(key);
            if !parsed.is_known() {
                continue;
            }
            let Some(host_allowed) = host_profile_knob_values(host.profiles(), &parsed) else {
                findings.push(DeclarationFinding::new(
                    &child_pointer("/surface/profiles", key),
                    format!("the host does not support profile {}", parsed.as_str()),
                ));
                continue;
            };
            if let (Some(knob), Ok(support)) =
                (knob_for_profile(&parsed), Object::parse(support_raw))
            {
                let declared_values: Vec<String> = match support.get(knob) {
                    Some(raw_arr) => decode_string_array(raw_arr)
                        .into_iter()
                        .filter(|v| is_defined_knob_value(knob, v))
                        .collect(),
                    None => vec![knob_default(knob).to_owned()],
                };
                if declared_values
                    .iter()
                    .any(|v| !host_allowed.iter().any(|allowed| allowed == v))
                {
                    findings.push(DeclarationFinding::new(
                        &format!("{}/{knob}", child_pointer("/surface/profiles", key)),
                        format!(
                            "the host does not support every listed {knob} value for {}",
                            parsed.as_str()
                        ),
                    ));
                }
            }
        }
    }
    if let Some(profile) = profile_known {
        match host_profile_knob_values(host.profiles(), profile) {
            None => {
                findings.push(DeclarationFinding::new(
                    "/configuration/composition/profile",
                    format!("the host does not support profile {}", profile.as_str()),
                ));
            }
            Some(host_allowed) => {
                if let Some(knob) = consulted_knob {
                    if !(knob == "on_approval" && is_unknown_on_approval(composition_obj)) {
                        let fallback = knob_default(knob);
                        let raw = composition_obj
                            .and_then(|c| c.get(knob))
                            .and_then(|v| String::decode(v).ok());
                        let effective_val = raw
                            .as_deref()
                            .filter(|v| is_defined_knob_value(knob, v))
                            .unwrap_or(fallback);
                        if !host_allowed.iter().any(|allowed| allowed == effective_val) {
                            findings.push(DeclarationFinding::new(
                                &format!("/configuration/composition/{knob}"),
                                format!(
                                    "the host does not support {knob} value {effective_val} for {}",
                                    profile.as_str()
                                ),
                            ));
                        }
                    }
                }
            }
        }
    }

    // Unbuffered output and exposure bound confirmation (§7.7.4, §12.1a, #341).
    if !effective.buffered_output {
        if !host.capabilities().contains(&Capability::Streaming) {
            let detail = if effective.omitted_surface {
                "the document omits surface; the host must support streaming to resolve unbuffered output"
            } else {
                "the host buffers caller-bound output and cannot declare false"
            };
            findings.push(DeclarationFinding::new("/surface/buffered_output", detail));
        }
        if effective.omitted_surface {
            let valid_bound = match effective.exposure_bound.as_deref() {
                Some(b) => {
                    let len = b.chars().count();
                    (1..=MAX_EXPOSURE_BOUND_CHARS).contains(&len)
                }
                None => false,
            };
            if !valid_bound {
                findings.push(DeclarationFinding::new(
                    "/surface/exposure_bound",
                    format!(
                        "the document omits surface; the host must supply an exposure bound of 1 to {MAX_EXPOSURE_BOUND_CHARS} valid Unicode characters (see spec §7.7.4)"
                    ),
                ));
            }
        } else if !effective
            .exposure_bound
            .as_deref()
            .is_some_and(|b| host.confirms_exposure_bound(b))
        {
            findings.push(DeclarationFinding::new(
                "/surface/exposure_bound",
                "the host does not enforce the declared exposure bound (see spec §12.1a)",
            ));
        }
    }

    // Tool-seam posture (§13.1).
    if !posture_is_unknown {
        let resolved_posture = posture_parsed.unwrap_or(ToolSeamHostError::Continue);
        if !host.tool_seam_host_error().is_known() {
            findings.push(DeclarationFinding::new(
                "/configuration/posture/tool_seam_host_error",
                "the host posture is not defined by this version",
            ));
        } else if resolved_posture != *host.tool_seam_host_error() {
            findings.push(DeclarationFinding::new(
                "/configuration/posture/tool_seam_host_error",
                format!(
                    "the host implements {}",
                    host.tool_seam_host_error().as_str()
                ),
            ));
        }
    }

    // Numeric timeout support (§7.7.6 step 6).
    if !supports_timeouts {
        let detail = "this build cannot bound execution: write null or install a timeout timer / enable tokio-timeout (see spec §7.7.6)";
        if interceptor_timeout_ms.is_some() {
            findings.push(DeclarationFinding::new(
                "/configuration/timeouts/interceptor_ms",
                detail,
            ));
        }
        if approval_timeout_ms.is_some() {
            findings.push(DeclarationFinding::new(
                "/configuration/timeouts/approval_resolver_ms",
                detail,
            ));
        }
        for (index, binding) in bindings.iter().enumerate() {
            if let Some(raw_timeout) = binding.get("timeout_ms") {
                if raw_timeout.get() != "null" {
                    let managed = host.allows_timeouts()
                        && binding
                            .get("kind")
                            .and_then(|v| String::decode(v).ok())
                            .and_then(|k| kinds.get(&k))
                            .is_some_and(|reg| reg.managed);
                    if !managed {
                        findings.push(DeclarationFinding::new(
                            &format!("/bindings/{index}/timeout_ms"),
                            detail,
                        ));
                    }
                }
            }
        }
    }

    // on_error: continue requires a control-failure notifier (§6.3.1).
    if !has_notifier {
        let mut reported_default = false;
        for (index, binding) in bindings.iter().enumerate() {
            let explicit = binding_on_error(binding);
            let effective_err = explicit.as_ref().unwrap_or(default_on_error);
            if *effective_err != OnError::Continue {
                continue;
            }
            if explicit.is_some() {
                findings.push(DeclarationFinding::new(
                    &format!("/bindings/{index}/on_error"),
                    "on_error: continue requires a control failure notifier (see spec §6.3.1)",
                ));
            } else if !reported_default {
                reported_default = true;
                findings.push(DeclarationFinding::new(
                    "/configuration/failure/on_error",
                    "on_error: continue requires a control failure notifier (see spec §6.3.1)",
                ));
            }
        }
    }

    if findings.is_empty() {
        Ok(())
    } else {
        Err(DeclarationError::many(
            DeclarationErrorCode::SurfaceUnsupported,
            findings,
        ))
    }
}

// ---- helpers -----------------------------------------------------------------

fn normalize_on_approval_list(vals: &[OnApproval]) -> Option<Vec<OnApproval>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for v in vals {
        if v.is_known() && seen.insert(v.as_str().to_owned()) {
            out.push(v.clone());
        }
    }
    if out.is_empty() {
        return None;
    }
    out.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    Some(out)
}

fn normalize_conflict_list(vals: &[ConflictResolution]) -> Option<Vec<ConflictResolution>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for v in vals {
        if v.is_known() && seen.insert(v.as_str().to_owned()) {
            out.push(v.clone());
        }
    }
    if out.is_empty() {
        return None;
    }
    out.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    Some(out)
}

fn normalize_profile_support(profiles: &ProfileSupport) -> ProfileSupport {
    let mut out = ProfileSupport::default();
    if let Some(s) = &profiles.sequential_first_deny {
        match &s.on_approval {
            None => {
                out.sequential_first_deny = Some(FirstDenySupport {
                    on_approval: None,
                    additional: BTreeMap::new(),
                });
            }
            Some(vals) => {
                if let Some(norm) = normalize_on_approval_list(vals) {
                    out.sequential_first_deny = Some(FirstDenySupport {
                        on_approval: Some(norm),
                        additional: BTreeMap::new(),
                    });
                }
            }
        }
    }
    if profiles.sequential_run_all.is_some() {
        out.sequential_run_all = Some(RunAllSupport {
            additional: BTreeMap::new(),
        });
    }
    if let Some(s) = &profiles.parallel_strictest {
        match &s.on_transform_conflict {
            None => {
                out.parallel_strictest = Some(StrictestSupport {
                    on_transform_conflict: None,
                    additional: BTreeMap::new(),
                });
            }
            Some(vals) => {
                if let Some(norm) = normalize_conflict_list(vals) {
                    out.parallel_strictest = Some(StrictestSupport {
                        on_transform_conflict: Some(norm),
                        additional: BTreeMap::new(),
                    });
                }
            }
        }
    }
    if let Some(s) = &profiles.parallel_unanimous {
        match &s.on_disagreement {
            None => {
                out.parallel_unanimous = Some(UnanimousSupport {
                    on_disagreement: None,
                    additional: BTreeMap::new(),
                });
            }
            Some(vals) => {
                if let Some(norm) = normalize_conflict_list(vals) {
                    out.parallel_unanimous = Some(UnanimousSupport {
                        on_disagreement: Some(norm),
                        additional: BTreeMap::new(),
                    });
                }
            }
        }
    }
    out
}

fn resolve_profile_support(profiles: &Object) -> ProfileSupport {
    let mut out = ProfileSupport::default();
    if let Some(raw) = profiles.get("sequential/first_deny") {
        let on_approval = Object::parse(raw)
            .ok()
            .and_then(|o| o.get("on_approval").map(decode_string_array))
            .map(|mut list| {
                list.sort();
                list.into_iter().map(OnApproval::from).collect()
            });
        out.sequential_first_deny = Some(FirstDenySupport {
            on_approval,
            additional: BTreeMap::new(),
        });
    }
    if profiles.contains_key("sequential/run_all") {
        out.sequential_run_all = Some(RunAllSupport {
            additional: BTreeMap::new(),
        });
    }
    if let Some(raw) = profiles.get("parallel/strictest") {
        let on_transform_conflict = Object::parse(raw)
            .ok()
            .and_then(|o| o.get("on_transform_conflict").map(decode_string_array))
            .map(|mut list| {
                list.sort();
                list.into_iter().map(ConflictResolution::from).collect()
            });
        out.parallel_strictest = Some(StrictestSupport {
            on_transform_conflict,
            additional: BTreeMap::new(),
        });
    }
    if let Some(raw) = profiles.get("parallel/unanimous") {
        let on_disagreement = Object::parse(raw)
            .ok()
            .and_then(|o| o.get("on_disagreement").map(decode_string_array))
            .map(|mut list| {
                list.sort();
                list.into_iter().map(ConflictResolution::from).collect()
            });
        out.parallel_unanimous = Some(UnanimousSupport {
            on_disagreement,
            additional: BTreeMap::new(),
        });
    }
    out
}

fn host_profile_knob_values(
    profiles: &ProfileSupport,
    profile: &CompositionProfile,
) -> Option<Vec<String>> {
    match profile {
        CompositionProfile::SequentialFirstDeny => {
            let support = profiles.sequential_first_deny.as_ref()?;
            Some(match &support.on_approval {
                Some(vals) => vals
                    .iter()
                    .filter(|v| v.is_known())
                    .map(|v| v.as_str().to_owned())
                    .collect(),
                None => vec![OnApproval::Stop.as_str().to_owned()],
            })
        }
        CompositionProfile::SequentialRunAll => {
            profiles.sequential_run_all.as_ref()?;
            Some(Vec::new())
        }
        CompositionProfile::ParallelStrictest => {
            let support = profiles.parallel_strictest.as_ref()?;
            Some(match &support.on_transform_conflict {
                Some(vals) => vals
                    .iter()
                    .filter(|v| v.is_known())
                    .map(|v| v.as_str().to_owned())
                    .collect(),
                None => vec![ConflictResolution::Deny.as_str().to_owned()],
            })
        }
        CompositionProfile::ParallelUnanimous => {
            let support = profiles.parallel_unanimous.as_ref()?;
            Some(match &support.on_disagreement {
                Some(vals) => vals
                    .iter()
                    .filter(|v| v.is_known())
                    .map(|v| v.as_str().to_owned())
                    .collect(),
                None => vec![ConflictResolution::Deny.as_str().to_owned()],
            })
        }
        CompositionProfile::Other(_) => None,
    }
}

fn knob_for_profile(profile: &CompositionProfile) -> Option<&'static str> {
    match profile {
        CompositionProfile::SequentialFirstDeny => Some("on_approval"),
        CompositionProfile::ParallelStrictest => Some("on_transform_conflict"),
        CompositionProfile::ParallelUnanimous => Some("on_disagreement"),
        CompositionProfile::SequentialRunAll | CompositionProfile::Other(_) => None,
    }
}

fn knob_default(knob: &str) -> &'static str {
    if knob == "on_approval" {
        "stop"
    } else {
        "deny"
    }
}

fn is_defined_knob_value(knob: &str, value: &str) -> bool {
    if knob == "on_approval" {
        OnApproval::from_wire(value).is_known()
    } else {
        ConflictResolution::from_wire(value).is_known()
    }
}

fn is_unknown_on_approval(composition: Option<&Object>) -> bool {
    composition
        .and_then(|c| c.get("on_approval"))
        .and_then(|v| String::decode(v).ok())
        .is_some_and(|raw| !OnApproval::from_wire(&raw).is_known())
}

fn resolve_timeout(parent: Option<&Object>, key: &str, fallback: Option<u64>) -> Option<u64> {
    let Some(obj) = parent else {
        return fallback;
    };
    let Some(raw) = obj.get(key) else {
        return fallback;
    };
    if raw.get() == "null" {
        None
    } else {
        u64::decode(raw).ok()
    }
}

fn resolve_on_error_default(failure: Option<&Object>) -> OnError {
    failure
        .and_then(|f| f.get("on_error"))
        .and_then(|v| String::decode(v).ok())
        .map(OnError::from)
        .filter(OnError::is_known)
        .unwrap_or(OnError::Deny)
}

/// Binding's own `on_error`: `None` when omitted, `OnError::Deny` when unknown (§4.5).
fn binding_on_error(binding: &Object) -> Option<OnError> {
    binding
        .get("on_error")
        .and_then(|v| String::decode(v).ok())
        .map(|raw| {
            let parsed = OnError::from_wire(&raw);
            if parsed.is_known() {
                parsed
            } else {
                OnError::Deny
            }
        })
}

fn decode_string_array(raw: &RawValue) -> Vec<String> {
    serde_json::from_str::<Vec<Box<RawValue>>>(raw.get())
        .unwrap_or_default()
        .iter()
        .filter_map(|item| String::decode(item).ok())
        .collect()
}

fn known_point_set(raw: &RawValue) -> HashSet<InterceptionPoint> {
    decode_string_array(raw)
        .into_iter()
        .filter_map(|s| InterceptionPoint::from_wire(&s))
        .collect()
}

fn known_capability_list(raw: &RawValue) -> Vec<Capability> {
    normalize_capabilities(
        decode_string_array(raw)
            .into_iter()
            .map(Capability::from)
            .filter(Capability::is_known),
    )
}

fn flag_unknown_array_values(
    raw: &RawValue,
    is_known: impl Fn(&str) -> bool,
    pointer: &str,
    findings: &mut Vec<DeclarationFinding>,
) {
    let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(raw.get()) else {
        return;
    };
    for (index, item) in items.iter().enumerate() {
        if let Ok(text) = String::decode(item) {
            if !is_known(&text) {
                findings.push(DeclarationFinding::new(
                    &format!("{pointer}/{index}"),
                    "the value is not defined by this version (see spec §4.5)",
                ));
            }
        }
    }
}

fn child_pointer(parent: &str, segment: &str) -> String {
    let escaped = segment.replace('~', "~0").replace('/', "~1");
    format!("{parent}/{escaped}")
}

fn truncate_chars(text: String, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text;
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
