// Copyright (c) Microsoft. All rights reserved.

//! Typed and raw imperative runtime for the `agent-hooks/0.8` wire contract.
//!
//! Enable the `v08` Cargo feature to use this module. All public contract
//! types, response factories, hook traits, point metadata, and wire validation
//! functions are re-exported flat at `agent_hooks::v08::*`.
//!
//! Direct `serde_json::{from_str, to_string}` calls perform structural codecs
//! (required fields, fixed literals, numeric bounds, duplicate-key rejection,
//! depth caps, and prohibited keys) and do not replace full schema validation
//! (patterns, string lengths, list bounds, RFC 3339 timestamps, and
//! `InterceptionRecord` `allOf` rules) or grant runtime policy authority. Use
//! [`ValidateWire::from_wire_json`], [`ValidateWire::to_wire_json`], or
//! [`ValidateWire::validate_wire`] for full schema-checked JSON interop.
//!
//! An optional field's outer `Option` represents wire presence. A nullable
//! optional field uses `Some(None)` for an explicitly present JSON `null` and
//! `None` for an omitted member.
//!
//! Build a [`HookEmitter`] once and share it across emissions, either
//! programmatically with [`HookEmitter::builder`] or sealed from a Spec 0.8
//! host declaration via [`HostRegistry`] and [`HookEmitter::from_declaration_str`]
//! / [`HookEmitter::from_declaration_file`] / [`HookEmitter::from_declaration`].
//! [`HookEmitter::emit`] and [`HookEmitter::emit_raw`] use the same validation,
//! composition, approval, identity and audit path. Interceptors receive owned
//! snapshots. Numeric emitter-owned deadlines require a custom timeout timer or
//! `tokio-timeout` and a Tokio runtime with time enabled. Without either timer,
//! ordinary imperative bindings default to no emitter deadline and the host
//! must bound its own I/O. Managed raw bindings receive the resolved deadline
//! and own cancellation and cleanup.
//!
//! ```
//! use agent_hooks::v08::*;
//! let emitter = HookEmitter::builder()
//!     .on_input(BindingOptions::default(), |_request| async { InputHookResponse::allow() })
//!     .build().unwrap();
//! ```

mod approval;
mod builder;
mod canonical;
mod composition;
mod declaration;
mod emitter;
mod generated;
mod record;
mod verdict;
mod wire;

pub use approval::RawApprovalResolver;
pub use builder::{
    BindingOptions, ControlFailureNotice, HookEmitterBuilder, HookRequest, RawHookCall,
    RawHookOutcome,
};
pub use canonical::{
    compute_context_identity, IdentityProvider, JcsSha256IdentityProvider, JsonCanonicalizer,
};
pub use declaration::{
    BindingDefinition, DeclarationError, DeclarationFinding, HostRegistry, HostSurface,
    RawInterceptor, RegistryError, ResolvedDeclaration, TypedHook, MAX_DECLARATION_BYTES,
    MAX_DECLARATION_DEPTH,
};
pub use emitter::{EmitResult, HookEmitter, RawEmitResult, INVALID_ENVELOPE_POINT};
pub use generated::Mode as EnforcementMode;
pub use generated::*;
pub use verdict::HookVerdict;
pub use wire::{
    check_raw_safe_integers, is_valid_rfc3339_datetime, parse_strict_safe_int, Json,
    PayloadTimestamp, WireError, MAX_JSON_DEPTH, MAX_SAFE_INTEGER,
};
