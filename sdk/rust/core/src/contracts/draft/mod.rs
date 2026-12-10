// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/draft by emitters/rust with Alloy Rust. Do not edit.

//! Standalone draft envelopes and callbacks for JSON wire interoperation.
//! Enable `unstable-draft-contracts` to use this module. The draft can
//! change without notice and is not covered by SDK SemVer.
//!
//! Use with serde_json; these codecs do not replace normative schema
//! validation or grant any runtime policy authority.
//!
//! An optional field's outer `Option` represents presence. A nullable
//! optional field uses `Some(None)` for an explicitly present JSON null.
//! Parse integer and opaque JSON text into `Integer` and `Json` without
//! converting those tokens to floating point or to `serde_json::Value`.

include!("wire.rs");

/// TypeSpec public draft JSON Schema roots covered by this module.
pub const SCHEMA_ROOTS: &[&str] = &[
    "AgentContext",
    "AgentShutdownHookResponse",
    "AgentShutdownRequest",
    "AgentStartupHookResponse",
    "AgentStartupRequest",
    "ApprovalRequest",
    "ApprovalResolution",
    "DeclarationErrorCode",
    "HostDeclaration",
    "HostErrorReason",
    "HostWarningReason",
    "InputHookResponse",
    "InputRequest",
    "InterceptionPoint",
    "InterceptionRecord",
    "OutputHookResponse",
    "OutputRequest",
    "PostModelCallRequest",
    "PostModelHookResponse",
    "PostToolCallRequest",
    "PostToolHookResponse",
    "PreModelCallRequest",
    "PreModelHookResponse",
    "PreToolCallRequest",
    "PreToolHookResponse",
];

wire_literal!(LiteralAgentShutdown, String, "agent_shutdown");
wire_literal!(LiteralAgentStartup, String, "agent_startup");
wire_literal!(LiteralAllow, String, "allow");
wire_literal!(LiteralApprove, String, "approve");
wire_literal!(LiteralDeny, String, "deny");
wire_literal!(
    LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    String,
    "agent-hooks/draft",
);
wire_literal!(LiteralFalse, bool, false);
wire_literal!(LiteralInput, String, "input");
wire_literal!(LiteralOutput, String, "output");
wire_literal!(LiteralPostModelCall, String, "post_model_call");
wire_literal!(LiteralPostToolCall, String, "post_tool_call");
wire_literal!(LiteralPreModelCall, String, "pre_model_call");
wire_literal!(LiteralPreToolCall, String, "pre_tool_call");
wire_literal!(LiteralReject, String, "reject");
wire_literal!(LiteralTransform, String, "transform");
wire_literal!(LiteralTrue, bool, true);
wire_literal!(LiteralUnresolved, String, "unresolved");

/// Payload a host constructs at each interception point (AGENT-HOOKS-0.1 §4).
/// Each variant requires its discriminator and own hook payload, with shared
/// metadata and optional namespaced extensions.
#[derive(Clone, Debug)]
pub enum AgentContext {
    AgentShutdownContext(Box<AgentShutdownContext>),
    AgentStartupContext(Box<AgentStartupContext>),
    InputContext(Box<InputContext>),
    OutputContext(Box<OutputContext>),
    PostModelCallContext(Box<PostModelCallContext>),
    PostToolCallContext(Box<PostToolCallContext>),
    PreModelCallContext(Box<PreModelCallContext>),
    PreToolCallContext(Box<PreToolCallContext>),
}

impl From<AgentShutdownContext> for AgentContext {
    fn from(value: AgentShutdownContext) -> Self {
        Self::AgentShutdownContext(Box::new(value))
    }
}

impl From<AgentStartupContext> for AgentContext {
    fn from(value: AgentStartupContext) -> Self {
        Self::AgentStartupContext(Box::new(value))
    }
}

impl From<InputContext> for AgentContext {
    fn from(value: InputContext) -> Self {
        Self::InputContext(Box::new(value))
    }
}

impl From<OutputContext> for AgentContext {
    fn from(value: OutputContext) -> Self {
        Self::OutputContext(Box::new(value))
    }
}

impl From<PostModelCallContext> for AgentContext {
    fn from(value: PostModelCallContext) -> Self {
        Self::PostModelCallContext(Box::new(value))
    }
}

impl From<PostToolCallContext> for AgentContext {
    fn from(value: PostToolCallContext) -> Self {
        Self::PostToolCallContext(Box::new(value))
    }
}

impl From<PreModelCallContext> for AgentContext {
    fn from(value: PreModelCallContext) -> Self {
        Self::PreModelCallContext(Box::new(value))
    }
}

impl From<PreToolCallContext> for AgentContext {
    fn from(value: PreToolCallContext) -> Self {
        Self::PreToolCallContext(Box::new(value))
    }
}

impl Wire for AgentContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("interception_point")? {
            Tag::Text(value) if value == "agent_shutdown" => {
                AgentShutdownContext::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "agent_startup" => {
                AgentStartupContext::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "input" => {
                InputContext::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "output" => {
                OutputContext::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "post_model_call" => {
                PostModelCallContext::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "post_tool_call" => {
                PostToolCallContext::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "pre_model_call" => {
                PreModelCallContext::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "pre_tool_call" => {
                PreToolCallContext::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AgentShutdownContext(value) => value.encode(serializer, budget),
            Self::AgentStartupContext(value) => value.encode(serializer, budget),
            Self::InputContext(value) => value.encode(serializer, budget),
            Self::OutputContext(value) => value.encode(serializer, budget),
            Self::PostModelCallContext(value) => value.encode(serializer, budget),
            Self::PostToolCallContext(value) => value.encode(serializer, budget),
            Self::PreModelCallContext(value) => value.encode(serializer, budget),
            Self::PreToolCallContext(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(AgentContext);

/// Conditional payload of agent_startup (§4.2).
#[derive(Clone, Debug)]
pub struct AgentInit {
    pub tools_registered: Vec<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentInit {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            tools_registered: object.required("tools_registered")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentInit {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["tools_registered"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("tools_registered", &Checked(&self.tools_registered, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentInit);

/// The request at agent_shutdown: summary is required (§4.2).
#[derive(Clone, Debug)]
pub struct AgentShutdownContext {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralAgentShutdown,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub summary: Summary,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentShutdownContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            summary: object.required("summary")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentShutdownContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "spec",
                "summary",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("summary", &Checked(&self.summary, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentShutdownContext);

/// agent_shutdown response: transforms are forbidden.
#[derive(Clone, Debug)]
pub struct AgentShutdownHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: NonTransformVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentShutdownHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentShutdownHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentShutdownHookResponse);

/// Candidate request at agent_shutdown; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct AgentShutdownRequest {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralAgentShutdown,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub summary: Summary,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentShutdownRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            summary: object.required("summary")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentShutdownRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "spec",
                "summary",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("summary", &Checked(&self.summary, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentShutdownRequest);

/// The request at agent_startup: agent_init is required (§4.2).
#[derive(Clone, Debug)]
pub struct AgentStartupContext {
    pub agent_init: AgentInit,
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralAgentStartup,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentStartupContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            agent_init: object.required("agent_init")?,
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentStartupContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "agent_init",
                "extensions",
                "interception_point",
                "spec",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("agent_init", &Checked(&self.agent_init, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentStartupContext);

#[derive(Clone, Debug)]
pub struct AgentStartupContextTrace {
    pub span_id: Option<String>,
    pub trace_id: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentStartupContextTrace {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            span_id: object.optional("span_id")?,
            trace_id: object.optional("trace_id")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentStartupContextTrace {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["span_id", "trace_id"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.span_id {
            map.serialize_entry("span_id", &Checked(value, budget))?;
        }
        if let Some(value) = &self.trace_id {
            map.serialize_entry("trace_id", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentStartupContextTrace);

/// agent_startup response: transforms are forbidden.
#[derive(Clone, Debug)]
pub struct AgentStartupHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: NonTransformVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentStartupHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentStartupHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentStartupHookResponse);

/// Candidate request at agent_startup; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct AgentStartupRequest {
    pub agent_init: AgentInit,
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralAgentStartup,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentStartupRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            agent_init: object.required("agent_init")?,
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentStartupRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "agent_init",
                "extensions",
                "interception_point",
                "spec",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("agent_init", &Checked(&self.agent_init, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentStartupRequest);

/// allow: proceed. Absorbs warn through warnings[] (§5.1).
#[derive(Clone, Debug)]
pub struct AllowVerdict {
    pub decision: LiteralAllow,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AllowVerdict {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AllowVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AllowVerdict);

#[derive(Clone, Debug)]
pub struct ApprovalConfig {
    /// §9 redaction seam. A registered approval redactor by reference, or null.
    pub redactor: Option<Option<String>>,
    /// §9. A registered approval resolver by reference, or null: liftable denies
    /// stay denies.
    pub resolver: Option<Option<String>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApprovalConfig {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            redactor: object.optional("redactor")?,
            resolver: object.optional("resolver")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ApprovalConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["redactor", "resolver"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.redactor {
            map.serialize_entry("redactor", &Checked(value, budget))?;
        }
        if let Some(value) = &self.resolver {
            map.serialize_entry("resolver", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ApprovalConfig);

/// Presence only; members are stripped by the projection.
#[derive(Clone, Debug)]
pub struct ApprovalPresence {
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApprovalPresence {
    fn from_object(object: Object) -> WireResult<Self> {
        Ok(Self {
            additional: object.additional()?,
        })
    }
}

impl Wire for ApprovalPresence {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ApprovalPresence);

/// What the host hands the resolver (§9).
#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    /// The AgentContext as presented to the resolver. MAY be redacted per host policy.
    pub context: Option<AgentContext>,
    pub context_identity: Option<String>,
    pub interception_point: OpenInterceptionPoint,
    pub verdict: LiftableDeny,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApprovalRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            context: object.optional("context")?,
            context_identity: object.required("context_identity")?,
            interception_point: object.required("interception_point")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ApprovalRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "context",
                "context_identity",
                "interception_point",
                "verdict",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.context {
            map.serialize_entry("context", &Checked(value, budget))?;
        }
        map.serialize_entry("context_identity", &Checked(&self.context_identity, budget))?;
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ApprovalRequest);

/// What the resolver returns (§9).
#[derive(Clone, Debug)]
pub enum ApprovalResolution {
    ApproveResolution(Box<ApproveResolution>),
    RejectResolution(Box<RejectResolution>),
    UnresolvedResolution(Box<UnresolvedResolution>),
}

impl From<ApproveResolution> for ApprovalResolution {
    fn from(value: ApproveResolution) -> Self {
        Self::ApproveResolution(Box::new(value))
    }
}

impl From<RejectResolution> for ApprovalResolution {
    fn from(value: RejectResolution) -> Self {
        Self::RejectResolution(Box::new(value))
    }
}

impl From<UnresolvedResolution> for ApprovalResolution {
    fn from(value: UnresolvedResolution) -> Self {
        Self::UnresolvedResolution(Box::new(value))
    }
}

impl Wire for ApprovalResolution {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("outcome")? {
            Tag::Text(value) if value == "approve" => {
                ApproveResolution::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "reject" => {
                RejectResolution::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "unresolved" => {
                UnresolvedResolution::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::ApproveResolution(value) => value.encode(serializer, budget),
            Self::RejectResolution(value) => value.encode(serializer, budget),
            Self::UnresolvedResolution(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(ApprovalResolution);

/// approve: the resolver lifts the deny with an allow verdict.
#[derive(Clone, Debug)]
pub struct ApproveResolution {
    /// MUST equal the request's context_identity byte for byte (echo rule, §9);
    /// null echoes as null.
    pub context_identity: Option<String>,
    pub outcome: LiteralApprove,
    pub verdict: AllowVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApproveResolution {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            context_identity: object.required("context_identity")?,
            outcome: object.required("outcome")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ApproveResolution {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["context_identity", "outcome", "verdict"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("context_identity", &Checked(&self.context_identity, budget))?;
        map.serialize_entry("outcome", &Checked(&self.outcome, budget))?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ApproveResolution);

/// One interceptor binding (§7.7.4).
#[derive(Clone, Debug)]
pub struct Binding {
    /// Points this binding runs at, each in the surface. Default: every surface
    /// point.
    pub at: Option<Vec<OpenInterceptionPoint>>,
    /// Kind-specific; handed to the kind resolver unchanged. The loader interprets
    /// none of it; its one check here is the document-wide integer bound of §7.7.6
    /// (no integer token above 2^53 - 1, so the resolved form canonicalises).
    /// Default {}.
    pub config: Option<Json>,
    /// Unique in the array; stamped on verdicts[].name (§10.3).
    pub id: Reference,
    /// A lookup key into the host's kind registry and nothing more: never a path,
    /// class name, URL or module the loader interprets. At least one dot, so every
    /// kind carries a namespace the host controls. The first segments agent_hooks
    /// and ctk are reserved. This specification defines no kinds.
    pub kind: String,
    /// §6.3.1 failure posture for this binding: what the host does when the
    /// interceptor raises, times out or returns an invalid verdict. Default:
    /// configuration.failure.on_error.
    pub on_error: Option<OnError>,
    /// Per-binding bound. Default: configuration.timeouts.interceptor_ms; null is unbounded.
    pub timeout_ms: Option<TimeoutMs>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Binding {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            at: object.optional("at")?,
            config: object.optional("config")?,
            id: object.required("id")?,
            kind: object.required("kind")?,
            on_error: object.optional("on_error")?,
            timeout_ms: object.optional("timeout_ms")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Binding {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["at", "config", "id", "kind", "on_error", "timeout_ms"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.at {
            map.serialize_entry("at", &Checked(value, budget))?;
        }
        if let Some(value) = &self.config {
            map.serialize_entry("config", &Checked(value, budget))?;
        }
        map.serialize_entry("id", &Checked(&self.id, budget))?;
        map.serialize_entry("kind", &Checked(&self.kind, budget))?;
        if let Some(value) = &self.on_error {
            map.serialize_entry("on_error", &Checked(value, budget))?;
        }
        if let Some(value) = &self.timeout_ms {
            map.serialize_entry("timeout_ms", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Binding);

#[derive(Clone, Debug)]
pub struct BoundedTimeoutMs(pub Integer);

impl Wire for BoundedTimeoutMs {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        <Integer>::decode(raw).map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(BoundedTimeoutMs);

/// The surface of a host that buffers output (§12.1a), the default:
/// exposure_bound is absent. An exposure_bound member is invalid here despite
/// openness (§4.5, §7.7.4).
#[derive(Clone, Debug)]
pub struct BufferedSurface {
    /// §12.1a. false must be declared explicitly and requires exposure_bound.
    pub buffered_output: Option<LiteralTrue>,
    pub capabilities: Option<Vec<Capability>>,
    /// Points the host emits; always includes agent_startup, input, output and
    /// agent_shutdown (§3.2), and omits the model or tool points only in pairs.
    pub interception_points: Option<Vec<OpenInterceptionPoint>>,
    pub profiles: Option<ProfileSupport>,
    /// Additional wire members, excluding the model's declared and prohibited keys.
    pub additional: BTreeMap<String, Json>,
}

impl BufferedSurface {
    fn from_object(mut object: Object) -> WireResult<Self> {
        object.check_additional(Some(&["exposure_bound"]))?;
        Ok(Self {
            buffered_output: object.optional("buffered_output")?,
            capabilities: object.optional("capabilities")?,
            interception_points: object.optional("interception_points")?,
            profiles: object.optional("profiles")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for BufferedSurface {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "buffered_output",
                "capabilities",
                "interception_points",
                "profiles",
                "exposure_bound",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.buffered_output {
            map.serialize_entry("buffered_output", &Checked(value, budget))?;
        }
        if let Some(value) = &self.capabilities {
            map.serialize_entry("capabilities", &Checked(value, budget))?;
        }
        if let Some(value) = &self.interception_points {
            map.serialize_entry("interception_points", &Checked(value, budget))?;
        }
        if let Some(value) = &self.profiles {
            map.serialize_entry("profiles", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(BufferedSurface);

/// The conformance capability vocabulary (§13.1, conformance/draft/schema/generated/vectors.schema.json)
/// less buffered_output, which is the boolean surface member, plus
/// host_declaration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Capability {
    BigintJson,
    HostDeclaration,
    IncrementalOutput,
    Int64Json,
    ModelCalls,
    MultiTurn,
    ParallelToolCalls,
    Streaming,
    ToolCalls,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for Capability {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "bigint_json" => Ok(Self::BigintJson),
            "host_declaration" => Ok(Self::HostDeclaration),
            "incremental_output" => Ok(Self::IncrementalOutput),
            "int64_json" => Ok(Self::Int64Json),
            "model_calls" => Ok(Self::ModelCalls),
            "multi_turn" => Ok(Self::MultiTurn),
            "parallel_tool_calls" => Ok(Self::ParallelToolCalls),
            "streaming" => Ok(Self::Streaming),
            "tool_calls" => Ok(Self::ToolCalls),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::BigintJson => "bigint_json",
            Self::HostDeclaration => "host_declaration",
            Self::IncrementalOutput => "incremental_output",
            Self::Int64Json => "int64_json",
            Self::ModelCalls => "model_calls",
            Self::MultiTurn => "multi_turn",
            Self::ParallelToolCalls => "parallel_tool_calls",
            Self::Streaming => "streaming",
            Self::ToolCalls => "tool_calls",
            Self::Other(value) => value,
        })
    }
}

json_serde!(Capability);

/// §7.2. A knob the declared profile does not consult is refused, never cleared;
/// a consulted knob left unset takes the §7.2 default.
#[derive(Clone, Debug)]
pub struct CompositionConfig {
    /// Consulted by sequential/first_deny only; refused under any other profile (§7.7.3).
    pub on_approval: Option<OnApproval>,
    /// Consulted by parallel/unanimous only.
    pub on_disagreement: Option<ConflictResolution>,
    /// Consulted by parallel/strictest only.
    pub on_transform_conflict: Option<ConflictResolution>,
    pub profile: Option<CompositionProfile>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl CompositionConfig {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            on_approval: object.optional("on_approval")?,
            on_disagreement: object.optional("on_disagreement")?,
            on_transform_conflict: object.optional("on_transform_conflict")?,
            profile: object.optional("profile")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for CompositionConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "on_approval",
                "on_disagreement",
                "on_transform_conflict",
                "profile",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.on_approval {
            map.serialize_entry("on_approval", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_disagreement {
            map.serialize_entry("on_disagreement", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_transform_conflict {
            map.serialize_entry("on_transform_conflict", &Checked(value, budget))?;
        }
        if let Some(value) = &self.profile {
            map.serialize_entry("profile", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(CompositionConfig);

/// Composition profiles (§7.1), in §7.2 table order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompositionProfile {
    ParallelStrictest,
    ParallelUnanimous,
    SequentialFirstDeny,
    SequentialRunAll,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for CompositionProfile {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "parallel/strictest" => Ok(Self::ParallelStrictest),
            "parallel/unanimous" => Ok(Self::ParallelUnanimous),
            "sequential/first_deny" => Ok(Self::SequentialFirstDeny),
            "sequential/run_all" => Ok(Self::SequentialRunAll),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::ParallelStrictest => "parallel/strictest",
            Self::ParallelUnanimous => "parallel/unanimous",
            Self::SequentialFirstDeny => "sequential/first_deny",
            Self::SequentialRunAll => "sequential/run_all",
            Self::Other(value) => value,
        })
    }
}

json_serde!(CompositionProfile);

/// Host configuration (§7.1). Every member is OPTIONAL; defaults are the values
/// the specification already names and fail closed.
#[derive(Clone, Debug)]
pub struct Configuration {
    pub approval: Option<ApprovalConfig>,
    pub composition: Option<CompositionConfig>,
    pub failure: Option<FailureConfig>,
    /// §10.1: "jcs-sha256" (the default), a registered custom provider name
    /// (^[a-z][a-z0-9_-]{0,63}$, never a jcs prefix), or null (identity-unbound).
    pub identity_provider: Option<Option<String>>,
    /// §8.
    pub mode: Option<Mode>,
    pub posture: Option<PostureConfig>,
    pub records: Option<RecordsConfig>,
    pub timeouts: Option<TimeoutsConfig>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Configuration {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            approval: object.optional("approval")?,
            composition: object.optional("composition")?,
            failure: object.optional("failure")?,
            identity_provider: object.optional("identity_provider")?,
            mode: object.optional("mode")?,
            posture: object.optional("posture")?,
            records: object.optional("records")?,
            timeouts: object.optional("timeouts")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Configuration {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "approval",
                "composition",
                "failure",
                "identity_provider",
                "mode",
                "posture",
                "records",
                "timeouts",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.approval {
            map.serialize_entry("approval", &Checked(value, budget))?;
        }
        if let Some(value) = &self.composition {
            map.serialize_entry("composition", &Checked(value, budget))?;
        }
        if let Some(value) = &self.failure {
            map.serialize_entry("failure", &Checked(value, budget))?;
        }
        if let Some(value) = &self.identity_provider {
            map.serialize_entry("identity_provider", &Checked(value, budget))?;
        }
        if let Some(value) = &self.mode {
            map.serialize_entry("mode", &Checked(value, budget))?;
        }
        if let Some(value) = &self.posture {
            map.serialize_entry("posture", &Checked(value, budget))?;
        }
        if let Some(value) = &self.records {
            map.serialize_entry("records", &Checked(value, budget))?;
        }
        if let Some(value) = &self.timeouts {
            map.serialize_entry("timeouts", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Configuration);

/// Values of the on_disagreement and on_transform_conflict knobs (§7.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConflictResolution {
    Approval,
    Deny,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for ConflictResolution {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "approval" => Ok(Self::Approval),
            "deny" => Ok(Self::Deny),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Approval => "approval",
            Self::Deny => "deny",
            Self::Other(value) => value,
        })
    }
}

json_serde!(ConflictResolution);

/// The three decisions (§5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decision {
    Allow,
    Deny,
    Transform,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for Decision {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "allow" => Ok(Self::Allow),
            "deny" => Ok(Self::Deny),
            "transform" => Ok(Self::Transform),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::Transform => "transform",
            Self::Other(value) => value,
        })
    }
}

json_serde!(Decision);

/// The declaration_error classes a loader reports when it refuses a host
/// declaration document (§7.7.6). Unknown members are ignored, never refused
/// (§4.5), so no class names them. A refusal is a construction error,
/// never a verdict: no emitter exists yet, so there is no record or §11 reason
/// to carry it. Members are listed in pipeline order; a loader reports exactly
/// one class per document, the first step that fails.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeclarationErrorCode {
    /// Step 9. A kind resolver returned an error, raised, panicked, or returned
    /// something that is not an interceptor.
    BindingRejected,
    /// Step 5. An internal consistency rule failed: the §3.2 floor, the omission
    /// pairs, a knob the profile does not consult, a composition outside the
    /// declared surface, incremental_output without buffered_output: false or
    /// model_calls, a binding at a point outside the surface, or a duplicate
    /// binding id.
    Inconsistent,
    /// Step 4. A known member has the wrong type, a pattern or range violation, or breaks a required-iff rule; or an integer
    /// token anywhere in the document, config values included, lies outside the
    /// I-JSON safe range (magnitude above 2^53 - 1), so the resolved form could
    /// not canonicalise.
    InvalidField,
    /// Step 8. A binding names a kind with no registered resolver.
    KindUnknown,
    /// Step 2. The text is not one JSON object, holds a duplicate key, nests
    /// deeper than 32 levels, exceeds 1 MiB, or (value path) carries a non-finite
    /// number.
    Malformed,
    /// Step 7. The identity provider, approval resolver or approval redactor the
    /// document names is not registered.
    ReferenceUnresolved,
    /// Step 3. spec is missing, names no specification version the loader
    /// supports, or is a malformed value. The error names the supported set.
    SpecUnsupported,
    /// Step 6. The surface or configuration names a point, capability, profile,
    /// knob value, posture, unbuffered output or numeric timeout the host's code
    /// cannot honour, including a value this version does not define where §4.5
    /// gives it no fail-safe fallback.
    SurfaceUnsupported,
    /// Retained in the code set. The draft loading pipeline (§7.7.6) does not
    /// produce it: an unknown member is ignored (§4.5), not refused.
    UnknownField,
    /// Step 1. The path is not a regular file, exceeds 1 MiB, is not strict UTF-8,
    /// starts with a byte-order mark, or an I/O error occurred.
    Unreadable,
}

impl Wire for DeclarationErrorCode {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        match String::decode(raw)?.as_str() {
            "declaration_error:binding_rejected" => Ok(Self::BindingRejected),
            "declaration_error:inconsistent" => Ok(Self::Inconsistent),
            "declaration_error:invalid_field" => Ok(Self::InvalidField),
            "declaration_error:kind_unknown" => Ok(Self::KindUnknown),
            "declaration_error:malformed" => Ok(Self::Malformed),
            "declaration_error:reference_unresolved" => Ok(Self::ReferenceUnresolved),
            "declaration_error:spec_unsupported" => Ok(Self::SpecUnsupported),
            "declaration_error:surface_unsupported" => Ok(Self::SurfaceUnsupported),
            "declaration_error:unknown_field" => Ok(Self::UnknownField),
            "declaration_error:unreadable" => Ok(Self::Unreadable),
            _ => Err(WireError("unknown draft contract enum value")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::BindingRejected => "declaration_error:binding_rejected",
            Self::Inconsistent => "declaration_error:inconsistent",
            Self::InvalidField => "declaration_error:invalid_field",
            Self::KindUnknown => "declaration_error:kind_unknown",
            Self::Malformed => "declaration_error:malformed",
            Self::ReferenceUnresolved => "declaration_error:reference_unresolved",
            Self::SpecUnsupported => "declaration_error:spec_unsupported",
            Self::SurfaceUnsupported => "declaration_error:surface_unsupported",
            Self::UnknownField => "declaration_error:unknown_field",
            Self::Unreadable => "declaration_error:unreadable",
        })
    }
}

json_serde!(DeclarationErrorCode);

/// deny: stop the action. Absorbs escalate through the approval block (§5.1).
#[derive(Clone, Debug)]
pub struct DenyVerdict {
    /// Present only on deny: marks the deny as liftable by the approval seam (§9).
    /// MAY be empty; reserved for approver-facing parameters.
    pub approval: Option<JsonObject>,
    pub decision: LiteralDeny,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl DenyVerdict {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            approval: object.optional("approval")?,
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for DenyVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "approval",
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.approval {
            map.serialize_entry("approval", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(DenyVerdict);

/// Offline-verifiable evidence attached to a verdict (§14).
#[derive(Clone, Debug)]
pub struct Evidence {
    /// Content address (sha256:<hex>) or URI of an offline-verifiable proof.
    pub artefact: Option<String>,
    pub verification_pointers: Option<VerificationPointers>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Evidence {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            artefact: object.optional("artefact")?,
            verification_pointers: object.optional("verification_pointers")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Evidence {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["artefact", "verification_pointers"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.artefact {
            map.serialize_entry("artefact", &Checked(value, budget))?;
        }
        if let Some(value) = &self.verification_pointers {
            map.serialize_entry("verification_pointers", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Evidence);

/// Namespaced extensions (§4.6): any value under a key that follows the
/// namespace rule.
#[derive(Clone, Debug)]
pub struct Extensions(pub BTreeMap<String, Json>);

impl Wire for Extensions {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        <BTreeMap<String, Json>>::decode(raw).map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(Extensions);

#[derive(Clone, Debug)]
pub struct FailureConfig {
    /// §6.3.1. The document default every binding's on_error inherits. deny keeps
    /// the §6.3 substituted deny; continue substitutes an allow carrying
    /// host_warning:control_failed and records the cause in substituted_for.
    pub on_error: Option<OnError>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl FailureConfig {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            on_error: object.optional("on_error")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for FailureConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["on_error"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.on_error {
            map.serialize_entry("on_error", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(FailureConfig);

#[derive(Clone, Debug)]
pub struct FirstDenySupport {
    pub on_approval: Option<Vec<OnApproval>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl FirstDenySupport {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            on_approval: object.optional("on_approval")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for FirstDenySupport {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["on_approval"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.on_approval {
            map.serialize_entry("on_approval", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(FirstDenySupport);

/// OPTIONAL and informative; never checked against code.
#[derive(Clone, Debug)]
pub struct Host {
    /// Lowercase host identifier, 1 to 64 characters.
    pub name: String,
    pub version: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Host {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            name: object.required("name")?,
            version: object.optional("version")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Host {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["name", "version"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("name", &Checked(&self.name, budget))?;
        if let Some(value) = &self.version {
            map.serialize_entry("version", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Host);

/// A host declaration document (AGENT-HOOKS-0.1 §7.7): one JSON object that
/// fixes a host's configuration (§7.1, §8, §10.1, §13.1), its declared surface
/// (§13.1) and its interceptor bindings. The document's spec member selects
/// its format and behavior; this file describes agent-hooks/draft. Every object is
/// open: a loader ignores members this version does not define (§4.5), and they
/// never enter the resolved form. Value sets are open too; §4.5 gives each
/// unknown value its fail-safe meaning. This schema
/// is self-contained so a settings validator can use it alone. Rules it cannot
/// express (knob consistency, the §3.2 floor, surface against the host's code,
/// registered names) live in the loader (§7.7.6).
#[derive(Clone, Debug)]
pub struct HostDeclaration {
    /// Ignored by the loader; kept for editors.
    pub schema: Option<String>,
    /// Ordered: array order is dispatch order. REQUIRED, so an empty-deny host
    /// (zero bindings) is written down rather than arrived at by omission. Binding
    /// ids are unique.
    pub bindings: Vec<Binding>,
    pub configuration: Option<Configuration>,
    /// Host-specific extras, kept verbatim and never read by the loader. Keys
    /// follow the §4.6 namespace rule; the §4.6 reserved namespaces apply.
    pub extensions: Option<Extensions>,
    pub host: Option<Host>,
    /// OPTIONAL. An operator label for logs. Never stamped on records.
    pub id: Option<String>,
    /// REQUIRED. The specification version the document is written for
    /// (§7.7.3, §7.7.6): this version's wire string. A document written for a
    /// released version names that version's own string instead, and is
    /// read by that version's rules.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    /// The declared surface (§13.1) in file form. OPTIONAL: when absent the host's
    /// own code surface applies. Every stated member must be a subset of what the
    /// host's code reports; a document a conformance claim cites carries this block
    /// explicitly.
    pub surface: Option<Surface>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl HostDeclaration {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            schema: object.optional("$schema")?,
            bindings: object.required("bindings")?,
            configuration: object.optional("configuration")?,
            extensions: object.optional("extensions")?,
            host: object.optional("host")?,
            id: object.optional("id")?,
            spec: object.required("spec")?,
            surface: object.optional("surface")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for HostDeclaration {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "$schema",
                "bindings",
                "configuration",
                "extensions",
                "host",
                "id",
                "spec",
                "surface",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.schema {
            map.serialize_entry("$schema", &Checked(value, budget))?;
        }
        map.serialize_entry("bindings", &Checked(&self.bindings, budget))?;
        if let Some(value) = &self.configuration {
            map.serialize_entry("configuration", &Checked(value, budget))?;
        }
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        if let Some(value) = &self.host {
            map.serialize_entry("host", &Checked(value, budget))?;
        }
        if let Some(value) = &self.id {
            map.serialize_entry("id", &Checked(value, budget))?;
        }
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        if let Some(value) = &self.surface {
            map.serialize_entry("surface", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(HostDeclaration);

/// Reserved host_error reasons (§11). A host MUST use these values, and only
/// these, when it synthesizes a deny per §6.3, §5.2, §7.5, §9 or §10.3.
/// Interceptors MUST NOT emit a reason with the host_error: prefix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostErrorReason {
    /// The host adapter cannot emit this interception point.
    AdapterUnsupported,
    /// The resolution's context_identity violated the echo rule (§9).
    ApprovalIdentityMismatch,
    /// The approval resolver raised or timed out.
    ApprovalResolverFailed,
    /// The approval resolver returned outcome: unresolved.
    ApprovalUnresolved,
    /// Non-unanimous outcome under parallel/unanimous (§7.5).
    CompositionDisagreement,
    /// The host could not construct a schema-valid request, or the jcs-sha256
    /// identity provider rejected its value domain (§10.2).
    ContextInvalid,
    /// An interceptor raised or returned a non-JSON value.
    InterceptorFailed,
    /// An interceptor exceeded the host timeout.
    InterceptorTimeout,
    /// An enforce-mode emission with zero registered interceptors (§7).
    NoInterceptor,
    /// The host cannot satisfy §12 for a streaming response.
    StreamingUnsupported,
    /// Two or more transforms against the same snapshot in a parallel profile
    /// (§7.5).
    TransformConflict,
    /// A validated whole-member replacement could not be applied (§5.1.2.4).
    TransformInvalid,
    /// An interceptor returned a value that fails the matching hook response
    /// schema (§5).
    VerdictInvalid,
}

impl Wire for HostErrorReason {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        match String::decode(raw)?.as_str() {
            "host_error:adapter_unsupported" => Ok(Self::AdapterUnsupported),
            "host_error:approval_identity_mismatch" => Ok(Self::ApprovalIdentityMismatch),
            "host_error:approval_resolver_failed" => Ok(Self::ApprovalResolverFailed),
            "host_error:approval_unresolved" => Ok(Self::ApprovalUnresolved),
            "host_error:composition_disagreement" => Ok(Self::CompositionDisagreement),
            "host_error:context_invalid" => Ok(Self::ContextInvalid),
            "host_error:interceptor_failed" => Ok(Self::InterceptorFailed),
            "host_error:interceptor_timeout" => Ok(Self::InterceptorTimeout),
            "host_error:no_interceptor" => Ok(Self::NoInterceptor),
            "host_error:streaming_unsupported" => Ok(Self::StreamingUnsupported),
            "host_error:transform_conflict" => Ok(Self::TransformConflict),
            "host_error:transform_invalid" => Ok(Self::TransformInvalid),
            "host_error:verdict_invalid" => Ok(Self::VerdictInvalid),
            _ => Err(WireError("unknown draft contract enum value")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::AdapterUnsupported => "host_error:adapter_unsupported",
            Self::ApprovalIdentityMismatch => "host_error:approval_identity_mismatch",
            Self::ApprovalResolverFailed => "host_error:approval_resolver_failed",
            Self::ApprovalUnresolved => "host_error:approval_unresolved",
            Self::CompositionDisagreement => "host_error:composition_disagreement",
            Self::ContextInvalid => "host_error:context_invalid",
            Self::InterceptorFailed => "host_error:interceptor_failed",
            Self::InterceptorTimeout => "host_error:interceptor_timeout",
            Self::NoInterceptor => "host_error:no_interceptor",
            Self::StreamingUnsupported => "host_error:streaming_unsupported",
            Self::TransformConflict => "host_error:transform_conflict",
            Self::TransformInvalid => "host_error:transform_invalid",
            Self::VerdictInvalid => "host_error:verdict_invalid",
        })
    }
}

json_serde!(HostErrorReason);

/// Reserved host_warning reasons (§11.1), placed on the allow a host
/// substitutes under on_error: continue (§6.3.1). Interceptors MUST NOT emit a
/// warning reason with the host_warning: prefix; a host treats such a verdict
/// as host_error:verdict_invalid (§5).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostWarningReason {
    /// A registration whose on_error is continue failed (raised, timed out or
    /// returned an invalid verdict); the host substituted an allow in its slot and
    /// continued (§6.3.1). The message names the binding and the host_error
    /// reason.
    ControlFailed,
}

impl Wire for HostWarningReason {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        match String::decode(raw)?.as_str() {
            "host_warning:control_failed" => Ok(Self::ControlFailed),
            _ => Err(WireError("unknown draft contract enum value")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::ControlFailed => "host_warning:control_failed",
        })
    }
}

json_serde!(HostWarningReason);

/// Conditional payload of input (§4.2).
#[derive(Clone, Debug)]
pub struct Input {
    pub content: Json,
    pub role: InputRole,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Input {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            content: object.required("content")?,
            role: object.required("role")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Input {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["content", "role"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("content", &Checked(&self.content, budget))?;
        map.serialize_entry("role", &Checked(&self.role, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Input);

/// The request at input: input is required (§4.2).
#[derive(Clone, Debug)]
pub struct InputContext {
    pub extensions: Option<Extensions>,
    pub input: Input,
    pub interception_point: LiteralInput,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            input: object.required("input")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InputContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "input",
                "interception_point",
                "spec",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("input", &Checked(&self.input, budget))?;
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InputContext);

/// input response.
#[derive(Clone, Debug)]
pub struct InputHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: InputHookResponseVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InputHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InputHookResponse);

#[derive(Clone, Debug)]
pub enum InputHookResponseVerdict {
    AllowVerdict(Box<AllowVerdict>),
    DenyVerdict(Box<DenyVerdict>),
    TransformVerdictInputHookTransform(Box<TransformVerdictInputHookTransform>),
}

impl From<AllowVerdict> for InputHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::AllowVerdict(Box::new(value))
    }
}

impl From<DenyVerdict> for InputHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::DenyVerdict(Box::new(value))
    }
}

impl From<TransformVerdictInputHookTransform> for InputHookResponseVerdict {
    fn from(value: TransformVerdictInputHookTransform) -> Self {
        Self::TransformVerdictInputHookTransform(Box::new(value))
    }
}

impl Wire for InputHookResponseVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("decision")? {
            Tag::Text(value) if value == "allow" => {
                AllowVerdict::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "deny" => DenyVerdict::from_object(object).map(Self::from),
            Tag::Text(value) if value == "transform" => {
                TransformVerdictInputHookTransform::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AllowVerdict(value) => value.encode(serializer, budget),
            Self::DenyVerdict(value) => value.encode(serializer, budget),
            Self::TransformVerdictInputHookTransform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(InputHookResponseVerdict);

/// Replaces the complete input payload.
#[derive(Clone, Debug)]
pub struct InputHookTransform {
    pub input: Input,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            input: object.required("input")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InputHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["input"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("input", &Checked(&self.input, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InputHookTransform);

/// Candidate request at input; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct InputRequest {
    pub extensions: Option<Extensions>,
    pub input: Input,
    pub interception_point: LiteralInput,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            input: object.required("input")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InputRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "input",
                "interception_point",
                "spec",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("input", &Checked(&self.input, budget))?;
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InputRequest);

/// Who produced an input (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputRole {
    External,
    System,
    User,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for InputRole {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "external" => Ok(Self::External),
            "system" => Ok(Self::System),
            "user" => Ok(Self::User),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::External => "external",
            Self::System => "system",
            Self::User => "user",
            Self::Other(value) => value,
        })
    }
}

json_serde!(InputRole);

/// The agent lifecycle interception points this version defines (AGENT-HOOKS-0.1 §3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterceptionPoint {
    AgentShutdown,
    AgentStartup,
    Input,
    Output,
    PostModelCall,
    PostToolCall,
    PreModelCall,
    PreToolCall,
}

impl Wire for InterceptionPoint {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        match String::decode(raw)?.as_str() {
            "agent_shutdown" => Ok(Self::AgentShutdown),
            "agent_startup" => Ok(Self::AgentStartup),
            "input" => Ok(Self::Input),
            "output" => Ok(Self::Output),
            "post_model_call" => Ok(Self::PostModelCall),
            "post_tool_call" => Ok(Self::PostToolCall),
            "pre_model_call" => Ok(Self::PreModelCall),
            "pre_tool_call" => Ok(Self::PreToolCall),
            _ => Err(WireError("unknown draft contract enum value")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::AgentShutdown => "agent_shutdown",
            Self::AgentStartup => "agent_startup",
            Self::Input => "input",
            Self::Output => "output",
            Self::PostModelCall => "post_model_call",
            Self::PostToolCall => "post_tool_call",
            Self::PreModelCall => "pre_model_call",
            Self::PreToolCall => "pre_tool_call",
        })
    }
}

json_serde!(InterceptionPoint);

/// Host-side record of one emission (AGENT-HOOKS-0.1 §10.3). Payload-free:
/// identities (when a provider is declared) bind the record to the exact
/// pre/post-composition context; decided_by provides attribution; composition
/// makes the record interpretable without out-of-band host configuration.
///
/// Two rules relate members and cannot be typed, so they are written as JSON
/// Schema in the allOf extension below and copied through by the emitter: verdicts
/// is REQUIRED under the multi-verdict profiles (§7.4), and the identities are
/// null when identity_provider is null (§10.3).
#[derive(Clone, Debug)]
pub struct InterceptionRecord {
    /// The composition profile and knobs in effect for this emission (§7.1).
    pub composition: InterceptionRecordComposition,
    /// Registration index of the interceptor whose verdict won aggregation or whose
    /// liftable deny was consulted (§7.6); null for a pure-allow combination or a
    /// host-synthesized verdict.
    pub decided_by: Option<Option<Integer>>,
    /// Identity provider output after composition completes; null iff identity_provider is null.
    pub enforced_identity: Option<String>,
    /// true iff one or more registered interceptors were never invoked in this
    /// emission (short-circuit, approval-stop, or a failed fold-transform). Defined
    /// for the sequential profiles (§7.4).
    pub fold_truncated: Option<bool>,
    /// The declared identity provider (§10.1): "jcs-sha256", a host-defined id
    /// (name rules enforced: ^[a-z][a-z0-9_-]*$ and never a jcs prefix), or null
    /// (identity-unbound).
    pub identity_provider: Option<String>,
    /// Identity provider output on the context before dispatch; null iff identity_provider is null.
    pub input_identity: Option<String>,
    pub interception_point: OpenInterceptionPoint,
    /// Number of interceptors registered at emission time (§10.3).
    pub interceptors_registered: Integer,
    pub mode: Mode,
    /// Consultation outcome (§7.6, §10.3): "approval" iff a permit resolution
    /// substituted for a verdict; "rejection" iff the seam was consulted and did not
    /// lift the deny; absent iff never consulted.
    pub resolved_by: Option<ResolvedBy>,
    /// OPTIONAL. The context's RFC 3339 UTC timestamp as an instant (§10.3); absent
    /// when the context lacked the field.
    pub timestamp: Option<String>,
    /// OPTIONAL. W3C Trace Context identifiers echoed from the context's optional
    /// trace block (§4.5, §10.3); absent when the context carried neither member.
    pub trace: Option<Trace>,
    pub verdict: VerdictProjection,
    /// Payload-free per-interceptor summary. REQUIRED in multi-verdict profiles
    /// (sequential/run_all, parallel/*) and whenever any slot carries
    /// substituted_for (§6.3.1); otherwise OPTIONAL in sequential/first_deny.
    pub verdicts: Option<Vec<VerdictSlot>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InterceptionRecord {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            composition: object.required("composition")?,
            decided_by: object.optional("decided_by")?,
            enforced_identity: object.required("enforced_identity")?,
            fold_truncated: object.optional("fold_truncated")?,
            identity_provider: object.required("identity_provider")?,
            input_identity: object.required("input_identity")?,
            interception_point: object.required("interception_point")?,
            interceptors_registered: object.required("interceptors_registered")?,
            mode: object.required("mode")?,
            resolved_by: object.optional("resolved_by")?,
            timestamp: object.optional("timestamp")?,
            trace: object.optional("trace")?,
            verdict: object.required("verdict")?,
            verdicts: object.optional("verdicts")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InterceptionRecord {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "composition",
                "decided_by",
                "enforced_identity",
                "fold_truncated",
                "identity_provider",
                "input_identity",
                "interception_point",
                "interceptors_registered",
                "mode",
                "resolved_by",
                "timestamp",
                "trace",
                "verdict",
                "verdicts",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("composition", &Checked(&self.composition, budget))?;
        if let Some(value) = &self.decided_by {
            map.serialize_entry("decided_by", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "enforced_identity",
            &Checked(&self.enforced_identity, budget),
        )?;
        if let Some(value) = &self.fold_truncated {
            map.serialize_entry("fold_truncated", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "identity_provider",
            &Checked(&self.identity_provider, budget),
        )?;
        map.serialize_entry("input_identity", &Checked(&self.input_identity, budget))?;
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry(
            "interceptors_registered",
            &Checked(&self.interceptors_registered, budget),
        )?;
        map.serialize_entry("mode", &Checked(&self.mode, budget))?;
        if let Some(value) = &self.resolved_by {
            map.serialize_entry("resolved_by", &Checked(value, budget))?;
        }
        if let Some(value) = &self.timestamp {
            map.serialize_entry("timestamp", &Checked(value, budget))?;
        }
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.verdicts {
            map.serialize_entry("verdicts", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InterceptionRecord);

#[derive(Clone, Debug)]
pub struct InterceptionRecordComposition {
    pub on_approval: Option<OnApproval>,
    pub on_disagreement: Option<ConflictResolution>,
    pub on_transform_conflict: Option<ConflictResolution>,
    pub profile: CompositionProfile,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InterceptionRecordComposition {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            on_approval: object.optional("on_approval")?,
            on_disagreement: object.optional("on_disagreement")?,
            on_transform_conflict: object.optional("on_transform_conflict")?,
            profile: object.required("profile")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InterceptionRecordComposition {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "on_approval",
                "on_disagreement",
                "on_transform_conflict",
                "profile",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.on_approval {
            map.serialize_entry("on_approval", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_disagreement {
            map.serialize_entry("on_disagreement", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_transform_conflict {
            map.serialize_entry("on_transform_conflict", &Checked(value, budget))?;
        }
        map.serialize_entry("profile", &Checked(&self.profile, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InterceptionRecordComposition);

/// An open JSON object, not an arbitrary JSON value.
#[derive(Clone, Debug)]
pub struct JsonObject(pub BTreeMap<String, Json>);

impl Wire for JsonObject {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        <BTreeMap<String, Json>>::decode(raw).map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(JsonObject);

/// The liftable deny being consulted: an interceptor's (passes §5,
/// verdict.schema.json) or the host-synthesized §7.5 shape, whose reason is a
/// reserved host_error:* string that §5 forbids interceptors to emit — so this
/// member is validated against the §5 schema only when its reason is not
/// host_error:*.
#[derive(Clone, Debug)]
pub struct LiftableDeny {
    pub decision: LiteralDeny,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl LiftableDeny {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for LiftableDeny {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["decision"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(LiftableDeny);

/// One message of the model request (§4.2).
#[derive(Clone, Debug)]
pub struct Message {
    pub content: Json,
    pub role: String,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Message {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            content: object.required("content")?,
            role: object.required("role")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Message {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["content", "role"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("content", &Checked(&self.content, budget))?;
        map.serialize_entry("role", &Checked(&self.role, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Message);

/// Enforcement modes (§8).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Mode {
    Enforce,
    EvaluateOnly,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for Mode {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "enforce" => Ok(Self::Enforce),
            "evaluate_only" => Ok(Self::EvaluateOnly),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Enforce => "enforce",
            Self::EvaluateOnly => "evaluate_only",
            Self::Other(value) => value,
        })
    }
}

json_serde!(Mode);

/// Conditional payload of pre_model_call and post_model_call (§4.2).
#[derive(Clone, Debug)]
pub struct Model {
    pub id: String,
    pub params: Option<JsonObject>,
    pub vendor: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Model {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            id: object.required("id")?,
            params: object.optional("params")?,
            vendor: object.optional("vendor")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Model {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["id", "params", "vendor"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("id", &Checked(&self.id, budget))?;
        if let Some(value) = &self.params {
            map.serialize_entry("params", &Checked(value, budget))?;
        }
        if let Some(value) = &self.vendor {
            map.serialize_entry("vendor", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Model);

/// Verdict choices for hooks that do not support transforms.
#[derive(Clone, Debug)]
pub enum NonTransformVerdict {
    AllowVerdict(Box<AllowVerdict>),
    DenyVerdict(Box<DenyVerdict>),
}

impl From<AllowVerdict> for NonTransformVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::AllowVerdict(Box::new(value))
    }
}

impl From<DenyVerdict> for NonTransformVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::DenyVerdict(Box::new(value))
    }
}

impl Wire for NonTransformVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("decision")? {
            Tag::Text(value) if value == "allow" => {
                AllowVerdict::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "deny" => DenyVerdict::from_object(object).map(Self::from),
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AllowVerdict(value) => value.encode(serializer, budget),
            Self::DenyVerdict(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(NonTransformVerdict);

/// Values of the on_approval knob (§7.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OnApproval {
    Resume,
    Stop,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for OnApproval {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "resume" => Ok(Self::Resume),
            "stop" => Ok(Self::Stop),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Resume => "resume",
            Self::Stop => "stop",
            Self::Other(value) => value,
        })
    }
}

json_serde!(OnApproval);

/// The failure posture (§6.3.1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OnError {
    Continue,
    Deny,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for OnError {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "continue" => Ok(Self::Continue),
            "deny" => Ok(Self::Deny),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Continue => "continue",
            Self::Deny => "deny",
            Self::Other(value) => value,
        })
    }
}

json_serde!(OnError);

/// An interception point in a value position (§4.5): any string validates.
/// Request and record discriminators use the closed InterceptionPoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OpenInterceptionPoint {
    AgentShutdown,
    AgentStartup,
    Input,
    Output,
    PostModelCall,
    PostToolCall,
    PreModelCall,
    PreToolCall,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for OpenInterceptionPoint {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "agent_shutdown" => Ok(Self::AgentShutdown),
            "agent_startup" => Ok(Self::AgentStartup),
            "input" => Ok(Self::Input),
            "output" => Ok(Self::Output),
            "post_model_call" => Ok(Self::PostModelCall),
            "post_tool_call" => Ok(Self::PostToolCall),
            "pre_model_call" => Ok(Self::PreModelCall),
            "pre_tool_call" => Ok(Self::PreToolCall),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::AgentShutdown => "agent_shutdown",
            Self::AgentStartup => "agent_startup",
            Self::Input => "input",
            Self::Output => "output",
            Self::PostModelCall => "post_model_call",
            Self::PostToolCall => "post_tool_call",
            Self::PreModelCall => "pre_model_call",
            Self::PreToolCall => "pre_tool_call",
            Self::Other(value) => value,
        })
    }
}

json_serde!(OpenInterceptionPoint);

/// Conditional payload of output (§4.2).
#[derive(Clone, Debug)]
pub struct Output {
    pub content: Json,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Output {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            content: object.required("content")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Output {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["content"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("content", &Checked(&self.content, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Output);

/// The request at output: output is required (§4.2).
#[derive(Clone, Debug)]
pub struct OutputContext {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralOutput,
    pub output: Output,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            output: object.required("output")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for OutputContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "output",
                "spec",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("output", &Checked(&self.output, budget))?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(OutputContext);

/// output response.
#[derive(Clone, Debug)]
pub struct OutputHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: OutputHookResponseVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for OutputHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(OutputHookResponse);

#[derive(Clone, Debug)]
pub enum OutputHookResponseVerdict {
    AllowVerdict(Box<AllowVerdict>),
    DenyVerdict(Box<DenyVerdict>),
    TransformVerdictOutputHookTransform(Box<TransformVerdictOutputHookTransform>),
}

impl From<AllowVerdict> for OutputHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::AllowVerdict(Box::new(value))
    }
}

impl From<DenyVerdict> for OutputHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::DenyVerdict(Box::new(value))
    }
}

impl From<TransformVerdictOutputHookTransform> for OutputHookResponseVerdict {
    fn from(value: TransformVerdictOutputHookTransform) -> Self {
        Self::TransformVerdictOutputHookTransform(Box::new(value))
    }
}

impl Wire for OutputHookResponseVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("decision")? {
            Tag::Text(value) if value == "allow" => {
                AllowVerdict::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "deny" => DenyVerdict::from_object(object).map(Self::from),
            Tag::Text(value) if value == "transform" => {
                TransformVerdictOutputHookTransform::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AllowVerdict(value) => value.encode(serializer, budget),
            Self::DenyVerdict(value) => value.encode(serializer, budget),
            Self::TransformVerdictOutputHookTransform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(OutputHookResponseVerdict);

/// Replaces the complete output payload.
#[derive(Clone, Debug)]
pub struct OutputHookTransform {
    pub output: Output,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            output: object.required("output")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for OutputHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["output"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("output", &Checked(&self.output, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(OutputHookTransform);

/// Candidate request at output; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct OutputRequest {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralOutput,
    pub output: Output,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            output: object.required("output")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for OutputRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "output",
                "spec",
                "timestamp",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("output", &Checked(&self.output, budget))?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(OutputRequest);

/// The request at post_model_call: model and response are required (§4.2).
#[derive(Clone, Debug)]
pub struct PostModelCallContext {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPostModelCall,
    pub model: Model,
    pub request_id: Option<String>,
    pub response: Response,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    pub usage: Option<Usage>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelCallContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            model: object.required("model")?,
            request_id: object.optional("request_id")?,
            response: object.required("response")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            usage: object.optional("usage")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostModelCallContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "model",
                "request_id",
                "response",
                "spec",
                "timestamp",
                "trace",
                "usage",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("model", &Checked(&self.model, budget))?;
        if let Some(value) = &self.request_id {
            map.serialize_entry("request_id", &Checked(value, budget))?;
        }
        map.serialize_entry("response", &Checked(&self.response, budget))?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        if let Some(value) = &self.usage {
            map.serialize_entry("usage", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostModelCallContext);

/// Candidate request at post_model_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct PostModelCallRequest {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPostModelCall,
    pub model: Model,
    pub request_id: Option<String>,
    pub response: Response,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    pub usage: Option<Usage>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelCallRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            model: object.required("model")?,
            request_id: object.optional("request_id")?,
            response: object.required("response")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            usage: object.optional("usage")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostModelCallRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "model",
                "request_id",
                "response",
                "spec",
                "timestamp",
                "trace",
                "usage",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("model", &Checked(&self.model, budget))?;
        if let Some(value) = &self.request_id {
            map.serialize_entry("request_id", &Checked(value, budget))?;
        }
        map.serialize_entry("response", &Checked(&self.response, budget))?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        if let Some(value) = &self.usage {
            map.serialize_entry("usage", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostModelCallRequest);

/// post_model_call response.
#[derive(Clone, Debug)]
pub struct PostModelHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: PostModelHookResponseVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostModelHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostModelHookResponse);

#[derive(Clone, Debug)]
pub enum PostModelHookResponseVerdict {
    AllowVerdict(Box<AllowVerdict>),
    DenyVerdict(Box<DenyVerdict>),
    TransformVerdictPostModelHookTransform(Box<TransformVerdictPostModelHookTransform>),
}

impl From<AllowVerdict> for PostModelHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::AllowVerdict(Box::new(value))
    }
}

impl From<DenyVerdict> for PostModelHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::DenyVerdict(Box::new(value))
    }
}

impl From<TransformVerdictPostModelHookTransform> for PostModelHookResponseVerdict {
    fn from(value: TransformVerdictPostModelHookTransform) -> Self {
        Self::TransformVerdictPostModelHookTransform(Box::new(value))
    }
}

impl Wire for PostModelHookResponseVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("decision")? {
            Tag::Text(value) if value == "allow" => {
                AllowVerdict::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "deny" => DenyVerdict::from_object(object).map(Self::from),
            Tag::Text(value) if value == "transform" => {
                TransformVerdictPostModelHookTransform::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AllowVerdict(value) => value.encode(serializer, budget),
            Self::DenyVerdict(value) => value.encode(serializer, budget),
            Self::TransformVerdictPostModelHookTransform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PostModelHookResponseVerdict);

/// Replaces the complete model response payload.
#[derive(Clone, Debug)]
pub struct PostModelHookTransform {
    pub response: Response,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            response: object.required("response")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostModelHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["response"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("response", &Checked(&self.response, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostModelHookTransform);

/// The request at post_tool_call: tool_call and tool_result are required (§4.2).
#[derive(Clone, Debug)]
pub struct PostToolCallContext {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPostToolCall,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    pub tool_call: ToolCall,
    pub tool_result: ToolResult,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolCallContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            tool_call: object.required("tool_call")?,
            tool_result: object.required("tool_result")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostToolCallContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "spec",
                "timestamp",
                "tool_call",
                "tool_result",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        map.serialize_entry("tool_call", &Checked(&self.tool_call, budget))?;
        map.serialize_entry("tool_result", &Checked(&self.tool_result, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostToolCallContext);

/// Candidate request at post_tool_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct PostToolCallRequest {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPostToolCall,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    pub tool_call: ToolCall,
    pub tool_result: ToolResult,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolCallRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            tool_call: object.required("tool_call")?,
            tool_result: object.required("tool_result")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostToolCallRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "spec",
                "timestamp",
                "tool_call",
                "tool_result",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        map.serialize_entry("tool_call", &Checked(&self.tool_call, budget))?;
        map.serialize_entry("tool_result", &Checked(&self.tool_result, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostToolCallRequest);

/// post_tool_call response.
#[derive(Clone, Debug)]
pub struct PostToolHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: PostToolHookResponseVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostToolHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostToolHookResponse);

#[derive(Clone, Debug)]
pub enum PostToolHookResponseVerdict {
    AllowVerdict(Box<AllowVerdict>),
    DenyVerdict(Box<DenyVerdict>),
    TransformVerdictPostToolHookTransform(Box<TransformVerdictPostToolHookTransform>),
}

impl From<AllowVerdict> for PostToolHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::AllowVerdict(Box::new(value))
    }
}

impl From<DenyVerdict> for PostToolHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::DenyVerdict(Box::new(value))
    }
}

impl From<TransformVerdictPostToolHookTransform> for PostToolHookResponseVerdict {
    fn from(value: TransformVerdictPostToolHookTransform) -> Self {
        Self::TransformVerdictPostToolHookTransform(Box::new(value))
    }
}

impl Wire for PostToolHookResponseVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("decision")? {
            Tag::Text(value) if value == "allow" => {
                AllowVerdict::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "deny" => DenyVerdict::from_object(object).map(Self::from),
            Tag::Text(value) if value == "transform" => {
                TransformVerdictPostToolHookTransform::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AllowVerdict(value) => value.encode(serializer, budget),
            Self::DenyVerdict(value) => value.encode(serializer, budget),
            Self::TransformVerdictPostToolHookTransform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PostToolHookResponseVerdict);

/// Replaces only the value of the tool result.
#[derive(Clone, Debug)]
pub struct PostToolHookTransform {
    pub value: Json,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            value: object.required("value")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostToolHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["value"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("value", &Checked(&self.value, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostToolHookTransform);

#[derive(Clone, Debug)]
pub struct PostureConfig {
    /// §13.1. Must equal the posture the host's code implements.
    pub tool_seam_host_error: Option<ToolSeamHostError>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostureConfig {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            tool_seam_host_error: object.optional("tool_seam_host_error")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostureConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["tool_seam_host_error"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.tool_seam_host_error {
            map.serialize_entry("tool_seam_host_error", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostureConfig);

/// The request at pre_model_call: model and messages are required (§4.2).
#[derive(Clone, Debug)]
pub struct PreModelCallContext {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPreModelCall,
    pub messages: Vec<Message>,
    pub model: Model,
    pub request_id: Option<String>,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    pub tools: Option<Vec<ToolDecl>>,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelCallContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            messages: object.required("messages")?,
            model: object.required("model")?,
            request_id: object.optional("request_id")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            tools: object.optional("tools")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreModelCallContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "messages",
                "model",
                "request_id",
                "spec",
                "timestamp",
                "tools",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("messages", &Checked(&self.messages, budget))?;
        map.serialize_entry("model", &Checked(&self.model, budget))?;
        if let Some(value) = &self.request_id {
            map.serialize_entry("request_id", &Checked(value, budget))?;
        }
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.tools {
            map.serialize_entry("tools", &Checked(value, budget))?;
        }
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreModelCallContext);

/// Candidate request at pre_model_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct PreModelCallRequest {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPreModelCall,
    pub messages: Vec<Message>,
    pub model: Model,
    pub request_id: Option<String>,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    pub tools: Option<Vec<ToolDecl>>,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelCallRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            messages: object.required("messages")?,
            model: object.required("model")?,
            request_id: object.optional("request_id")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            tools: object.optional("tools")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreModelCallRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "messages",
                "model",
                "request_id",
                "spec",
                "timestamp",
                "tools",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("messages", &Checked(&self.messages, budget))?;
        map.serialize_entry("model", &Checked(&self.model, budget))?;
        if let Some(value) = &self.request_id {
            map.serialize_entry("request_id", &Checked(value, budget))?;
        }
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.tools {
            map.serialize_entry("tools", &Checked(value, budget))?;
        }
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreModelCallRequest);

/// pre_model_call response.
#[derive(Clone, Debug)]
pub struct PreModelHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: PreModelHookResponseVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreModelHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreModelHookResponse);

#[derive(Clone, Debug)]
pub enum PreModelHookResponseVerdict {
    AllowVerdict(Box<AllowVerdict>),
    DenyVerdict(Box<DenyVerdict>),
    TransformVerdictPreModelHookTransform(Box<TransformVerdictPreModelHookTransform>),
}

impl From<AllowVerdict> for PreModelHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::AllowVerdict(Box::new(value))
    }
}

impl From<DenyVerdict> for PreModelHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::DenyVerdict(Box::new(value))
    }
}

impl From<TransformVerdictPreModelHookTransform> for PreModelHookResponseVerdict {
    fn from(value: TransformVerdictPreModelHookTransform) -> Self {
        Self::TransformVerdictPreModelHookTransform(Box::new(value))
    }
}

impl Wire for PreModelHookResponseVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("decision")? {
            Tag::Text(value) if value == "allow" => {
                AllowVerdict::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "deny" => DenyVerdict::from_object(object).map(Self::from),
            Tag::Text(value) if value == "transform" => {
                TransformVerdictPreModelHookTransform::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AllowVerdict(value) => value.encode(serializer, budget),
            Self::DenyVerdict(value) => value.encode(serializer, budget),
            Self::TransformVerdictPreModelHookTransform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PreModelHookResponseVerdict);

/// Replaces the complete model-message array.
#[derive(Clone, Debug)]
pub struct PreModelHookTransform {
    pub messages: Vec<Message>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            messages: object.required("messages")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreModelHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["messages"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("messages", &Checked(&self.messages, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreModelHookTransform);

/// The request at pre_tool_call: tool_call is required (§4.2).
#[derive(Clone, Debug)]
pub struct PreToolCallContext {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPreToolCall,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    pub tool_call: ToolCall,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolCallContext {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            tool_call: object.required("tool_call")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreToolCallContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "spec",
                "timestamp",
                "tool_call",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        map.serialize_entry("tool_call", &Checked(&self.tool_call, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreToolCallContext);

/// Candidate request at pre_tool_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug)]
pub struct PreToolCallRequest {
    pub extensions: Option<Extensions>,
    pub interception_point: LiteralPreToolCall,
    /// This version's wire string (§4.1). A released version's contexts
    /// carry that version's own string, agent-hooks/<major>.<minor>.
    pub spec: LiteralEncodedX61X67X65X6eX74X2dX68X6fX6fX6bX73X2fX64X72X61X66X74Value,
    pub timestamp: PayloadTimestamp,
    pub tool_call: ToolCall,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<AgentStartupContextTrace>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolCallRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            interception_point: object.required("interception_point")?,
            spec: object.required("spec")?,
            timestamp: object.required("timestamp")?,
            tool_call: object.required("tool_call")?,
            trace: object.optional("trace")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreToolCallRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "extensions",
                "interception_point",
                "spec",
                "timestamp",
                "tool_call",
                "trace",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("spec", &Checked(&self.spec, budget))?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        map.serialize_entry("tool_call", &Checked(&self.tool_call, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreToolCallRequest);

/// pre_tool_call response.
#[derive(Clone, Debug)]
pub struct PreToolHookResponse {
    pub extensions: Option<Extensions>,
    pub verdict: PreToolHookResponseVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolHookResponse {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            extensions: object.optional("extensions")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreToolHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["extensions", "verdict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreToolHookResponse);

#[derive(Clone, Debug)]
pub enum PreToolHookResponseVerdict {
    AllowVerdict(Box<AllowVerdict>),
    DenyVerdict(Box<DenyVerdict>),
    TransformVerdictPreToolHookTransform(Box<TransformVerdictPreToolHookTransform>),
}

impl From<AllowVerdict> for PreToolHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::AllowVerdict(Box::new(value))
    }
}

impl From<DenyVerdict> for PreToolHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::DenyVerdict(Box::new(value))
    }
}

impl From<TransformVerdictPreToolHookTransform> for PreToolHookResponseVerdict {
    fn from(value: TransformVerdictPreToolHookTransform) -> Self {
        Self::TransformVerdictPreToolHookTransform(Box::new(value))
    }
}

impl Wire for PreToolHookResponseVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("decision")? {
            Tag::Text(value) if value == "allow" => {
                AllowVerdict::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "deny" => DenyVerdict::from_object(object).map(Self::from),
            Tag::Text(value) if value == "transform" => {
                TransformVerdictPreToolHookTransform::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AllowVerdict(value) => value.encode(serializer, budget),
            Self::DenyVerdict(value) => value.encode(serializer, budget),
            Self::TransformVerdictPreToolHookTransform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PreToolHookResponseVerdict);

/// Replaces the complete tool args for the pre-tool hook.
#[derive(Clone, Debug)]
pub struct PreToolHookTransform {
    pub args: JsonObject,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            args: object.required("args")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreToolHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["args"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("args", &Checked(&self.args, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreToolHookTransform);

/// Profiles and the knob values supported under each (§13.1). Only the knobs a
/// profile consults may appear; an absent knob member means the §7.2 default
/// value only.
#[derive(Clone, Debug)]
pub struct ProfileSupport {
    pub parallel_strictest: Option<StrictestSupport>,
    pub parallel_unanimous: Option<UnanimousSupport>,
    pub sequential_first_deny: Option<FirstDenySupport>,
    pub sequential_run_all: Option<RunAllSupport>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ProfileSupport {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            parallel_strictest: object.optional("parallel/strictest")?,
            parallel_unanimous: object.optional("parallel/unanimous")?,
            sequential_first_deny: object.optional("sequential/first_deny")?,
            sequential_run_all: object.optional("sequential/run_all")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ProfileSupport {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "parallel/strictest",
                "parallel/unanimous",
                "sequential/first_deny",
                "sequential/run_all",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.parallel_strictest {
            map.serialize_entry("parallel/strictest", &Checked(value, budget))?;
        }
        if let Some(value) = &self.parallel_unanimous {
            map.serialize_entry("parallel/unanimous", &Checked(value, budget))?;
        }
        if let Some(value) = &self.sequential_first_deny {
            map.serialize_entry("sequential/first_deny", &Checked(value, budget))?;
        }
        if let Some(value) = &self.sequential_run_all {
            map.serialize_entry("sequential/run_all", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ProfileSupport);

#[derive(Clone, Debug)]
pub struct RecordsConfig {
    /// In-memory record buffer bound; null (the default) is unbounded. The maximum
    /// is 2^53 - 1 so the resolved document always canonicalises (§4.4).
    pub max_buffered: Option<Option<Integer>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl RecordsConfig {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            max_buffered: object.optional("max_buffered")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for RecordsConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["max_buffered"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.max_buffered {
            map.serialize_entry("max_buffered", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(RecordsConfig);

/// Grammar of a registered name: provider, resolver, redactor or binding id.
#[derive(Clone, Debug)]
pub struct Reference(pub String);

impl Wire for Reference {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        <String>::decode(raw).map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(Reference);

/// reject: the resolver keeps a deny.
#[derive(Clone, Debug)]
pub struct RejectResolution {
    /// MUST equal the request's context_identity byte for byte (echo rule, §9);
    /// null echoes as null.
    pub context_identity: Option<String>,
    pub outcome: LiteralReject,
    pub verdict: DenyVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl RejectResolution {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            context_identity: object.required("context_identity")?,
            outcome: object.required("outcome")?,
            verdict: object.required("verdict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for RejectResolution {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["context_identity", "outcome", "verdict"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("context_identity", &Checked(&self.context_identity, budget))?;
        map.serialize_entry("outcome", &Checked(&self.outcome, budget))?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(RejectResolution);

/// Consultation outcomes a record names (§7.6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolvedBy {
    Approval,
    Rejection,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for ResolvedBy {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "approval" => Ok(Self::Approval),
            "rejection" => Ok(Self::Rejection),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Approval => "approval",
            Self::Rejection => "rejection",
            Self::Other(value) => value,
        })
    }
}

json_serde!(ResolvedBy);

/// Conditional payload of post_model_call (§4.2).
#[derive(Clone, Debug)]
pub struct Response {
    pub content: Json,
    pub finish_reason: String,
    pub tool_calls: Vec<ToolCallRequest>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Response {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            content: object.required("content")?,
            finish_reason: object.required("finish_reason")?,
            tool_calls: object.required("tool_calls")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Response {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["content", "finish_reason", "tool_calls"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("content", &Checked(&self.content, budget))?;
        map.serialize_entry("finish_reason", &Checked(&self.finish_reason, budget))?;
        map.serialize_entry("tool_calls", &Checked(&self.tool_calls, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Response);

#[derive(Clone, Debug)]
pub struct RunAllSupport {
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl RunAllSupport {
    fn from_object(object: Object) -> WireResult<Self> {
        Ok(Self {
            additional: object.additional()?,
        })
    }
}

impl Wire for RunAllSupport {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(RunAllSupport);

#[derive(Clone, Debug)]
pub struct StrictestSupport {
    pub on_transform_conflict: Option<Vec<ConflictResolution>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl StrictestSupport {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            on_transform_conflict: object.optional("on_transform_conflict")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for StrictestSupport {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["on_transform_conflict"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.on_transform_conflict {
            map.serialize_entry("on_transform_conflict", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(StrictestSupport);

/// The host_error reasons a continue posture may substitute for (§6.3.1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SubstitutedFor {
    InterceptorFailed,
    InterceptorTimeout,
    VerdictInvalid,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for SubstitutedFor {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "host_error:interceptor_failed" => Ok(Self::InterceptorFailed),
            "host_error:interceptor_timeout" => Ok(Self::InterceptorTimeout),
            "host_error:verdict_invalid" => Ok(Self::VerdictInvalid),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::InterceptorFailed => "host_error:interceptor_failed",
            Self::InterceptorTimeout => "host_error:interceptor_timeout",
            Self::VerdictInvalid => "host_error:verdict_invalid",
            Self::Other(value) => value,
        })
    }
}

json_serde!(SubstitutedFor);

/// Conditional payload of agent_shutdown (§4.2).
#[derive(Clone, Debug)]
pub struct Summary {
    pub duration_seconds: Option<f64>,
    pub errors: Option<Integer>,
    pub reason: SummaryReason,
    pub tool_calls: Option<Integer>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Summary {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            duration_seconds: object.optional("duration_seconds")?,
            errors: object.optional("errors")?,
            reason: object.required("reason")?,
            tool_calls: object.optional("tool_calls")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Summary {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["duration_seconds", "errors", "reason", "tool_calls"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.duration_seconds {
            map.serialize_entry("duration_seconds", &Checked(value, budget))?;
        }
        if let Some(value) = &self.errors {
            map.serialize_entry("errors", &Checked(value, budget))?;
        }
        map.serialize_entry("reason", &Checked(&self.reason, budget))?;
        if let Some(value) = &self.tool_calls {
            map.serialize_entry("tool_calls", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Summary);

/// Why the agent stopped (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SummaryReason {
    Cancelled,
    Completed,
    Error,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for SummaryReason {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "cancelled" => Ok(Self::Cancelled),
            "completed" => Ok(Self::Completed),
            "error" => Ok(Self::Error),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Cancelled => "cancelled",
            Self::Completed => "completed",
            Self::Error => "error",
            Self::Other(value) => value,
        })
    }
}

json_serde!(SummaryReason);

/// The declared surface (§13.1) in file form, by output posture.
#[derive(Clone, Debug)]
pub enum Surface {
    BufferedSurface(Box<BufferedSurface>),
    UnbufferedSurface(Box<UnbufferedSurface>),
}

impl From<BufferedSurface> for Surface {
    fn from(value: BufferedSurface) -> Self {
        Self::BufferedSurface(Box::new(value))
    }
}

impl From<UnbufferedSurface> for Surface {
    fn from(value: UnbufferedSurface) -> Self {
        Self::UnbufferedSurface(Box::new(value))
    }
}

impl Wire for Surface {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("buffered_output")? {
            Tag::Missing => BufferedSurface::from_object(object).map(Self::from),
            Tag::Boolean(true) => BufferedSurface::from_object(object).map(Self::from),
            Tag::Boolean(false) => UnbufferedSurface::from_object(object).map(Self::from),
            _ => Err(WireError("unknown draft contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::BufferedSurface(value) => value.encode(serializer, budget),
            Self::UnbufferedSurface(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(Surface);

/// A bound in milliseconds; null is unbounded.
#[derive(Clone, Debug)]
pub struct TimeoutMs(pub Option<BoundedTimeoutMs>);

impl Wire for TimeoutMs {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        <Option<BoundedTimeoutMs>>::decode(raw).map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(TimeoutMs);

#[derive(Clone, Debug)]
pub struct TimeoutsConfig {
    /// §9 resolver bound; defaults to the value of interceptor_ms.
    pub approval_resolver_ms: Option<TimeoutMs>,
    /// §7 interceptor bound; default 5000. null means unbounded and must be written out.
    pub interceptor_ms: Option<TimeoutMs>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TimeoutsConfig {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            approval_resolver_ms: object.optional("approval_resolver_ms")?,
            interceptor_ms: object.optional("interceptor_ms")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for TimeoutsConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["approval_resolver_ms", "interceptor_ms"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.approval_resolver_ms {
            map.serialize_entry("approval_resolver_ms", &Checked(value, budget))?;
        }
        if let Some(value) = &self.interceptor_ms {
            map.serialize_entry("interceptor_ms", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TimeoutsConfig);

/// Conditional payload of pre_tool_call and post_tool_call (§4.2).
#[derive(Clone, Debug)]
pub struct ToolCall {
    pub args: JsonObject,
    pub content_hash: Option<String>,
    pub id: String,
    pub name: String,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolCall {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            args: object.required("args")?,
            content_hash: object.optional("content_hash")?,
            id: object.required("id")?,
            name: object.required("name")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ToolCall {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["args", "content_hash", "id", "name"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("args", &Checked(&self.args, budget))?;
        if let Some(value) = &self.content_hash {
            map.serialize_entry("content_hash", &Checked(value, budget))?;
        }
        map.serialize_entry("id", &Checked(&self.id, budget))?;
        map.serialize_entry("name", &Checked(&self.name, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ToolCall);

/// One tool call the model asked for (§4.2).
#[derive(Clone, Debug)]
pub struct ToolCallRequest {
    pub args: JsonObject,
    pub id: Option<String>,
    pub name: String,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolCallRequest {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            args: object.required("args")?,
            id: object.optional("id")?,
            name: object.required("name")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ToolCallRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["args", "id", "name"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("args", &Checked(&self.args, budget))?;
        if let Some(value) = &self.id {
            map.serialize_entry("id", &Checked(value, budget))?;
        }
        map.serialize_entry("name", &Checked(&self.name, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ToolCallRequest);

/// One declared tool (§4.3).
#[derive(Clone, Debug)]
pub struct ToolDecl {
    pub description: Option<String>,
    pub name: String,
    pub schema: Option<JsonObject>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolDecl {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            description: object.optional("description")?,
            name: object.required("name")?,
            schema: object.optional("schema")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ToolDecl {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["description", "name", "schema"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.description {
            map.serialize_entry("description", &Checked(value, budget))?;
        }
        map.serialize_entry("name", &Checked(&self.name, budget))?;
        if let Some(value) = &self.schema {
            map.serialize_entry("schema", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ToolDecl);

/// Conditional payload of post_tool_call (§4.2).
#[derive(Clone, Debug)]
pub struct ToolResult {
    pub duration_ms: Option<f64>,
    pub is_error: bool,
    pub value: Json,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolResult {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            duration_ms: object.optional("duration_ms")?,
            is_error: object.required("is_error")?,
            value: object.required("value")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ToolResult {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["duration_ms", "is_error", "value"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.duration_ms {
            map.serialize_entry("duration_ms", &Checked(value, budget))?;
        }
        map.serialize_entry("is_error", &Checked(&self.is_error, budget))?;
        map.serialize_entry("value", &Checked(&self.value, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ToolResult);

/// The tool-seam posture a host implements (§13.1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ToolSeamHostError {
    Continue,
    Terminate,
    /// An unrecognized wire value.
    Other(String),
}

impl Wire for ToolSeamHostError {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let value = String::decode(raw)?;
        match value.as_str() {
            "continue" => Ok(Self::Continue),
            "terminate" => Ok(Self::Terminate),
            _ => Ok(Self::Other(value)),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Continue => "continue",
            Self::Terminate => "terminate",
            Self::Other(value) => value,
        })
    }
}

json_serde!(ToolSeamHostError);

/// W3C Trace Context identifiers echoed from the context's optional trace block
/// (§4.5, §10.3).
#[derive(Clone, Debug)]
pub struct Trace {
    pub span_id: Option<String>,
    pub trace_id: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Trace {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            span_id: object.optional("span_id")?,
            trace_id: object.optional("trace_id")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Trace {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["span_id", "trace_id"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.span_id {
            map.serialize_entry("span_id", &Checked(value, budget))?;
        }
        if let Some(value) = &self.trace_id {
            map.serialize_entry("trace_id", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Trace);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug)]
pub struct TransformVerdictInputHookTransform {
    pub decision: LiteralTransform,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: InputHookTransform,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TransformVerdictInputHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for TransformVerdictInputHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "transform",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TransformVerdictInputHookTransform);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug)]
pub struct TransformVerdictOutputHookTransform {
    pub decision: LiteralTransform,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: OutputHookTransform,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TransformVerdictOutputHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for TransformVerdictOutputHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "transform",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TransformVerdictOutputHookTransform);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug)]
pub struct TransformVerdictPostModelHookTransform {
    pub decision: LiteralTransform,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PostModelHookTransform,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TransformVerdictPostModelHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for TransformVerdictPostModelHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "transform",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TransformVerdictPostModelHookTransform);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug)]
pub struct TransformVerdictPostToolHookTransform {
    pub decision: LiteralTransform,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PostToolHookTransform,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TransformVerdictPostToolHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for TransformVerdictPostToolHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "transform",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TransformVerdictPostToolHookTransform);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug)]
pub struct TransformVerdictPreModelHookTransform {
    pub decision: LiteralTransform,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PreModelHookTransform,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TransformVerdictPreModelHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for TransformVerdictPreModelHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "transform",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TransformVerdictPreModelHookTransform);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug)]
pub struct TransformVerdictPreToolHookTransform {
    pub decision: LiteralTransform,
    pub evidence: Option<Evidence>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PreToolHookTransform,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TransformVerdictPreToolHookTransform {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for TransformVerdictPreToolHookTransform {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "transform",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TransformVerdictPreToolHookTransform);

#[derive(Clone, Debug)]
pub struct UnanimousSupport {
    pub on_disagreement: Option<Vec<ConflictResolution>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl UnanimousSupport {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            on_disagreement: object.optional("on_disagreement")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for UnanimousSupport {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["on_disagreement"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.on_disagreement {
            map.serialize_entry("on_disagreement", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(UnanimousSupport);

/// The surface of a host that streams output (§12.1a): buffered_output is
/// written as false and exposure_bound is present.
#[derive(Clone, Debug)]
pub struct UnbufferedSurface {
    /// §12.1a. false must be declared explicitly and requires exposure_bound.
    pub buffered_output: LiteralFalse,
    pub capabilities: Option<Vec<Capability>>,
    /// §12.1a. Present iff buffered_output is false.
    pub exposure_bound: String,
    /// Points the host emits; always includes agent_startup, input, output and
    /// agent_shutdown (§3.2), and omits the model or tool points only in pairs.
    pub interception_points: Option<Vec<OpenInterceptionPoint>>,
    pub profiles: Option<ProfileSupport>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl UnbufferedSurface {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            buffered_output: object.required("buffered_output")?,
            capabilities: object.optional("capabilities")?,
            exposure_bound: object.required("exposure_bound")?,
            interception_points: object.optional("interception_points")?,
            profiles: object.optional("profiles")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for UnbufferedSurface {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "buffered_output",
                "capabilities",
                "exposure_bound",
                "interception_points",
                "profiles",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("buffered_output", &Checked(&self.buffered_output, budget))?;
        if let Some(value) = &self.capabilities {
            map.serialize_entry("capabilities", &Checked(value, budget))?;
        }
        map.serialize_entry("exposure_bound", &Checked(&self.exposure_bound, budget))?;
        if let Some(value) = &self.interception_points {
            map.serialize_entry("interception_points", &Checked(value, budget))?;
        }
        if let Some(value) = &self.profiles {
            map.serialize_entry("profiles", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(UnbufferedSurface);

/// unresolved: no decision; the deny stands and no verdict is carried.
/// A `verdict` member, even null, is invalid here despite openness (§4.5).
#[derive(Clone, Debug)]
pub struct UnresolvedResolution {
    /// MUST equal the request's context_identity byte for byte (echo rule, §9);
    /// null echoes as null.
    pub context_identity: Option<String>,
    pub outcome: LiteralUnresolved,
    /// Additional wire members, excluding the model's declared and prohibited keys.
    pub additional: BTreeMap<String, Json>,
}

impl UnresolvedResolution {
    fn from_object(mut object: Object) -> WireResult<Self> {
        object.check_additional(Some(&["verdict"]))?;
        Ok(Self {
            context_identity: object.required("context_identity")?,
            outcome: object.required("outcome")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for UnresolvedResolution {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["context_identity", "outcome", "verdict"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("context_identity", &Checked(&self.context_identity, budget))?;
        map.serialize_entry("outcome", &Checked(&self.outcome, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(UnresolvedResolution);

/// Token usage of a model call (§4.3).
#[derive(Clone, Debug)]
pub struct Usage {
    pub completion_tokens: Option<Integer>,
    pub prompt_tokens: Option<Integer>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Usage {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            completion_tokens: object.optional("completion_tokens")?,
            prompt_tokens: object.optional("prompt_tokens")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Usage {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["completion_tokens", "prompt_tokens"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.completion_tokens {
            map.serialize_entry("completion_tokens", &Checked(value, budget))?;
        }
        if let Some(value) = &self.prompt_tokens {
            map.serialize_entry("prompt_tokens", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Usage);

/// A payload-free projection of the combined verdict (§10.3): transform
/// details are omitted, approval members stripped, messages truncated to
/// 256 UTF-8 bytes.
/// warnings[].reason may carry host_warning:control_failed (§6.3.1, §11.1).
#[derive(Clone, Debug)]
pub struct VerdictProjection {
    pub approval: Option<ApprovalPresence>,
    pub decision: Decision,
    pub evidence: Option<Evidence>,
    pub message: Option<String>,
    /// Known host-synthesized values are listed by HostErrorReason (§11);
    /// interceptor-defined reasons remain open strings.
    pub reason: Option<String>,
    pub result_labels: Option<Vec<String>>,
    pub warnings: Option<Vec<WarningProjection>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl VerdictProjection {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            approval: object.optional("approval")?,
            decision: object.required("decision")?,
            evidence: object.optional("evidence")?,
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            result_labels: object.optional("result_labels")?,
            warnings: object.optional("warnings")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for VerdictProjection {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "approval",
                "decision",
                "evidence",
                "message",
                "reason",
                "result_labels",
                "warnings",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.approval {
            map.serialize_entry("approval", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(VerdictProjection);

/// Payload-free summary of one interceptor's verdict (§10.3).
#[derive(Clone, Debug)]
pub struct VerdictSlot {
    pub decision: Decision,
    pub index: Integer,
    /// Host-chosen payload-free registration identifier for the interceptor at index (§10.3).
    pub name: Option<String>,
    pub reason: Option<String>,
    /// Present iff this slot's verdict is the allow the host substituted under
    /// on_error: continue (§6.3.1): the host_error reason the §6.3 deny would have
    /// carried. The entry's decision is allow and reason is absent.
    pub substituted_for: Option<SubstitutedFor>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl VerdictSlot {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            index: object.required("index")?,
            name: object.optional("name")?,
            reason: object.optional("reason")?,
            substituted_for: object.optional("substituted_for")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for VerdictSlot {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["decision", "index", "name", "reason", "substituted_for"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        map.serialize_entry("index", &Checked(&self.index, budget))?;
        if let Some(value) = &self.name {
            map.serialize_entry("name", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.substituted_for {
            map.serialize_entry("substituted_for", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(VerdictSlot);

/// Named URIs an auditor MAY consult. Hosts MUST NOT dereference automatically (§14).
#[derive(Clone, Debug)]
pub struct VerificationPointers(pub BTreeMap<String, String>);

impl Wire for VerificationPointers {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        <BTreeMap<String, String>>::decode(raw).map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(VerificationPointers);

/// A recorded concern that does not affect control flow (§5.1).
#[derive(Clone, Debug)]
pub struct Warning {
    pub message: Option<String>,
    /// Interceptor-supplied warning identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11) and host_warning: for host-synthesized
    /// warnings (§11.1); an interceptor warning with either prefix fails §5
    /// validation.
    pub reason: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Warning {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Warning {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["message", "reason"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Warning);

/// Warning metadata retained in a payload-free record projection.
#[derive(Clone, Debug)]
pub struct WarningProjection {
    pub message: Option<String>,
    pub reason: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl WarningProjection {
    fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            message: object.optional("message")?,
            reason: object.optional("reason")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for WarningProjection {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["message", "reason"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(WarningProjection);

/// Context timestamp whose original wire spelling contributes to payload identity.
#[derive(Clone, Debug)]
pub struct PayloadTimestamp(pub String);

impl Wire for PayloadTimestamp {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        <String>::decode(raw).map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(PayloadTimestamp);

/// Host-to-resolver consultation for a liftable deny (§9).
#[async_trait::async_trait]
pub trait ApprovalResolver: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Resolve a liftable deny, echoing the request's context_identity.
    /// The host consults this seam only as prescribed by §7.4–§7.6 and §9,
    /// never at agent_shutdown or in evaluate_only mode. The host validates the
    /// resolution; invalid resolutions yield host_error:verdict_invalid (§9).
    async fn resolve(&self, request: ApprovalRequest) -> Result<ApprovalResolution, Self::Error>;
}

#[async_trait::async_trait]
pub trait AgentShutdownHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate agent_shutdown after the last output or on abnormal termination (§3, §4.2).
    async fn agent_shutdown(
        &self,
        request: AgentShutdownRequest,
    ) -> Result<AgentShutdownHookResponse, Self::Error>;
}

#[async_trait::async_trait]
pub trait AgentStartupHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate agent_startup before the session's first input (§3, §4.2).
    async fn agent_startup(
        &self,
        request: AgentStartupRequest,
    ) -> Result<AgentStartupHookResponse, Self::Error>;
}

#[async_trait::async_trait]
pub trait InputHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate input before it enters the agent loop (§3, §4.2).
    async fn input(&self, request: InputRequest) -> Result<InputHookResponse, Self::Error>;
}

#[async_trait::async_trait]
pub trait OutputHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate output before delivering it to the caller (§3, §4.2).
    async fn output(&self, request: OutputRequest) -> Result<OutputHookResponse, Self::Error>;
}

#[async_trait::async_trait]
pub trait PostModelCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate post_model_call before consuming the model response (§3, §4.2).
    async fn post_model_call(
        &self,
        request: PostModelCallRequest,
    ) -> Result<PostModelHookResponse, Self::Error>;
}

#[async_trait::async_trait]
pub trait PostToolCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate post_tool_call before consuming the tool result (§3, §4.2).
    async fn post_tool_call(
        &self,
        request: PostToolCallRequest,
    ) -> Result<PostToolHookResponse, Self::Error>;
}

#[async_trait::async_trait]
pub trait PreModelCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate pre_model_call before invoking the model (§3, §4.2).
    async fn pre_model_call(
        &self,
        request: PreModelCallRequest,
    ) -> Result<PreModelHookResponse, Self::Error>;
}

#[async_trait::async_trait]
pub trait PreToolCallHook: Send + Sync {
    type Error: std::error::Error + Send + Sync;

    /// Evaluate pre_tool_call before invoking the tool (§3, §4.2).
    async fn pre_tool_call(
        &self,
        request: PreToolCallRequest,
    ) -> Result<PreToolHookResponse, Self::Error>;
}

/// Host-to-interceptor calls (§7), paired by interception_point.
/// These logical operations do not prescribe a transport or require separate
/// runtime methods; an interceptor remains a callable dispatched by the host.
/// The host validates each request before dispatch. An invalid request is not
/// sent to an interceptor and yields host_error:context_invalid; an invalid
/// response yields host_error:verdict_invalid and follows the registration's
/// on_error policy (§6.3).
pub trait Interceptor:
    AgentShutdownHook
    + AgentStartupHook
    + InputHook
    + OutputHook
    + PostModelCallHook
    + PostToolCallHook
    + PreModelCallHook
    + PreToolCallHook
{
}

impl<T> Interceptor for T where
    T: AgentShutdownHook
        + AgentStartupHook
        + InputHook
        + OutputHook
        + PostModelCallHook
        + PostToolCallHook
        + PreModelCallHook
        + PreToolCallHook
        + ?Sized
{
}
