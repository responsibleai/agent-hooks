// Copyright (c) Microsoft. All rights reserved.

//! agent-hooks: framework-neutral agent control contract.
//!
//! This crate is the **canonical implementation** of
//! [AGENT-HOOKS-0.1](../../../spec/0.1/AGENT-HOOKS-0.1.md). The Python,
//! TypeScript, and Go SDKs bind to it via FFI so that
//! `canonical_json`, `context_identity`, transform application, verdict
//! validation, and verdict combination have exactly one implementation.
//!
//! The FFI surface (`agent-hooks-ffi` crate, plus PyO3/napi bindings in
//! each language SDK) is JSON-string in / JSON-string out over the
//! functions in [`ffi_surface`], because [`AgentContext`] and [`Verdict`]
//! are already wire-shaped JSON.
//!
//! For Rust-native hosts this crate is also a full host SDK:
//! [`InterceptionEmitter`], [`AgentContextBuilder`], and (behind the
//! `ctk` feature) the CTK runner and [`ctk::ReferenceHarness`]. The
//! other languages implement the same per-language pieces over the FFI.
//!
//! A host can also load its configuration, declared surface and
//! interceptor bindings from a host declaration document (spec §7.7):
//! [`HostDeclaration`] validates it, [`HostRegistry`] holds what the
//! host's code can honour, and [`InterceptionEmitter::from_declaration`]
//! (or the path, JSON and value forms) builds the emitter. The
//! document is a versioned contract of its own ([`DECLARATION_VERSION`],
//! [`SUPPORTED_DECLARATION_VERSIONS`]), independent of the wire version ([`SpecVersion`]).
//!
//! # Trust model
//!
//! agent-hooks is a **cooperative contract, not a security boundary**:
//! the host framework is fully trusted (every §6 obligation is a MUST
//! on the host, and nothing detects a host that ignores it),
//! interceptors run in-process with full data access, and no
//! complete-mediation claim is made. Conformance is not a security
//! certification. See
//! [SECURITY.md](https://github.com/responsibleai/agent-hooks/blob/main/SECURITY.md)
//! and [spec §1.4](https://github.com/responsibleai/agent-hooks/blob/main/spec/0.1/AGENT-HOOKS-0.1.md#14-trust-model-and-non-goals).
//!
//! # Decision runtimes behind an interceptor
//!
//! A policy engine (or any decision runtime) that sits *behind* an
//! interceptor is neither a host nor the interceptor itself, and its
//! internal failures need a reason namespace:
//!
//! - `host_error:*` is reserved for **host-synthesized** verdicts (§11),
//!   and `host_warning:*` for host-synthesized warnings (§6.3). An
//!   interceptor — including one that wraps an engine — MUST NOT emit
//!   either; the §5 gate rejects such verdicts as `verdict_invalid`.
//! - An engine therefore reports its own failures under its own
//!   namespace (the convention consumers use is `runtime_error:*`),
//!   returned as an ordinary fail-closed `deny` verdict:
//!   `{"decision": "deny", "reason": "runtime_error:<code>"}`.
//! - Engine failures are the interceptor's to convert. Only if the
//!   interceptor itself raises or times out does the *host* synthesize
//!   `host_error:interceptor_failed` / `host_error:interceptor_timeout`
//!   (§6.3) — at which point the engine's detail is gone, so convert,
//!   don't panic.

#![warn(clippy::all)]

mod builder;
mod canonical;
pub mod composition;
#[cfg(feature = "unstable-draft-contracts")]
pub mod contracts;
pub mod declaration;
mod emitter;
mod enforce;
mod jcs;
mod path;
mod response;
mod types;
mod verdict;

#[cfg(feature = "ctk")]
pub mod ctk;

pub mod ctk_engine;
pub mod ffi_surface;

pub use builder::AgentContextBuilder;
pub use canonical::{canonical_json, context_identity, MAX_SAFE_INTEGER};
pub use composition::{
    aggregate_strictest, severity, Aggregate, CompositionConfig, CompositionProfile, OnApproval,
    SynthesisPolicy,
};
pub use declaration::{
    BindingOptions, DeclarationBuilder, DeclarationError, DeclarationErrorClass, HostDeclaration,
    HostRegistry, HostSurface, KindResolver, ManagedKindResolver, ResolvedDeclaration,
};
pub use emitter::{
    HostFailure, IdentityProvider, InterceptionBlocked, InterceptionEmitter, RegistrationError,
    RegistrationOptions,
};
pub use enforce::{apply_transform_to_ctx, finalize, validate_transform, FinalizeMeta};
pub use path::{apply as apply_transform_path, parse as parse_transform_path, resolve, Segment};
pub use response::{InterceptorResponse, RESPONSE_METADATA_MAX_BYTES};
pub use types::{
    AgentContext, ApprovalOutcome, ApprovalRequest, ApprovalResolution, ApprovalResolver,
    ControlFailureNotice, ControlFailureNotifier, Decision, EnforcementMode, Evidence, HostError,
    HostWarning, InterceptionPoint, InterceptionRecord, Interceptor, ManagedInterceptor,
    ManagedInterceptorOutcome, OnError, SpecVersion, Transform, Verdict, VerdictSummary, Warning,
    DECLARATION_1_0, DECLARATION_VERSION, EVIDENCE_MAX_BYTES, JCS_SHA256, SPEC_VERSION_0_1,
    SPEC_VERSION_DRAFT, SUPPORTED_DECLARATION_VERSIONS, SUPPORTED_SPEC_VERSIONS,
};
pub use verdict::from_wire as verdict_from_wire;
