// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.

use super::enums::InterceptionPoint;
use super::validate::SchemaRoot;

/// The hook transform property name and the request JSON path it replaces (§5).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransformTarget {
    pub member: &'static str,
    pub path: &'static [&'static str],
}

/// A required top-level member in the §10.2 `jcs-sha256` identity preimage.
/// When `subfields` is `Some`, only those required subfields of the object are
/// retained; when `None`, the member value is included whole.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JcsRequiredMember {
    pub key: &'static str,
    pub subfields: Option<&'static [&'static str]>,
}

/// Metadata describing an interception point's wire name, schemas, transform
/// target, escalation eligibility, and §10.2 identity projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InterceptionPointMetadata {
    pub point: InterceptionPoint,
    pub wire_name: &'static str,
    pub schema_root: SchemaRoot,
    pub response_schema_root: SchemaRoot,
    pub transform_target: Option<TransformTarget>,
    pub allows_escalate: bool,
    pub jcs_required_members: &'static [JcsRequiredMember],
}

const AGENT_STARTUP_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::AgentStartup,
    wire_name: "agent_startup",
    schema_root: SchemaRoot::AgentStartupRequest,
    response_schema_root: SchemaRoot::AgentStartupHookResponse,
    transform_target: None,
    allows_escalate: true,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "agent_init",
            subfields: Some(&["tools_registered"]),
        },
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
    ],
};

const INPUT_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::Input,
    wire_name: "input",
    schema_root: SchemaRoot::InputRequest,
    response_schema_root: SchemaRoot::InputHookResponse,
    transform_target: Some(TransformTarget {
        member: "input",
        path: &["input"],
    }),
    allows_escalate: true,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "input",
            subfields: Some(&["content", "role"]),
        },
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
    ],
};

const PRE_MODEL_CALL_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::PreModelCall,
    wire_name: "pre_model_call",
    schema_root: SchemaRoot::PreModelCallRequest,
    response_schema_root: SchemaRoot::PreModelHookResponse,
    transform_target: Some(TransformTarget {
        member: "messages",
        path: &["messages"],
    }),
    allows_escalate: true,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "messages",
            subfields: None,
        },
        JcsRequiredMember {
            key: "model",
            subfields: Some(&["id"]),
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
    ],
};

const POST_MODEL_CALL_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::PostModelCall,
    wire_name: "post_model_call",
    schema_root: SchemaRoot::PostModelCallRequest,
    response_schema_root: SchemaRoot::PostModelHookResponse,
    transform_target: Some(TransformTarget {
        member: "response",
        path: &["response"],
    }),
    allows_escalate: true,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "model",
            subfields: Some(&["id"]),
        },
        JcsRequiredMember {
            key: "response",
            subfields: Some(&["content", "finish_reason", "tool_calls"]),
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
    ],
};

const PRE_TOOL_CALL_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::PreToolCall,
    wire_name: "pre_tool_call",
    schema_root: SchemaRoot::PreToolCallRequest,
    response_schema_root: SchemaRoot::PreToolHookResponse,
    transform_target: Some(TransformTarget {
        member: "args",
        path: &["tool_call", "args"],
    }),
    allows_escalate: true,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
        JcsRequiredMember {
            key: "tool_call",
            subfields: Some(&["args", "id", "name"]),
        },
    ],
};

const POST_TOOL_CALL_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::PostToolCall,
    wire_name: "post_tool_call",
    schema_root: SchemaRoot::PostToolCallRequest,
    response_schema_root: SchemaRoot::PostToolHookResponse,
    transform_target: Some(TransformTarget {
        member: "value",
        path: &["tool_result", "value"],
    }),
    allows_escalate: true,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
        JcsRequiredMember {
            key: "tool_call",
            subfields: Some(&["args", "id", "name"]),
        },
        JcsRequiredMember {
            key: "tool_result",
            subfields: Some(&["is_error", "value"]),
        },
    ],
};

const OUTPUT_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::Output,
    wire_name: "output",
    schema_root: SchemaRoot::OutputRequest,
    response_schema_root: SchemaRoot::OutputHookResponse,
    transform_target: Some(TransformTarget {
        member: "output",
        path: &["output"],
    }),
    allows_escalate: true,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "output",
            subfields: Some(&["content"]),
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
    ],
};

const AGENT_SHUTDOWN_METADATA: InterceptionPointMetadata = InterceptionPointMetadata {
    point: InterceptionPoint::AgentShutdown,
    wire_name: "agent_shutdown",
    schema_root: SchemaRoot::AgentShutdownRequest,
    response_schema_root: SchemaRoot::AgentShutdownHookResponse,
    transform_target: None,
    allows_escalate: false,
    jcs_required_members: &[
        JcsRequiredMember {
            key: "interception_point",
            subfields: None,
        },
        JcsRequiredMember {
            key: "spec",
            subfields: None,
        },
        JcsRequiredMember {
            key: "summary",
            subfields: Some(&["reason"]),
        },
        JcsRequiredMember {
            key: "timestamp",
            subfields: None,
        },
    ],
};

impl InterceptionPointMetadata {
    /// Metadata for every interception point in §3 lifecycle order.
    pub const ALL: &'static [InterceptionPointMetadata] = &[
        AGENT_STARTUP_METADATA,
        INPUT_METADATA,
        PRE_MODEL_CALL_METADATA,
        POST_MODEL_CALL_METADATA,
        PRE_TOOL_CALL_METADATA,
        POST_TOOL_CALL_METADATA,
        OUTPUT_METADATA,
        AGENT_SHUTDOWN_METADATA,
    ];

    pub const fn get(point: InterceptionPoint) -> &'static InterceptionPointMetadata {
        match point {
            InterceptionPoint::AgentStartup => &AGENT_STARTUP_METADATA,
            InterceptionPoint::Input => &INPUT_METADATA,
            InterceptionPoint::PreModelCall => &PRE_MODEL_CALL_METADATA,
            InterceptionPoint::PostModelCall => &POST_MODEL_CALL_METADATA,
            InterceptionPoint::PreToolCall => &PRE_TOOL_CALL_METADATA,
            InterceptionPoint::PostToolCall => &POST_TOOL_CALL_METADATA,
            InterceptionPoint::Output => &OUTPUT_METADATA,
            InterceptionPoint::AgentShutdown => &AGENT_SHUTDOWN_METADATA,
        }
    }

    pub fn from_wire_name(wire_name: &str) -> Option<&'static InterceptionPointMetadata> {
        match wire_name {
            "agent_startup" => Some(&AGENT_STARTUP_METADATA),
            "input" => Some(&INPUT_METADATA),
            "pre_model_call" => Some(&PRE_MODEL_CALL_METADATA),
            "post_model_call" => Some(&POST_MODEL_CALL_METADATA),
            "pre_tool_call" => Some(&PRE_TOOL_CALL_METADATA),
            "post_tool_call" => Some(&POST_TOOL_CALL_METADATA),
            "output" => Some(&OUTPUT_METADATA),
            "agent_shutdown" => Some(&AGENT_SHUTDOWN_METADATA),
            _ => None,
        }
    }
}

impl InterceptionPoint {
    pub const fn metadata(self) -> &'static InterceptionPointMetadata {
        InterceptionPointMetadata::get(self)
    }
}
