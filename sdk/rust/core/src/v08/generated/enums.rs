// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.

use super::super::wire::{json_serde, Wire, WireError, WireResult};
use serde::Serializer;
use serde_json::value::RawValue;
use std::fmt;

/// The conformance capability vocabulary (§13.1, conformance/0.8/schema/generated/vectors.schema.json)
/// less buffered_output, which is the boolean surface member, plus
/// host_declaration.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Capability {
    ModelCalls,
    ToolCalls,
    ParallelToolCalls,
    Streaming,
    MultiTurn,
    Int64Json,
    BigintJson,
    IncrementalOutput,
    HostDeclaration,
    /// An unrecognized wire value.
    Other(String),
}

impl Capability {
    pub fn as_str(&self) -> &str {
        match self {
            Self::ModelCalls => "model_calls",
            Self::ToolCalls => "tool_calls",
            Self::ParallelToolCalls => "parallel_tool_calls",
            Self::Streaming => "streaming",
            Self::MultiTurn => "multi_turn",
            Self::Int64Json => "int64_json",
            Self::BigintJson => "bigint_json",
            Self::IncrementalOutput => "incremental_output",
            Self::HostDeclaration => "host_declaration",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "model_calls" => Self::ModelCalls,
            "tool_calls" => Self::ToolCalls,
            "parallel_tool_calls" => Self::ParallelToolCalls,
            "streaming" => Self::Streaming,
            "multi_turn" => Self::MultiTurn,
            "int64_json" => Self::Int64Json,
            "bigint_json" => Self::BigintJson,
            "incremental_output" => Self::IncrementalOutput,
            "host_declaration" => Self::HostDeclaration,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for Capability {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for Capability {
    fn from(value: String) -> Self {
        match value.as_str() {
            "model_calls" => Self::ModelCalls,
            "tool_calls" => Self::ToolCalls,
            "parallel_tool_calls" => Self::ParallelToolCalls,
            "streaming" => Self::Streaming,
            "multi_turn" => Self::MultiTurn,
            "int64_json" => Self::Int64Json,
            "bigint_json" => Self::BigintJson,
            "incremental_output" => Self::IncrementalOutput,
            "host_declaration" => Self::HostDeclaration,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for Capability {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(Capability);

/// Composition profiles (§7.1), in §7.2 table order.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum CompositionProfile {
    SequentialFirstDeny,
    SequentialRunAll,
    ParallelStrictest,
    ParallelUnanimous,
    /// An unrecognized wire value.
    Other(String),
}

impl CompositionProfile {
    pub fn as_str(&self) -> &str {
        match self {
            Self::SequentialFirstDeny => "sequential/first_deny",
            Self::SequentialRunAll => "sequential/run_all",
            Self::ParallelStrictest => "parallel/strictest",
            Self::ParallelUnanimous => "parallel/unanimous",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "sequential/first_deny" => Self::SequentialFirstDeny,
            "sequential/run_all" => Self::SequentialRunAll,
            "parallel/strictest" => Self::ParallelStrictest,
            "parallel/unanimous" => Self::ParallelUnanimous,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for CompositionProfile {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for CompositionProfile {
    fn from(value: String) -> Self {
        match value.as_str() {
            "sequential/first_deny" => Self::SequentialFirstDeny,
            "sequential/run_all" => Self::SequentialRunAll,
            "parallel/strictest" => Self::ParallelStrictest,
            "parallel/unanimous" => Self::ParallelUnanimous,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for CompositionProfile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for CompositionProfile {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(CompositionProfile);

/// Values of the on_disagreement and on_transform_conflict knobs (§7.2).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ConflictResolution {
    Deny,
    Approval,
    /// An unrecognized wire value.
    Other(String),
}

impl ConflictResolution {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Deny => "deny",
            Self::Approval => "approval",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "deny" => Self::Deny,
            "approval" => Self::Approval,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for ConflictResolution {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for ConflictResolution {
    fn from(value: String) -> Self {
        match value.as_str() {
            "deny" => Self::Deny,
            "approval" => Self::Approval,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for ConflictResolution {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for ConflictResolution {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(ConflictResolution);

/// The three decisions (§5).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Decision {
    Allow,
    Deny,
    Transform,
    /// An unrecognized wire value.
    Other(String),
}

impl Decision {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::Transform => "transform",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "allow" => Self::Allow,
            "deny" => Self::Deny,
            "transform" => Self::Transform,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for Decision {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for Decision {
    fn from(value: String) -> Self {
        match value.as_str() {
            "allow" => Self::Allow,
            "deny" => Self::Deny,
            "transform" => Self::Transform,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for Decision {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for Decision {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(Decision);

/// The declaration_error classes a loader reports when it refuses a host
/// declaration document (§7.7.6). Unknown members are ignored, never refused
/// (§4.5), so no class names them. A refusal is a construction error,
/// never a verdict: no emitter exists yet, so there is no record or §11 reason
/// to carry it. Members are listed in pipeline order; a loader reports exactly
/// one class per document, the first step that fails.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DeclarationErrorCode {
    /// Step 1. The path is not a regular file, exceeds 1 MiB, is not strict UTF-8,
    /// starts with a byte-order mark, or an I/O error occurred.
    Unreadable,
    /// Step 2. The text is not one JSON object, holds a duplicate key, nests
    /// deeper than 32 levels, exceeds 1 MiB, or (value path) carries a non-finite
    /// number.
    Malformed,
    /// Step 3. spec is missing, names no specification version the loader
    /// supports, or is a malformed value. The error names the supported set.
    SpecUnsupported,
    /// Retained in the code set. The draft loading pipeline (§7.7.6) does not
    /// produce it: an unknown member is ignored (§4.5), not refused.
    UnknownField,
    /// Step 4. A known member has the wrong type, a pattern or range violation, or breaks a required-iff rule; or an integer
    /// token anywhere in the document, config values included, lies outside the
    /// I-JSON safe range (magnitude above 2^53 - 1), so the resolved form could
    /// not canonicalise.
    InvalidField,
    /// Step 5. An internal consistency rule failed: the §3.2 floor, the omission
    /// pairs, a knob the profile does not consult, a composition outside the
    /// declared surface, incremental_output without buffered_output: false or
    /// model_calls, a binding at a point outside the surface, or a duplicate
    /// binding id.
    Inconsistent,
    /// Step 6. The surface or configuration names a point, capability, profile,
    /// knob value, posture, unbuffered output or numeric timeout the host's code
    /// cannot honour, including a value this version does not define where §4.5
    /// gives it no fail-safe fallback.
    SurfaceUnsupported,
    /// Step 7. The identity provider, approval resolver or approval redactor the
    /// document names is not registered.
    ReferenceUnresolved,
    /// Step 8. A binding names a kind with no registered resolver.
    KindUnknown,
    /// Step 9. A kind resolver returned an error, raised, panicked, or returned
    /// something that is not an interceptor.
    BindingRejected,
}

impl DeclarationErrorCode {
    pub const ALL: &'static [Self] = &[
        Self::Unreadable,
        Self::Malformed,
        Self::SpecUnsupported,
        Self::UnknownField,
        Self::InvalidField,
        Self::Inconsistent,
        Self::SurfaceUnsupported,
        Self::ReferenceUnresolved,
        Self::KindUnknown,
        Self::BindingRejected,
    ];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Unreadable => "declaration_error:unreadable",
            Self::Malformed => "declaration_error:malformed",
            Self::SpecUnsupported => "declaration_error:spec_unsupported",
            Self::UnknownField => "declaration_error:unknown_field",
            Self::InvalidField => "declaration_error:invalid_field",
            Self::Inconsistent => "declaration_error:inconsistent",
            Self::SurfaceUnsupported => "declaration_error:surface_unsupported",
            Self::ReferenceUnresolved => "declaration_error:reference_unresolved",
            Self::KindUnknown => "declaration_error:kind_unknown",
            Self::BindingRejected => "declaration_error:binding_rejected",
        }
    }

    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "declaration_error:unreadable" => Some(Self::Unreadable),
            "declaration_error:malformed" => Some(Self::Malformed),
            "declaration_error:spec_unsupported" => Some(Self::SpecUnsupported),
            "declaration_error:unknown_field" => Some(Self::UnknownField),
            "declaration_error:invalid_field" => Some(Self::InvalidField),
            "declaration_error:inconsistent" => Some(Self::Inconsistent),
            "declaration_error:surface_unsupported" => Some(Self::SurfaceUnsupported),
            "declaration_error:reference_unresolved" => Some(Self::ReferenceUnresolved),
            "declaration_error:kind_unknown" => Some(Self::KindUnknown),
            "declaration_error:binding_rejected" => Some(Self::BindingRejected),
            _ => None,
        }
    }
}

impl TryFrom<&str> for DeclarationErrorCode {
    type Error = WireError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_wire(value).ok_or(WireError("unknown contract enum value"))
    }
}

impl fmt::Display for DeclarationErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for DeclarationErrorCode {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_wire(&String::decode(raw)?).ok_or(WireError("unknown contract enum value"))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(DeclarationErrorCode);

/// Reserved host_error reasons (§11). A host MUST use these values, and only
/// these, when it synthesizes a deny per §6.3, §5.2, §7.5, §9 or §10.3.
/// Interceptors MUST NOT emit a reason with the host_error: prefix.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum HostErrorReason {
    /// The host could not construct a schema-valid request, or the jcs-sha256
    /// identity provider rejected its value domain (§10.2).
    ContextInvalid,
    /// An interceptor raised or returned a non-JSON value.
    InterceptorFailed,
    /// An interceptor exceeded the host timeout.
    InterceptorTimeout,
    /// An interceptor returned a value that fails the matching hook response
    /// schema (§5).
    VerdictInvalid,
    /// A validated whole-member replacement could not be applied (§5.1.2.4).
    TransformInvalid,
    /// Two or more transforms against the same snapshot in a parallel profile
    /// (§7.5).
    TransformConflict,
    /// Non-unanimous outcome under parallel/unanimous (§7.5).
    CompositionDisagreement,
    /// The approval resolver raised or timed out.
    ApprovalResolverFailed,
    /// The approval resolver returned outcome: unresolved.
    ApprovalUnresolved,
    /// The resolution's context_identity violated the echo rule (§9).
    ApprovalIdentityMismatch,
    /// The host adapter cannot emit this interception point.
    AdapterUnsupported,
    /// An enforce-mode emission with zero registered interceptors (§7).
    NoInterceptor,
    /// The host cannot satisfy §12 for a streaming response.
    StreamingUnsupported,
}

impl HostErrorReason {
    pub const ALL: &'static [Self] = &[
        Self::ContextInvalid,
        Self::InterceptorFailed,
        Self::InterceptorTimeout,
        Self::VerdictInvalid,
        Self::TransformInvalid,
        Self::TransformConflict,
        Self::CompositionDisagreement,
        Self::ApprovalResolverFailed,
        Self::ApprovalUnresolved,
        Self::ApprovalIdentityMismatch,
        Self::AdapterUnsupported,
        Self::NoInterceptor,
        Self::StreamingUnsupported,
    ];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::ContextInvalid => "host_error:context_invalid",
            Self::InterceptorFailed => "host_error:interceptor_failed",
            Self::InterceptorTimeout => "host_error:interceptor_timeout",
            Self::VerdictInvalid => "host_error:verdict_invalid",
            Self::TransformInvalid => "host_error:transform_invalid",
            Self::TransformConflict => "host_error:transform_conflict",
            Self::CompositionDisagreement => "host_error:composition_disagreement",
            Self::ApprovalResolverFailed => "host_error:approval_resolver_failed",
            Self::ApprovalUnresolved => "host_error:approval_unresolved",
            Self::ApprovalIdentityMismatch => "host_error:approval_identity_mismatch",
            Self::AdapterUnsupported => "host_error:adapter_unsupported",
            Self::NoInterceptor => "host_error:no_interceptor",
            Self::StreamingUnsupported => "host_error:streaming_unsupported",
        }
    }

    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "host_error:context_invalid" => Some(Self::ContextInvalid),
            "host_error:interceptor_failed" => Some(Self::InterceptorFailed),
            "host_error:interceptor_timeout" => Some(Self::InterceptorTimeout),
            "host_error:verdict_invalid" => Some(Self::VerdictInvalid),
            "host_error:transform_invalid" => Some(Self::TransformInvalid),
            "host_error:transform_conflict" => Some(Self::TransformConflict),
            "host_error:composition_disagreement" => Some(Self::CompositionDisagreement),
            "host_error:approval_resolver_failed" => Some(Self::ApprovalResolverFailed),
            "host_error:approval_unresolved" => Some(Self::ApprovalUnresolved),
            "host_error:approval_identity_mismatch" => Some(Self::ApprovalIdentityMismatch),
            "host_error:adapter_unsupported" => Some(Self::AdapterUnsupported),
            "host_error:no_interceptor" => Some(Self::NoInterceptor),
            "host_error:streaming_unsupported" => Some(Self::StreamingUnsupported),
            _ => None,
        }
    }
}

impl TryFrom<&str> for HostErrorReason {
    type Error = WireError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_wire(value).ok_or(WireError("unknown contract enum value"))
    }
}

impl fmt::Display for HostErrorReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for HostErrorReason {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_wire(&String::decode(raw)?).ok_or(WireError("unknown contract enum value"))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(HostErrorReason);

/// Reserved host_warning reasons (§11.1), placed on the allow a host
/// substitutes under on_error: continue (§6.3.1). Interceptors MUST NOT emit a
/// warning reason with the host_warning: prefix; a host treats such a verdict
/// as host_error:verdict_invalid (§5).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum HostWarningReason {
    /// A registration whose on_error is continue failed (raised, timed out or
    /// returned an invalid verdict); the host substituted an allow in its slot and
    /// continued (§6.3.1). The message names the binding and the host_error
    /// reason.
    ControlFailed,
}

impl HostWarningReason {
    pub const ALL: &'static [Self] = &[Self::ControlFailed];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::ControlFailed => "host_warning:control_failed",
        }
    }

    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "host_warning:control_failed" => Some(Self::ControlFailed),
            _ => None,
        }
    }
}

impl TryFrom<&str> for HostWarningReason {
    type Error = WireError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_wire(value).ok_or(WireError("unknown contract enum value"))
    }
}

impl fmt::Display for HostWarningReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for HostWarningReason {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_wire(&String::decode(raw)?).ok_or(WireError("unknown contract enum value"))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(HostWarningReason);

/// Who produced an input (§4.2).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum InputRole {
    User,
    System,
    External,
    /// An unrecognized wire value.
    Other(String),
}

impl InputRole {
    pub fn as_str(&self) -> &str {
        match self {
            Self::User => "user",
            Self::System => "system",
            Self::External => "external",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "user" => Self::User,
            "system" => Self::System,
            "external" => Self::External,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for InputRole {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for InputRole {
    fn from(value: String) -> Self {
        match value.as_str() {
            "user" => Self::User,
            "system" => Self::System,
            "external" => Self::External,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for InputRole {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for InputRole {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(InputRole);

/// The agent lifecycle interception points this version defines (AGENT-HOOKS-0.1 §3).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum InterceptionPoint {
    AgentStartup,
    Input,
    PreModelCall,
    PostModelCall,
    PreToolCall,
    PostToolCall,
    Output,
    AgentShutdown,
}

impl InterceptionPoint {
    pub const ALL: &'static [Self] = &[
        Self::AgentStartup,
        Self::Input,
        Self::PreModelCall,
        Self::PostModelCall,
        Self::PreToolCall,
        Self::PostToolCall,
        Self::Output,
        Self::AgentShutdown,
    ];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::AgentStartup => "agent_startup",
            Self::Input => "input",
            Self::PreModelCall => "pre_model_call",
            Self::PostModelCall => "post_model_call",
            Self::PreToolCall => "pre_tool_call",
            Self::PostToolCall => "post_tool_call",
            Self::Output => "output",
            Self::AgentShutdown => "agent_shutdown",
        }
    }

    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "agent_startup" => Some(Self::AgentStartup),
            "input" => Some(Self::Input),
            "pre_model_call" => Some(Self::PreModelCall),
            "post_model_call" => Some(Self::PostModelCall),
            "pre_tool_call" => Some(Self::PreToolCall),
            "post_tool_call" => Some(Self::PostToolCall),
            "output" => Some(Self::Output),
            "agent_shutdown" => Some(Self::AgentShutdown),
            _ => None,
        }
    }
}

impl TryFrom<&str> for InterceptionPoint {
    type Error = WireError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_wire(value).ok_or(WireError("unknown contract enum value"))
    }
}

impl fmt::Display for InterceptionPoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for InterceptionPoint {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_wire(&String::decode(raw)?).ok_or(WireError("unknown contract enum value"))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(InterceptionPoint);

/// Enforcement modes (§8).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Mode {
    Enforce,
    EvaluateOnly,
    /// An unrecognized wire value.
    Other(String),
}

impl Mode {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Enforce => "enforce",
            Self::EvaluateOnly => "evaluate_only",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "enforce" => Self::Enforce,
            "evaluate_only" => Self::EvaluateOnly,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for Mode {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for Mode {
    fn from(value: String) -> Self {
        match value.as_str() {
            "enforce" => Self::Enforce,
            "evaluate_only" => Self::EvaluateOnly,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for Mode {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(Mode);

/// Values of the on_approval knob (§7.2).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum OnApproval {
    Stop,
    Resume,
    /// An unrecognized wire value.
    Other(String),
}

impl OnApproval {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Stop => "stop",
            Self::Resume => "resume",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "stop" => Self::Stop,
            "resume" => Self::Resume,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for OnApproval {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for OnApproval {
    fn from(value: String) -> Self {
        match value.as_str() {
            "stop" => Self::Stop,
            "resume" => Self::Resume,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for OnApproval {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for OnApproval {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(OnApproval);

/// The failure posture (§6.3.1).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum OnError {
    Deny,
    Continue,
    /// An unrecognized wire value.
    Other(String),
}

impl OnError {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Deny => "deny",
            Self::Continue => "continue",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "deny" => Self::Deny,
            "continue" => Self::Continue,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for OnError {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for OnError {
    fn from(value: String) -> Self {
        match value.as_str() {
            "deny" => Self::Deny,
            "continue" => Self::Continue,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for OnError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for OnError {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(OnError);

/// An interception point in a value position (§4.5): any string validates.
/// Request and record discriminators use the closed InterceptionPoint.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum OpenInterceptionPoint {
    AgentStartup,
    Input,
    PreModelCall,
    PostModelCall,
    PreToolCall,
    PostToolCall,
    Output,
    AgentShutdown,
    /// An unrecognized wire value.
    Other(String),
}

impl OpenInterceptionPoint {
    pub fn as_str(&self) -> &str {
        match self {
            Self::AgentStartup => "agent_startup",
            Self::Input => "input",
            Self::PreModelCall => "pre_model_call",
            Self::PostModelCall => "post_model_call",
            Self::PreToolCall => "pre_tool_call",
            Self::PostToolCall => "post_tool_call",
            Self::Output => "output",
            Self::AgentShutdown => "agent_shutdown",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "agent_startup" => Self::AgentStartup,
            "input" => Self::Input,
            "pre_model_call" => Self::PreModelCall,
            "post_model_call" => Self::PostModelCall,
            "pre_tool_call" => Self::PreToolCall,
            "post_tool_call" => Self::PostToolCall,
            "output" => Self::Output,
            "agent_shutdown" => Self::AgentShutdown,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }

    pub fn as_known(&self) -> Option<InterceptionPoint> {
        match self {
            Self::AgentStartup => Some(InterceptionPoint::AgentStartup),
            Self::Input => Some(InterceptionPoint::Input),
            Self::PreModelCall => Some(InterceptionPoint::PreModelCall),
            Self::PostModelCall => Some(InterceptionPoint::PostModelCall),
            Self::PreToolCall => Some(InterceptionPoint::PreToolCall),
            Self::PostToolCall => Some(InterceptionPoint::PostToolCall),
            Self::Output => Some(InterceptionPoint::Output),
            Self::AgentShutdown => Some(InterceptionPoint::AgentShutdown),
            Self::Other(_) => None,
        }
    }
}

impl From<InterceptionPoint> for OpenInterceptionPoint {
    fn from(value: InterceptionPoint) -> Self {
        match value {
            InterceptionPoint::AgentStartup => Self::AgentStartup,
            InterceptionPoint::Input => Self::Input,
            InterceptionPoint::PreModelCall => Self::PreModelCall,
            InterceptionPoint::PostModelCall => Self::PostModelCall,
            InterceptionPoint::PreToolCall => Self::PreToolCall,
            InterceptionPoint::PostToolCall => Self::PostToolCall,
            InterceptionPoint::Output => Self::Output,
            InterceptionPoint::AgentShutdown => Self::AgentShutdown,
        }
    }
}

impl From<&str> for OpenInterceptionPoint {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for OpenInterceptionPoint {
    fn from(value: String) -> Self {
        match value.as_str() {
            "agent_startup" => Self::AgentStartup,
            "input" => Self::Input,
            "pre_model_call" => Self::PreModelCall,
            "post_model_call" => Self::PostModelCall,
            "pre_tool_call" => Self::PreToolCall,
            "post_tool_call" => Self::PostToolCall,
            "output" => Self::Output,
            "agent_shutdown" => Self::AgentShutdown,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for OpenInterceptionPoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for OpenInterceptionPoint {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(OpenInterceptionPoint);

/// How a consultation ended (§9).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Outcome {
    Approve,
    Reject,
    Unresolved,
}

impl Outcome {
    pub const ALL: &'static [Self] = &[Self::Approve, Self::Reject, Self::Unresolved];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Reject => "reject",
            Self::Unresolved => "unresolved",
        }
    }

    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "approve" => Some(Self::Approve),
            "reject" => Some(Self::Reject),
            "unresolved" => Some(Self::Unresolved),
            _ => None,
        }
    }
}

impl TryFrom<&str> for Outcome {
    type Error = WireError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::from_wire(value).ok_or(WireError("unknown contract enum value"))
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for Outcome {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_wire(&String::decode(raw)?).ok_or(WireError("unknown contract enum value"))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(Outcome);

/// Consultation outcomes a record names (§7.6).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ResolvedBy {
    Approval,
    Rejection,
    /// An unrecognized wire value.
    Other(String),
}

impl ResolvedBy {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Approval => "approval",
            Self::Rejection => "rejection",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "approval" => Self::Approval,
            "rejection" => Self::Rejection,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for ResolvedBy {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for ResolvedBy {
    fn from(value: String) -> Self {
        match value.as_str() {
            "approval" => Self::Approval,
            "rejection" => Self::Rejection,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for ResolvedBy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for ResolvedBy {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(ResolvedBy);

/// The host_error reasons a continue posture may substitute for (§6.3.1).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum SubstitutedFor {
    InterceptorFailed,
    InterceptorTimeout,
    VerdictInvalid,
    /// An unrecognized wire value.
    Other(String),
}

impl SubstitutedFor {
    pub fn as_str(&self) -> &str {
        match self {
            Self::InterceptorFailed => "host_error:interceptor_failed",
            Self::InterceptorTimeout => "host_error:interceptor_timeout",
            Self::VerdictInvalid => "host_error:verdict_invalid",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "host_error:interceptor_failed" => Self::InterceptorFailed,
            "host_error:interceptor_timeout" => Self::InterceptorTimeout,
            "host_error:verdict_invalid" => Self::VerdictInvalid,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for SubstitutedFor {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for SubstitutedFor {
    fn from(value: String) -> Self {
        match value.as_str() {
            "host_error:interceptor_failed" => Self::InterceptorFailed,
            "host_error:interceptor_timeout" => Self::InterceptorTimeout,
            "host_error:verdict_invalid" => Self::VerdictInvalid,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for SubstitutedFor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for SubstitutedFor {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(SubstitutedFor);

/// Why the agent stopped (§4.2).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum SummaryReason {
    Completed,
    Error,
    Cancelled,
    /// An unrecognized wire value.
    Other(String),
}

impl SummaryReason {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Completed => "completed",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "completed" => Self::Completed,
            "error" => Self::Error,
            "cancelled" => Self::Cancelled,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for SummaryReason {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for SummaryReason {
    fn from(value: String) -> Self {
        match value.as_str() {
            "completed" => Self::Completed,
            "error" => Self::Error,
            "cancelled" => Self::Cancelled,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for SummaryReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for SummaryReason {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(SummaryReason);

/// The tool-seam posture a host implements (§13.1).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum ToolSeamHostError {
    Continue,
    Terminate,
    /// An unrecognized wire value.
    Other(String),
}

impl ToolSeamHostError {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Continue => "continue",
            Self::Terminate => "terminate",
            Self::Other(value) => value.as_str(),
        }
    }

    pub fn from_wire(value: &str) -> Self {
        match value {
            "continue" => Self::Continue,
            "terminate" => Self::Terminate,
            _ => Self::Other(value.to_owned()),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

impl From<&str> for ToolSeamHostError {
    fn from(value: &str) -> Self {
        Self::from_wire(value)
    }
}

impl From<String> for ToolSeamHostError {
    fn from(value: String) -> Self {
        match value.as_str() {
            "continue" => Self::Continue,
            "terminate" => Self::Terminate,
            _ => Self::Other(value),
        }
    }
}

impl fmt::Display for ToolSeamHostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Wire for ToolSeamHostError {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self::from(String::decode(raw)?))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(ToolSeamHostError);
