// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.

use super::super::wire::{
    check_json_detailed, compare_json_numbers, is_json_integer, is_json_number,
    is_valid_rfc3339_datetime, Object, Wire, WireError, MAX_JSON_DEPTH,
};
use super::enums::*;
use super::models::*;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::value::RawValue;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;

/// A payload-free schema validation finding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationError {
    pub pointer: String,
    pub code: &'static str,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.pointer, self.code)
    }
}

impl std::error::Error for ValidationError {}

/// Error returned by checked `ValidateWire::from_wire_json` and `ValidateWire::to_wire_json`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WireJsonError {
    InvalidWire(Vec<ValidationError>),
    Codec(WireError),
}

impl fmt::Display for WireJsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWire(errors) => {
                for (idx, err) in errors.iter().enumerate() {
                    if idx > 0 {
                        formatter.write_str("; ")?;
                    }
                    write!(formatter, "{err}")?;
                }
                Ok(())
            }
            Self::Codec(err) => fmt::Display::fmt(err, formatter),
        }
    }
}

impl std::error::Error for WireJsonError {}

/// Public JSON Schema root identifiers for wire validation and pointer sanitization.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SchemaRoot {
    AgentContext,
    AgentShutdownHookResponse,
    AgentShutdownRequest,
    AgentStartupHookResponse,
    AgentStartupRequest,
    ApprovalRequest,
    ApprovalResolution,
    DeclarationErrorCode,
    HostDeclaration,
    HostErrorReason,
    HostWarningReason,
    InputHookResponse,
    InputRequest,
    InterceptionPoint,
    InterceptionRecord,
    OutputHookResponse,
    OutputRequest,
    PostModelCallRequest,
    PostModelHookResponse,
    PostToolCallRequest,
    PostToolHookResponse,
    PreModelCallRequest,
    PreModelHookResponse,
    PreToolCallRequest,
    PreToolHookResponse,
}

impl SchemaRoot {
    pub const ALL: &'static [Self] = &[
        Self::AgentContext,
        Self::AgentShutdownHookResponse,
        Self::AgentShutdownRequest,
        Self::AgentStartupHookResponse,
        Self::AgentStartupRequest,
        Self::ApprovalRequest,
        Self::ApprovalResolution,
        Self::DeclarationErrorCode,
        Self::HostDeclaration,
        Self::HostErrorReason,
        Self::HostWarningReason,
        Self::InputHookResponse,
        Self::InputRequest,
        Self::InterceptionPoint,
        Self::InterceptionRecord,
        Self::OutputHookResponse,
        Self::OutputRequest,
        Self::PostModelCallRequest,
        Self::PostModelHookResponse,
        Self::PostToolCallRequest,
        Self::PostToolHookResponse,
        Self::PreModelCallRequest,
        Self::PreModelHookResponse,
        Self::PreToolCallRequest,
        Self::PreToolHookResponse,
    ];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::AgentContext => "AgentContext",
            Self::AgentShutdownHookResponse => "AgentShutdownHookResponse",
            Self::AgentShutdownRequest => "AgentShutdownRequest",
            Self::AgentStartupHookResponse => "AgentStartupHookResponse",
            Self::AgentStartupRequest => "AgentStartupRequest",
            Self::ApprovalRequest => "ApprovalRequest",
            Self::ApprovalResolution => "ApprovalResolution",
            Self::DeclarationErrorCode => "DeclarationErrorCode",
            Self::HostDeclaration => "HostDeclaration",
            Self::HostErrorReason => "HostErrorReason",
            Self::HostWarningReason => "HostWarningReason",
            Self::InputHookResponse => "InputHookResponse",
            Self::InputRequest => "InputRequest",
            Self::InterceptionPoint => "InterceptionPoint",
            Self::InterceptionRecord => "InterceptionRecord",
            Self::OutputHookResponse => "OutputHookResponse",
            Self::OutputRequest => "OutputRequest",
            Self::PostModelCallRequest => "PostModelCallRequest",
            Self::PostModelHookResponse => "PostModelHookResponse",
            Self::PostToolCallRequest => "PostToolCallRequest",
            Self::PostToolHookResponse => "PostToolHookResponse",
            Self::PreModelCallRequest => "PreModelCallRequest",
            Self::PreModelHookResponse => "PreModelHookResponse",
            Self::PreToolCallRequest => "PreToolCallRequest",
            Self::PreToolHookResponse => "PreToolHookResponse",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "AgentContext" => Some(Self::AgentContext),
            "AgentShutdownHookResponse" => Some(Self::AgentShutdownHookResponse),
            "AgentShutdownRequest" => Some(Self::AgentShutdownRequest),
            "AgentStartupHookResponse" => Some(Self::AgentStartupHookResponse),
            "AgentStartupRequest" => Some(Self::AgentStartupRequest),
            "ApprovalRequest" => Some(Self::ApprovalRequest),
            "ApprovalResolution" => Some(Self::ApprovalResolution),
            "DeclarationErrorCode" => Some(Self::DeclarationErrorCode),
            "HostDeclaration" => Some(Self::HostDeclaration),
            "HostErrorReason" => Some(Self::HostErrorReason),
            "HostWarningReason" => Some(Self::HostWarningReason),
            "InputHookResponse" => Some(Self::InputHookResponse),
            "InputRequest" => Some(Self::InputRequest),
            "InterceptionPoint" => Some(Self::InterceptionPoint),
            "InterceptionRecord" => Some(Self::InterceptionRecord),
            "OutputHookResponse" => Some(Self::OutputHookResponse),
            "OutputRequest" => Some(Self::OutputRequest),
            "PostModelCallRequest" => Some(Self::PostModelCallRequest),
            "PostModelHookResponse" => Some(Self::PostModelHookResponse),
            "PostToolCallRequest" => Some(Self::PostToolCallRequest),
            "PostToolHookResponse" => Some(Self::PostToolHookResponse),
            "PreModelCallRequest" => Some(Self::PreModelCallRequest),
            "PreModelHookResponse" => Some(Self::PreModelHookResponse),
            "PreToolCallRequest" => Some(Self::PreToolCallRequest),
            "PreToolHookResponse" => Some(Self::PreToolHookResponse),
            _ => None,
        }
    }
}

/// Associates a generated schema-root contract type with full wire validation
/// and checked JSON parsing and serialization.
pub trait ValidateWire: Sized + Serialize + DeserializeOwned {
    const SCHEMA_ROOT: SchemaRoot;

    fn validate_wire(raw_json: &str) -> Result<(), Vec<ValidationError>> {
        validate_wire_json(Self::SCHEMA_ROOT, raw_json)
    }

    /// Validates `raw_json` against the full TypeSpec schema before decoding.
    fn from_wire_json(raw_json: &str) -> Result<Self, WireJsonError> {
        Self::validate_wire(raw_json).map_err(WireJsonError::InvalidWire)?;
        serde_json::from_str(raw_json)
            .map_err(|_| WireJsonError::Codec(WireError("invalid wire contract JSON")))
    }

    /// Serializes `self` and validates the emitted JSON against the full TypeSpec schema.
    fn to_wire_json(&self) -> Result<String, WireJsonError> {
        let json = serde_json::to_string(self)
            .map_err(|_| WireJsonError::Codec(WireError("invalid wire contract value")))?;
        Self::validate_wire(&json).map_err(WireJsonError::InvalidWire)?;
        Ok(json)
    }
}

impl ValidateWire for AgentContext {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::AgentContext;
}

impl ValidateWire for AgentShutdownHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::AgentShutdownHookResponse;
}

impl ValidateWire for AgentShutdownRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::AgentShutdownRequest;
}

impl ValidateWire for AgentStartupHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::AgentStartupHookResponse;
}

impl ValidateWire for AgentStartupRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::AgentStartupRequest;
}

impl ValidateWire for ApprovalRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::ApprovalRequest;
}

impl ValidateWire for ApprovalResolution {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::ApprovalResolution;
}

impl ValidateWire for DeclarationErrorCode {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::DeclarationErrorCode;
}

impl ValidateWire for HostDeclaration {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::HostDeclaration;
}

impl ValidateWire for HostErrorReason {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::HostErrorReason;
}

impl ValidateWire for HostWarningReason {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::HostWarningReason;
}

impl ValidateWire for InputHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::InputHookResponse;
}

impl ValidateWire for InputRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::InputRequest;
}

impl ValidateWire for InterceptionPoint {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::InterceptionPoint;
}

impl ValidateWire for InterceptionRecord {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::InterceptionRecord;
}

impl ValidateWire for OutputHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::OutputHookResponse;
}

impl ValidateWire for OutputRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::OutputRequest;
}

impl ValidateWire for PostModelCallRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PostModelCallRequest;
}

impl ValidateWire for PostModelHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PostModelHookResponse;
}

impl ValidateWire for PostToolCallRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PostToolCallRequest;
}

impl ValidateWire for PostToolHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PostToolHookResponse;
}

impl ValidateWire for PreModelCallRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PreModelCallRequest;
}

impl ValidateWire for PreModelHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PreModelHookResponse;
}

impl ValidateWire for PreToolCallRequest {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PreToolCallRequest;
}

impl ValidateWire for PreToolHookResponse {
    const SCHEMA_ROOT: SchemaRoot = SchemaRoot::PreToolHookResponse;
}

/// Validates raw wire JSON against the full TypeSpec schema for `root`.
pub fn validate_wire_json(root: SchemaRoot, raw_json: &str) -> Result<(), Vec<ValidationError>> {
    let raw: Box<RawValue> = match serde_json::from_str(raw_json) {
        Ok(raw) => raw,
        Err(_) => {
            return Err(vec![ValidationError {
                pointer: String::new(),
                code: "json_syntax",
            }]);
        }
    };
    if let Err(code) = check_json_detailed(raw.get(), MAX_JSON_DEPTH) {
        return Err(vec![ValidationError {
            pointer: String::new(),
            code,
        }]);
    }
    let mut errors = Vec::new();
    match root {
        SchemaRoot::AgentContext => validate_agent_context(&raw, "", &mut errors),
        SchemaRoot::AgentShutdownHookResponse => {
            validate_agent_shutdown_hook_response(&raw, "", &mut errors)
        }
        SchemaRoot::AgentShutdownRequest => validate_agent_shutdown_request(&raw, "", &mut errors),
        SchemaRoot::AgentStartupHookResponse => {
            validate_agent_startup_hook_response(&raw, "", &mut errors)
        }
        SchemaRoot::AgentStartupRequest => validate_agent_startup_request(&raw, "", &mut errors),
        SchemaRoot::ApprovalRequest => validate_approval_request(&raw, "", &mut errors),
        SchemaRoot::ApprovalResolution => validate_approval_resolution(&raw, "", &mut errors),
        SchemaRoot::DeclarationErrorCode => {
            if let Ok(text) = String::decode(&raw) {
                if DeclarationErrorCode::from_wire(&text).is_none() {
                    errors.push(ValidationError {
                        pointer: String::new(),
                        code: "enum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: String::new(),
                    code: "type",
                });
            }
        }
        SchemaRoot::HostDeclaration => validate_host_declaration(&raw, "", &mut errors),
        SchemaRoot::HostErrorReason => {
            if let Ok(text) = String::decode(&raw) {
                if HostErrorReason::from_wire(&text).is_none() {
                    errors.push(ValidationError {
                        pointer: String::new(),
                        code: "enum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: String::new(),
                    code: "type",
                });
            }
        }
        SchemaRoot::HostWarningReason => {
            if let Ok(text) = String::decode(&raw) {
                if HostWarningReason::from_wire(&text).is_none() {
                    errors.push(ValidationError {
                        pointer: String::new(),
                        code: "enum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: String::new(),
                    code: "type",
                });
            }
        }
        SchemaRoot::InputHookResponse => validate_input_hook_response(&raw, "", &mut errors),
        SchemaRoot::InputRequest => validate_input_request(&raw, "", &mut errors),
        SchemaRoot::InterceptionPoint => {
            if let Ok(text) = String::decode(&raw) {
                if InterceptionPoint::from_wire(&text).is_none() {
                    errors.push(ValidationError {
                        pointer: String::new(),
                        code: "enum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: String::new(),
                    code: "type",
                });
            }
        }
        SchemaRoot::InterceptionRecord => validate_interception_record(&raw, "", &mut errors),
        SchemaRoot::OutputHookResponse => validate_output_hook_response(&raw, "", &mut errors),
        SchemaRoot::OutputRequest => validate_output_request(&raw, "", &mut errors),
        SchemaRoot::PostModelCallRequest => validate_post_model_call_request(&raw, "", &mut errors),
        SchemaRoot::PostModelHookResponse => {
            validate_post_model_hook_response(&raw, "", &mut errors)
        }
        SchemaRoot::PostToolCallRequest => validate_post_tool_call_request(&raw, "", &mut errors),
        SchemaRoot::PostToolHookResponse => validate_post_tool_hook_response(&raw, "", &mut errors),
        SchemaRoot::PreModelCallRequest => validate_pre_model_call_request(&raw, "", &mut errors),
        SchemaRoot::PreModelHookResponse => validate_pre_model_hook_response(&raw, "", &mut errors),
        SchemaRoot::PreToolCallRequest => validate_pre_tool_call_request(&raw, "", &mut errors),
        SchemaRoot::PreToolHookResponse => validate_pre_tool_hook_response(&raw, "", &mut errors),
    }
    if errors.is_empty() {
        Ok(())
    } else {
        for error in &mut errors {
            error.pointer = sanitize_pointer(root, &error.pointer);
        }
        Err(errors)
    }
}

fn escape_pointer_segment(segment: &str) -> String {
    if !segment.contains('~') && !segment.contains('/') {
        return segment.to_owned();
    }
    let mut out = String::with_capacity(segment.len());
    for ch in segment.chars() {
        match ch {
            '~' => out.push_str("~0"),
            '/' => out.push_str("~1"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_pointer_segment(segment: &str) -> Option<String> {
    let mut out = String::with_capacity(segment.len());
    let mut chars = segment.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            match chars.next() {
                Some('0') => out.push('~'),
                Some('1') => out.push('/'),
                _ => return None,
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn child_pointer(parent: &str, key: &str) -> String {
    format!("{parent}/{}", escape_pointer_segment(key))
}

fn is_rfc6901_index(segment: &str) -> bool {
    segment == "0"
        || (!segment.is_empty()
            && segment.as_bytes()[0] != b'0'
            && segment.bytes().all(|b| b.is_ascii_digit()))
}

pub(super) fn match_pattern_0(value: &str) -> bool {
    let bytes = value.as_bytes();
    'branch: {
        let mut pos = 0usize;
        match bytes.get(pos).copied() {
            Some(b'a'..=b'z') => pos += 1,
            _ => break 'branch,
        }
        while bytes
            .get(pos)
            .is_some_and(|&b| matches!(b, b'0'..=b'9' | b'_' | b'a'..=b'z'))
        {
            pos += 1;
        }
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

pub(super) fn match_pattern_1(value: &str) -> bool {
    let bytes = value.as_bytes();
    'branch: {
        let mut pos = 0usize;
        match bytes.get(pos).copied() {
            Some(b'a'..=b'z') => pos += 1,
            _ => break 'branch,
        }
        let mut count_0_1 = 0usize;
        while count_0_1 < 63
            && bytes
                .get(pos)
                .is_some_and(|&b| matches!(b, b'-' | b'0'..=b'9' | b'_' | b'a'..=b'z'))
        {
            pos += 1;
            count_0_1 += 1;
        }
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

fn match_pattern_2(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.starts_with(b"host_error:")
}

fn match_pattern_3(value: &str) -> bool {
    let bytes = value.as_bytes();
    'branch: {
        let mut pos = 0usize;
        match bytes.get(pos).copied() {
            Some(b'a'..=b'z') => pos += 1,
            _ => break 'branch,
        }
        while bytes
            .get(pos)
            .is_some_and(|&b| matches!(b, b'-' | b'0'..=b'9' | b'_' | b'a'..=b'z'))
        {
            pos += 1;
        }
        let mut groups_0_2 = 0usize;
        loop {
            let mut next_0_2 = pos;
            if bytes.get(next_0_2) != Some(&b'.') {
                break;
            }
            next_0_2 += 1;
            match bytes.get(next_0_2).copied() {
                Some(b'a'..=b'z') => next_0_2 += 1,
                _ => break,
            }
            while bytes
                .get(next_0_2)
                .is_some_and(|&b| matches!(b, b'-' | b'0'..=b'9' | b'_' | b'a'..=b'z'))
            {
                next_0_2 += 1;
            }
            pos = next_0_2;
            groups_0_2 += 1;
        }
        if groups_0_2 < 1 {
            break 'branch;
        }
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

fn match_pattern_4(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes == b"jcs-sha256" {
        return true;
    }
    'branch: {
        if bytes.starts_with(b"jcs") {
            break 'branch;
        }
        let mut pos = 0usize;
        match bytes.get(pos).copied() {
            Some(b'a'..=b'z') => pos += 1,
            _ => break 'branch,
        }
        let mut count_0_1 = 0usize;
        while count_0_1 < 63
            && bytes
                .get(pos)
                .is_some_and(|&b| matches!(b, b'-' | b'0'..=b'9' | b'_' | b'a'..=b'z'))
        {
            pos += 1;
            count_0_1 += 1;
        }
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

fn match_pattern_5(value: &str) -> bool {
    let bytes = value.as_bytes();
    'branch: {
        let mut pos = 0usize;
        let mut count_0_0 = 0usize;
        while count_0_0 < 64
            && bytes
                .get(pos)
                .is_some_and(|&b| matches!(b, b'-' | b'0'..=b'9' | b'_' | b'a'..=b'z'))
        {
            pos += 1;
            count_0_0 += 1;
        }
        if count_0_0 < 1 {
            break 'branch;
        }
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

fn match_pattern_6(value: &str) -> bool {
    let bytes = value.as_bytes();
    'branch: {
        let mut pos = 0usize;
        match bytes.get(pos).copied() {
            Some(b'0'..=b'9' | b'a'..=b'z') => pos += 1,
            _ => break 'branch,
        }
        let mut count_0_1 = 0usize;
        while count_0_1 < 63
            && bytes
                .get(pos)
                .is_some_and(|&b| matches!(b, b'-'..=b'.' | b'0'..=b'9' | b'_' | b'a'..=b'z'))
        {
            pos += 1;
            count_0_1 += 1;
        }
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

fn match_pattern_7(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes == b"jcs-sha256" {
        return true;
    }
    'branch: {
        if bytes.starts_with(b"jcs") {
            break 'branch;
        }
        let mut pos = 0usize;
        match bytes.get(pos).copied() {
            Some(b'a'..=b'z') => pos += 1,
            _ => break 'branch,
        }
        while bytes
            .get(pos)
            .is_some_and(|&b| matches!(b, b'-' | b'0'..=b'9' | b'_' | b'a'..=b'z'))
        {
            pos += 1;
        }
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

fn match_pattern_8(value: &str) -> bool {
    let bytes = value.as_bytes();
    'branch: {
        let mut pos = 0usize;
        if !bytes[pos..].starts_with(b"sha256:") {
            break 'branch;
        }
        pos += 7;
        if bytes.len().saturating_sub(pos) < 64
            || !bytes[pos..pos + 64]
                .iter()
                .all(|&b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            break 'branch;
        }
        pos += 64;
        if pos == bytes.len() {
            return true;
        }
    }
    false
}

fn match_pattern_9(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.starts_with(b"host_error:") && !bytes.starts_with(b"host_warning:")
}

fn validate_agent_init(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("tools_registered") {
        let field_path = child_pointer(path, "tools_registered");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "tools_registered"),
            code: "required",
        });
    }
}

fn validate_agent_shutdown_hook_response(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_non_transform_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_agent_shutdown_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "agent_shutdown" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("summary") {
        let field_path = child_pointer(path, "summary");
        validate_summary(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "summary"),
            code: "required",
        });
    }
}

fn validate_agent_startup_hook_response(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_non_transform_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_agent_startup_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "agent_startup" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("agent_init") {
        let field_path = child_pointer(path, "agent_init");
        validate_agent_init(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "agent_init"),
            code: "required",
        });
    }
}

fn validate_allow_verdict(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "allow" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
}

fn validate_approval_config(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("resolver") {
        let field_path = child_pointer(path, "resolver");
        if val.get() != "null" {
            if let Ok(text) = String::decode(val) {
                if !match_pattern_1(&text) {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "pattern",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
    if let Some(val) = object.get("redactor") {
        let field_path = child_pointer(path, "redactor");
        if val.get() != "null" {
            if let Ok(text) = String::decode(val) {
                if !match_pattern_1(&text) {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "pattern",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
}

fn validate_approval_presence(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    let _ = object;
}

fn validate_approval_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("context_identity") {
        let field_path = child_pointer(path, "context_identity");
        if val.get() != "null" && String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "context_identity"),
            code: "required",
        });
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_liftable_deny(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("context") {
        let field_path = child_pointer(path, "context");
        validate_agent_context(val, &field_path, errors);
    }
}

fn validate_approve_resolution(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("context_identity") {
        let field_path = child_pointer(path, "context_identity");
        if val.get() != "null" && String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "context_identity"),
            code: "required",
        });
    }
    if let Some(val) = object.get("outcome") {
        let field_path = child_pointer(path, "outcome");
        if let Ok(text) = String::decode(val) {
            if text != "approve" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "outcome"),
            code: "required",
        });
    }
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_allow_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
}

fn validate_binding(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("id") {
        let field_path = child_pointer(path, "id");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_1(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "id"),
            code: "required",
        });
    }
    if let Some(val) = object.get("kind") {
        let field_path = child_pointer(path, "kind");
        if let Ok(text) = String::decode(val) {
            let char_len = text.chars().count();
            if char_len > 128 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "maxLength",
                });
            }
            if !match_pattern_3(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "kind"),
            code: "required",
        });
    }
    if let Some(val) = object.get("config") {
        let _ = val;
    }
    if let Some(val) = object.get("at") {
        let field_path = child_pointer(path, "at");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            if items.is_empty() {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minItems",
                });
            }
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("timeout_ms") {
        let field_path = child_pointer(path, "timeout_ms");
        if val.get() != "null" {
            let token = val.get();
            if is_json_integer(token) {
                if compare_json_numbers(token, "1") == Ordering::Less {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "minimum",
                    });
                }
                if compare_json_numbers(token, "3600000") == Ordering::Greater {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "maximum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
    if let Some(val) = object.get("on_error") {
        let field_path = child_pointer(path, "on_error");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_buffered_surface(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("interception_points") {
        let field_path = child_pointer(path, "interception_points");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            if items.len() < 4 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minItems",
                });
            }
            if items.len() > 8 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "maxItems",
                });
            }
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("capabilities") {
        let field_path = child_pointer(path, "capabilities");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("profiles") {
        let field_path = child_pointer(path, "profiles");
        validate_profile_support(val, &field_path, errors);
    }
    if let Some(val) = object.get("buffered_output") {
        let field_path = child_pointer(path, "buffered_output");
        match val.get() {
            "true" => {}
            "false" => errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "const",
            }),
            _ => errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            }),
        }
    }
    if object.contains_key("exposure_bound") {
        errors.push(ValidationError {
            pointer: child_pointer(path, "exposure_bound"),
            code: "not",
        });
    }
}

fn validate_composition_config(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("profile") {
        let field_path = child_pointer(path, "profile");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("on_approval") {
        let field_path = child_pointer(path, "on_approval");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("on_disagreement") {
        let field_path = child_pointer(path, "on_disagreement");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("on_transform_conflict") {
        let field_path = child_pointer(path, "on_transform_conflict");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_configuration(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("mode") {
        let field_path = child_pointer(path, "mode");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("composition") {
        let field_path = child_pointer(path, "composition");
        validate_composition_config(val, &field_path, errors);
    }
    if let Some(val) = object.get("identity_provider") {
        let field_path = child_pointer(path, "identity_provider");
        if val.get() != "null" {
            if let Ok(text) = String::decode(val) {
                if !match_pattern_4(&text) {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "pattern",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
    if let Some(val) = object.get("approval") {
        let field_path = child_pointer(path, "approval");
        validate_approval_config(val, &field_path, errors);
    }
    if let Some(val) = object.get("posture") {
        let field_path = child_pointer(path, "posture");
        validate_posture_config(val, &field_path, errors);
    }
    if let Some(val) = object.get("timeouts") {
        let field_path = child_pointer(path, "timeouts");
        validate_timeouts_config(val, &field_path, errors);
    }
    if let Some(val) = object.get("records") {
        let field_path = child_pointer(path, "records");
        validate_records_config(val, &field_path, errors);
    }
    if let Some(val) = object.get("failure") {
        let field_path = child_pointer(path, "failure");
        validate_failure_config(val, &field_path, errors);
    }
}

fn validate_deny_verdict(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "deny" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("approval") {
        let field_path = child_pointer(path, "approval");
        if let Ok(map) = Object::parse(val) {
            let _ = map;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_evidence(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("artefact") {
        let field_path = child_pointer(path, "artefact");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("verification_pointers") {
        let field_path = child_pointer(path, "verification_pointers");
        if let Ok(map) = Object::parse(val) {
            for (_, v) in map.iter() {
                if String::decode(v).is_err() {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_failure_config(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("on_error") {
        let field_path = child_pointer(path, "on_error");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_first_deny_support(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("on_approval") {
        let field_path = child_pointer(path, "on_approval");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            if items.is_empty() {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minItems",
                });
            }
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_host(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("name") {
        let field_path = child_pointer(path, "name");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_5(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "name"),
            code: "required",
        });
    }
    if let Some(val) = object.get("version") {
        let field_path = child_pointer(path, "version");
        if let Ok(text) = String::decode(val) {
            let char_len = text.chars().count();
            if char_len < 1 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minLength",
                });
            }
            if char_len > 64 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "maxLength",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_host_declaration(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("configuration") {
        let field_path = child_pointer(path, "configuration");
        validate_configuration(val, &field_path, errors);
    }
    if let Some(val) = object.get("bindings") {
        let field_path = child_pointer(path, "bindings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            if items.len() > 256 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "maxItems",
                });
            }
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_binding(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "bindings"),
            code: "required",
        });
    }
    if let Some(val) = object.get("$schema") {
        let field_path = child_pointer(path, "$schema");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("id") {
        let field_path = child_pointer(path, "id");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_6(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("host") {
        let field_path = child_pointer(path, "host");
        validate_host(val, &field_path, errors);
    }
    if let Some(val) = object.get("surface") {
        let field_path = child_pointer(path, "surface");
        validate_surface(val, &field_path, errors);
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_input(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("content") {
        let _ = val;
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "content"),
            code: "required",
        });
    }
    if let Some(val) = object.get("role") {
        let field_path = child_pointer(path, "role");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "role"),
            code: "required",
        });
    }
}

fn validate_input_hook_response(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_input_hook_response_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_input_hook_transform(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("input") {
        let field_path = child_pointer(path, "input");
        validate_input(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "input"),
            code: "required",
        });
    }
}

fn validate_input_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "input" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("input") {
        let field_path = child_pointer(path, "input");
        validate_input(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "input"),
            code: "required",
        });
    }
}

fn validate_input_transform_verdict(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "transform" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("transform") {
        let field_path = child_pointer(path, "transform");
        validate_input_hook_transform(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "transform"),
            code: "required",
        });
    }
}

fn validate_interception_record(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("mode") {
        let field_path = child_pointer(path, "mode");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "mode"),
            code: "required",
        });
    }
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_verdict_projection(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("input_identity") {
        let field_path = child_pointer(path, "input_identity");
        if val.get() != "null" && String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "input_identity"),
            code: "required",
        });
    }
    if let Some(val) = object.get("enforced_identity") {
        let field_path = child_pointer(path, "enforced_identity");
        if val.get() != "null" && String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "enforced_identity"),
            code: "required",
        });
    }
    if let Some(val) = object.get("identity_provider") {
        let field_path = child_pointer(path, "identity_provider");
        if val.get() != "null" {
            if let Ok(text) = String::decode(val) {
                if !match_pattern_7(&text) {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "pattern",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "identity_provider"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("decided_by") {
        let field_path = child_pointer(path, "decided_by");
        if val.get() != "null" {
            let token = val.get();
            if is_json_integer(token) {
                if compare_json_numbers(token, "0") == Ordering::Less {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "minimum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
    if let Some(val) = object.get("composition") {
        let field_path = child_pointer(path, "composition");
        validate_interception_record_composition(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "composition"),
            code: "required",
        });
    }
    if let Some(val) = object.get("verdicts") {
        let field_path = child_pointer(path, "verdicts");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_verdict_slot(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("fold_truncated") {
        let field_path = child_pointer(path, "fold_truncated");
        if val.get() != "true" && val.get() != "false" {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("resolved_by") {
        let field_path = child_pointer(path, "resolved_by");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("interceptors_registered") {
        let field_path = child_pointer(path, "interceptors_registered");
        let token = val.get();
        if is_json_integer(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interceptors_registered"),
            code: "required",
        });
    }
    let multi_verdict = match object.get("composition") {
        None => true,
        Some(comp_raw) => match Object::parse(comp_raw) {
            Ok(comp) => match comp.get("profile") {
                None => true,
                Some(prof_raw) => String::decode(prof_raw).is_ok_and(|p| {
                    matches!(
                        p.as_str(),
                        "sequential/run_all" | "parallel/strictest" | "parallel/unanimous"
                    )
                }),
            },
            Err(_) => false,
        },
    };
    if multi_verdict && !object.contains_key("verdicts") {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdicts"),
            code: "required",
        });
    }
    let null_provider = match object.get("identity_provider") {
        None => true,
        Some(val) => val.get() == "null",
    };
    if null_provider {
        for key in ["input_identity", "enforced_identity"] {
            if let Some(val) = object.get(key) {
                if val.get() != "null" {
                    errors.push(ValidationError {
                        pointer: child_pointer(path, key),
                        code: "const",
                    });
                }
            }
        }
    }
}

fn validate_interception_record_composition(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("profile") {
        let field_path = child_pointer(path, "profile");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "profile"),
            code: "required",
        });
    }
    if let Some(val) = object.get("on_approval") {
        let field_path = child_pointer(path, "on_approval");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("on_disagreement") {
        let field_path = child_pointer(path, "on_disagreement");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("on_transform_conflict") {
        let field_path = child_pointer(path, "on_transform_conflict");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_liftable_deny(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "deny" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
}

fn validate_message(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("role") {
        let field_path = child_pointer(path, "role");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "role"),
            code: "required",
        });
    }
    if let Some(val) = object.get("content") {
        let _ = val;
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "content"),
            code: "required",
        });
    }
}

fn validate_model(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("id") {
        let field_path = child_pointer(path, "id");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "id"),
            code: "required",
        });
    }
    if let Some(val) = object.get("vendor") {
        let field_path = child_pointer(path, "vendor");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("params") {
        let field_path = child_pointer(path, "params");
        if let Ok(map) = Object::parse(val) {
            let _ = map;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_output(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("content") {
        let _ = val;
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "content"),
            code: "required",
        });
    }
}

fn validate_output_hook_response(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_output_hook_response_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_output_hook_transform(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("output") {
        let field_path = child_pointer(path, "output");
        validate_output(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "output"),
            code: "required",
        });
    }
}

fn validate_output_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "output" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("output") {
        let field_path = child_pointer(path, "output");
        validate_output(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "output"),
            code: "required",
        });
    }
}

fn validate_output_transform_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "transform" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("transform") {
        let field_path = child_pointer(path, "transform");
        validate_output_hook_transform(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "transform"),
            code: "required",
        });
    }
}

fn validate_post_model_call_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "post_model_call" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("model") {
        let field_path = child_pointer(path, "model");
        validate_model(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "model"),
            code: "required",
        });
    }
    if let Some(val) = object.get("response") {
        let field_path = child_pointer(path, "response");
        validate_response(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "response"),
            code: "required",
        });
    }
    if let Some(val) = object.get("request_id") {
        let field_path = child_pointer(path, "request_id");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("usage") {
        let field_path = child_pointer(path, "usage");
        validate_usage(val, &field_path, errors);
    }
}

fn validate_post_model_hook_response(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_post_model_hook_response_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_post_model_hook_transform(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("response") {
        let field_path = child_pointer(path, "response");
        validate_response(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "response"),
            code: "required",
        });
    }
}

fn validate_post_model_transform_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "transform" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("transform") {
        let field_path = child_pointer(path, "transform");
        validate_post_model_hook_transform(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "transform"),
            code: "required",
        });
    }
}

fn validate_post_tool_call_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "post_tool_call" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("tool_call") {
        let field_path = child_pointer(path, "tool_call");
        validate_tool_call(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "tool_call"),
            code: "required",
        });
    }
    if let Some(val) = object.get("tool_result") {
        let field_path = child_pointer(path, "tool_result");
        validate_tool_result(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "tool_result"),
            code: "required",
        });
    }
}

fn validate_post_tool_hook_response(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_post_tool_hook_response_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_post_tool_hook_transform(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("value") {
        let _ = val;
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "value"),
            code: "required",
        });
    }
}

fn validate_post_tool_transform_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "transform" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("transform") {
        let field_path = child_pointer(path, "transform");
        validate_post_tool_hook_transform(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "transform"),
            code: "required",
        });
    }
}

fn validate_posture_config(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("tool_seam_host_error") {
        let field_path = child_pointer(path, "tool_seam_host_error");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_pre_model_call_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "pre_model_call" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("model") {
        let field_path = child_pointer(path, "model");
        validate_model(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "model"),
            code: "required",
        });
    }
    if let Some(val) = object.get("messages") {
        let field_path = child_pointer(path, "messages");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_message(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "messages"),
            code: "required",
        });
    }
    if let Some(val) = object.get("tools") {
        let field_path = child_pointer(path, "tools");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_tool_decl(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("request_id") {
        let field_path = child_pointer(path, "request_id");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_pre_model_hook_response(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_pre_model_hook_response_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_pre_model_hook_transform(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("messages") {
        let field_path = child_pointer(path, "messages");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_message(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "messages"),
            code: "required",
        });
    }
}

fn validate_pre_model_transform_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "transform" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("transform") {
        let field_path = child_pointer(path, "transform");
        validate_pre_model_hook_transform(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "transform"),
            code: "required",
        });
    }
}

fn validate_pre_tool_call_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("spec") {
        let field_path = child_pointer(path, "spec");
        if let Ok(text) = String::decode(val) {
            if text != "agent-hooks/0.8" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "spec"),
            code: "required",
        });
    }
    if let Some(val) = object.get("timestamp") {
        let field_path = child_pointer(path, "timestamp");
        if let Ok(text) = String::decode(val) {
            if !is_valid_rfc3339_datetime(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "format",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "timestamp"),
            code: "required",
        });
    }
    if let Some(val) = object.get("trace") {
        let field_path = child_pointer(path, "trace");
        validate_trace(val, &field_path, errors);
    }
    if let Some(val) = object.get("interception_point") {
        let field_path = child_pointer(path, "interception_point");
        if let Ok(text) = String::decode(val) {
            if text != "pre_tool_call" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("tool_call") {
        let field_path = child_pointer(path, "tool_call");
        validate_tool_call(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "tool_call"),
            code: "required",
        });
    }
}

fn validate_pre_tool_hook_response(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_pre_tool_hook_response_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
    if let Some(val) = object.get("extensions") {
        let field_path = child_pointer(path, "extensions");
        if let Ok(map) = Object::parse(val) {
            if map.keys().any(|k| !match_pattern_0(k)) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "propertyNames",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_pre_tool_hook_transform(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("args") {
        let field_path = child_pointer(path, "args");
        if let Ok(map) = Object::parse(val) {
            let _ = map;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "args"),
            code: "required",
        });
    }
}

fn validate_pre_tool_transform_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_2(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            if text != "transform" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("transform") {
        let field_path = child_pointer(path, "transform");
        validate_pre_tool_hook_transform(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "transform"),
            code: "required",
        });
    }
}

fn validate_profile_support(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("sequential/first_deny") {
        let field_path = child_pointer(path, "sequential/first_deny");
        validate_first_deny_support(val, &field_path, errors);
    }
    if let Some(val) = object.get("sequential/run_all") {
        let field_path = child_pointer(path, "sequential/run_all");
        validate_run_all_support(val, &field_path, errors);
    }
    if let Some(val) = object.get("parallel/strictest") {
        let field_path = child_pointer(path, "parallel/strictest");
        validate_strictest_support(val, &field_path, errors);
    }
    if let Some(val) = object.get("parallel/unanimous") {
        let field_path = child_pointer(path, "parallel/unanimous");
        validate_unanimous_support(val, &field_path, errors);
    }
}

fn validate_records_config(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("max_buffered") {
        let field_path = child_pointer(path, "max_buffered");
        if val.get() != "null" {
            let token = val.get();
            if is_json_integer(token) {
                if compare_json_numbers(token, "1") == Ordering::Less {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "minimum",
                    });
                }
                if compare_json_numbers(token, "9007199254740991") == Ordering::Greater {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "maximum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
}

fn validate_reject_resolution(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("context_identity") {
        let field_path = child_pointer(path, "context_identity");
        if val.get() != "null" && String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "context_identity"),
            code: "required",
        });
    }
    if let Some(val) = object.get("outcome") {
        let field_path = child_pointer(path, "outcome");
        if let Ok(text) = String::decode(val) {
            if text != "reject" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "outcome"),
            code: "required",
        });
    }
    if let Some(val) = object.get("verdict") {
        let field_path = child_pointer(path, "verdict");
        validate_deny_verdict(val, &field_path, errors);
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "required",
        });
    }
}

fn validate_response(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("content") {
        let _ = val;
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "content"),
            code: "required",
        });
    }
    if let Some(val) = object.get("tool_calls") {
        let field_path = child_pointer(path, "tool_calls");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_tool_call_request(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "tool_calls"),
            code: "required",
        });
    }
    if let Some(val) = object.get("finish_reason") {
        let field_path = child_pointer(path, "finish_reason");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "finish_reason"),
            code: "required",
        });
    }
}

fn validate_run_all_support(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    let _ = object;
}

fn validate_strictest_support(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("on_transform_conflict") {
        let field_path = child_pointer(path, "on_transform_conflict");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            if items.is_empty() {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minItems",
                });
            }
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_summary(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "reason"),
            code: "required",
        });
    }
    if let Some(val) = object.get("tool_calls") {
        let field_path = child_pointer(path, "tool_calls");
        let token = val.get();
        if is_json_integer(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("errors") {
        let field_path = child_pointer(path, "errors");
        let token = val.get();
        if is_json_integer(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("duration_seconds") {
        let field_path = child_pointer(path, "duration_seconds");
        let token = val.get();
        if is_json_number(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_timeouts_config(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("interceptor_ms") {
        let field_path = child_pointer(path, "interceptor_ms");
        if val.get() != "null" {
            let token = val.get();
            if is_json_integer(token) {
                if compare_json_numbers(token, "1") == Ordering::Less {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "minimum",
                    });
                }
                if compare_json_numbers(token, "3600000") == Ordering::Greater {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "maximum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
    if let Some(val) = object.get("approval_resolver_ms") {
        let field_path = child_pointer(path, "approval_resolver_ms");
        if val.get() != "null" {
            let token = val.get();
            if is_json_integer(token) {
                if compare_json_numbers(token, "1") == Ordering::Less {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "minimum",
                    });
                }
                if compare_json_numbers(token, "3600000") == Ordering::Greater {
                    errors.push(ValidationError {
                        pointer: field_path.clone(),
                        code: "maximum",
                    });
                }
            } else {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "type",
                });
            }
        }
    }
}

fn validate_tool_call(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("id") {
        let field_path = child_pointer(path, "id");
        if let Ok(text) = String::decode(val) {
            let char_len = text.chars().count();
            if char_len < 1 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minLength",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "id"),
            code: "required",
        });
    }
    if let Some(val) = object.get("name") {
        let field_path = child_pointer(path, "name");
        if let Ok(text) = String::decode(val) {
            let char_len = text.chars().count();
            if char_len < 1 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minLength",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "name"),
            code: "required",
        });
    }
    if let Some(val) = object.get("args") {
        let field_path = child_pointer(path, "args");
        if let Ok(map) = Object::parse(val) {
            let _ = map;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "args"),
            code: "required",
        });
    }
    if let Some(val) = object.get("content_hash") {
        let field_path = child_pointer(path, "content_hash");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_8(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_tool_call_request(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("id") {
        let field_path = child_pointer(path, "id");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("name") {
        let field_path = child_pointer(path, "name");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "name"),
            code: "required",
        });
    }
    if let Some(val) = object.get("args") {
        let field_path = child_pointer(path, "args");
        if let Ok(map) = Object::parse(val) {
            let _ = map;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "args"),
            code: "required",
        });
    }
}

fn validate_tool_decl(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("name") {
        let field_path = child_pointer(path, "name");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "name"),
            code: "required",
        });
    }
    if let Some(val) = object.get("description") {
        let field_path = child_pointer(path, "description");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("schema") {
        let field_path = child_pointer(path, "schema");
        if let Ok(map) = Object::parse(val) {
            let _ = map;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_tool_result(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("value") {
        let _ = val;
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "value"),
            code: "required",
        });
    }
    if let Some(val) = object.get("is_error") {
        let field_path = child_pointer(path, "is_error");
        if val.get() != "true" && val.get() != "false" {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "is_error"),
            code: "required",
        });
    }
    if let Some(val) = object.get("duration_ms") {
        let field_path = child_pointer(path, "duration_ms");
        let token = val.get();
        if is_json_number(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_trace(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("trace_id") {
        let field_path = child_pointer(path, "trace_id");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("span_id") {
        let field_path = child_pointer(path, "span_id");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_unanimous_support(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("on_disagreement") {
        let field_path = child_pointer(path, "on_disagreement");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            if items.is_empty() {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minItems",
                });
            }
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_unbuffered_surface(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("interception_points") {
        let field_path = child_pointer(path, "interception_points");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            if items.len() < 4 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minItems",
                });
            }
            if items.len() > 8 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "maxItems",
                });
            }
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("capabilities") {
        let field_path = child_pointer(path, "capabilities");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            let mut seen = HashSet::new();
            let mut has_duplicate = false;
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if let Ok(text) = String::decode(item) {
                    let _ = text;
                } else {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
                if let Ok(text) = String::decode(item) {
                    if !seen.insert(text) {
                        has_duplicate = true;
                    }
                }
            }
            if has_duplicate {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "uniqueItems",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("profiles") {
        let field_path = child_pointer(path, "profiles");
        validate_profile_support(val, &field_path, errors);
    }
    if let Some(val) = object.get("buffered_output") {
        let field_path = child_pointer(path, "buffered_output");
        match val.get() {
            "false" => {}
            "true" => errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "const",
            }),
            _ => errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            }),
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "buffered_output"),
            code: "required",
        });
    }
    if let Some(val) = object.get("exposure_bound") {
        let field_path = child_pointer(path, "exposure_bound");
        if let Ok(text) = String::decode(val) {
            let char_len = text.chars().count();
            if char_len < 1 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minLength",
                });
            }
            if char_len > 512 {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "maxLength",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "exposure_bound"),
            code: "required",
        });
    }
}

fn validate_unresolved_resolution(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("context_identity") {
        let field_path = child_pointer(path, "context_identity");
        if val.get() != "null" && String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "context_identity"),
            code: "required",
        });
    }
    if let Some(val) = object.get("outcome") {
        let field_path = child_pointer(path, "outcome");
        if let Ok(text) = String::decode(val) {
            if text != "unresolved" {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "const",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "outcome"),
            code: "required",
        });
    }
    if object.contains_key("verdict") {
        errors.push(ValidationError {
            pointer: child_pointer(path, "verdict"),
            code: "not",
        });
    }
}

fn validate_usage(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("prompt_tokens") {
        let field_path = child_pointer(path, "prompt_tokens");
        let token = val.get();
        if is_json_integer(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("completion_tokens") {
        let field_path = child_pointer(path, "completion_tokens");
        let token = val.get();
        if is_json_integer(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_verdict_projection(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("warnings") {
        let field_path = child_pointer(path, "warnings");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                validate_warning_projection(item, &item_path, errors);
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("evidence") {
        let field_path = child_pointer(path, "evidence");
        validate_evidence(val, &field_path, errors);
    }
    if let Some(val) = object.get("result_labels") {
        let field_path = child_pointer(path, "result_labels");
        if let Ok(items) = serde_json::from_str::<Vec<Box<RawValue>>>(val.get()) {
            for (idx, item) in items.iter().enumerate() {
                let item_path = format!("{path}/{idx}", path = &field_path);
                if String::decode(item).is_err() {
                    errors.push(ValidationError {
                        pointer: item_path.clone(),
                        code: "type",
                    });
                }
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("approval") {
        let field_path = child_pointer(path, "approval");
        validate_approval_presence(val, &field_path, errors);
    }
}

fn validate_verdict_slot(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("index") {
        let field_path = child_pointer(path, "index");
        let token = val.get();
        if is_json_integer(token) {
            if compare_json_numbers(token, "0") == Ordering::Less {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "minimum",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "index"),
            code: "required",
        });
    }
    if let Some(val) = object.get("decision") {
        let field_path = child_pointer(path, "decision");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    } else {
        errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        });
    }
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("name") {
        let field_path = child_pointer(path, "name");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("substituted_for") {
        let field_path = child_pointer(path, "substituted_for");
        if let Ok(text) = String::decode(val) {
            let _ = text;
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_warning(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if let Ok(text) = String::decode(val) {
            if !match_pattern_9(&text) {
                errors.push(ValidationError {
                    pointer: field_path.clone(),
                    code: "pattern",
                });
            }
        } else {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_warning_projection(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    if let Some(val) = object.get("reason") {
        let field_path = child_pointer(path, "reason");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
    if let Some(val) = object.get("message") {
        let field_path = child_pointer(path, "message");
        if String::decode(val).is_err() {
            errors.push(ValidationError {
                pointer: field_path.clone(),
                code: "type",
            });
        }
    }
}

fn validate_agent_context(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("interception_point") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "interception_point"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "agent_startup" => validate_agent_startup_request(raw, path, errors),
                "input" => validate_input_request(raw, path, errors),
                "pre_model_call" => validate_pre_model_call_request(raw, path, errors),
                "post_model_call" => validate_post_model_call_request(raw, path, errors),
                "pre_tool_call" => validate_pre_tool_call_request(raw, path, errors),
                "post_tool_call" => validate_post_tool_call_request(raw, path, errors),
                "output" => validate_output_request(raw, path, errors),
                "agent_shutdown" => validate_agent_shutdown_request(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "interception_point"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "interception_point"),
                code: "type",
            }),
        },
    }
}

fn validate_approval_resolution(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("outcome") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "outcome"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "approve" => validate_approve_resolution(raw, path, errors),
                "reject" => validate_reject_resolution(raw, path, errors),
                "unresolved" => validate_unresolved_resolution(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "outcome"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "outcome"),
                code: "type",
            }),
        },
    }
}

fn validate_input_hook_response_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("decision") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "allow" => validate_allow_verdict(raw, path, errors),
                "deny" => validate_deny_verdict(raw, path, errors),
                "transform" => validate_input_transform_verdict(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "decision"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "decision"),
                code: "type",
            }),
        },
    }
}

fn validate_non_transform_verdict(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("decision") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "allow" => validate_allow_verdict(raw, path, errors),
                "deny" => validate_deny_verdict(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "decision"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "decision"),
                code: "type",
            }),
        },
    }
}

fn validate_output_hook_response_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("decision") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "allow" => validate_allow_verdict(raw, path, errors),
                "deny" => validate_deny_verdict(raw, path, errors),
                "transform" => validate_output_transform_verdict(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "decision"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "decision"),
                code: "type",
            }),
        },
    }
}

fn validate_post_model_hook_response_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("decision") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "allow" => validate_allow_verdict(raw, path, errors),
                "deny" => validate_deny_verdict(raw, path, errors),
                "transform" => validate_post_model_transform_verdict(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "decision"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "decision"),
                code: "type",
            }),
        },
    }
}

fn validate_post_tool_hook_response_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("decision") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "allow" => validate_allow_verdict(raw, path, errors),
                "deny" => validate_deny_verdict(raw, path, errors),
                "transform" => validate_post_tool_transform_verdict(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "decision"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "decision"),
                code: "type",
            }),
        },
    }
}

fn validate_pre_model_hook_response_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("decision") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "allow" => validate_allow_verdict(raw, path, errors),
                "deny" => validate_deny_verdict(raw, path, errors),
                "transform" => validate_pre_model_transform_verdict(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "decision"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "decision"),
                code: "type",
            }),
        },
    }
}

fn validate_pre_tool_hook_response_verdict(
    raw: &RawValue,
    path: &str,
    errors: &mut Vec<ValidationError>,
) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("decision") {
        None => errors.push(ValidationError {
            pointer: child_pointer(path, "decision"),
            code: "required",
        }),
        Some(tag_raw) => match String::decode(tag_raw) {
            Ok(tag) => match tag.as_str() {
                "allow" => validate_allow_verdict(raw, path, errors),
                "deny" => validate_deny_verdict(raw, path, errors),
                "transform" => validate_pre_tool_transform_verdict(raw, path, errors),
                _ => errors.push(ValidationError {
                    pointer: child_pointer(path, "decision"),
                    code: "const",
                }),
            },
            Err(_) => errors.push(ValidationError {
                pointer: child_pointer(path, "decision"),
                code: "type",
            }),
        },
    }
}

fn validate_surface(raw: &RawValue, path: &str, errors: &mut Vec<ValidationError>) {
    let Ok(object) = Object::parse(raw) else {
        errors.push(ValidationError {
            pointer: path.to_owned(),
            code: "type",
        });
        return;
    };
    match object.get("buffered_output") {
        None => validate_buffered_surface(raw, path, errors),
        Some(tag_raw) => match tag_raw.get() {
            "true" => validate_buffered_surface(raw, path, errors),
            "false" => validate_unbuffered_surface(raw, path, errors),
            _ => errors.push(ValidationError {
                pointer: child_pointer(path, "buffered_output"),
                code: "type",
            }),
        },
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum SchemaNode {
    Leaf,
    AgentContext,
    AgentInit,
    AgentShutdownHookResponse,
    AgentShutdownRequest,
    AgentStartupHookResponse,
    AgentStartupRequest,
    AllowVerdict,
    ApprovalConfig,
    ApprovalPresence,
    ApprovalRequest,
    ApprovalResolution,
    ApproveResolution,
    ArrayOfBinding,
    ArrayOfLeaf,
    ArrayOfMessage,
    ArrayOfToolCallRequest,
    ArrayOfToolDecl,
    ArrayOfVerdictSlot,
    ArrayOfWarning,
    ArrayOfWarningProjection,
    Binding,
    BufferedSurface,
    CompositionConfig,
    Configuration,
    DenyVerdict,
    Evidence,
    FailureConfig,
    FirstDenySupport,
    Host,
    HostDeclaration,
    Input,
    InputHookResponse,
    InputHookResponseVerdict,
    InputHookTransform,
    InputRequest,
    InputTransformVerdict,
    InterceptionRecord,
    InterceptionRecordComposition,
    LiftableDeny,
    Message,
    Model,
    NonTransformVerdict,
    Output,
    OutputHookResponse,
    OutputHookResponseVerdict,
    OutputHookTransform,
    OutputRequest,
    OutputTransformVerdict,
    PostModelCallRequest,
    PostModelHookResponse,
    PostModelHookResponseVerdict,
    PostModelHookTransform,
    PostModelTransformVerdict,
    PostToolCallRequest,
    PostToolHookResponse,
    PostToolHookResponseVerdict,
    PostToolHookTransform,
    PostToolTransformVerdict,
    PostureConfig,
    PreModelCallRequest,
    PreModelHookResponse,
    PreModelHookResponseVerdict,
    PreModelHookTransform,
    PreModelTransformVerdict,
    PreToolCallRequest,
    PreToolHookResponse,
    PreToolHookResponseVerdict,
    PreToolHookTransform,
    PreToolTransformVerdict,
    ProfileSupport,
    RecordsConfig,
    RejectResolution,
    Response,
    RunAllSupport,
    StrictestSupport,
    Summary,
    Surface,
    TimeoutsConfig,
    ToolCall,
    ToolCallRequest,
    ToolDecl,
    ToolResult,
    Trace,
    UnanimousSupport,
    UnbufferedSurface,
    UnresolvedResolution,
    Usage,
    VerdictProjection,
    VerdictSlot,
    Warning,
    WarningProjection,
}

fn root_schema_node(root: SchemaRoot) -> SchemaNode {
    match root {
        SchemaRoot::AgentContext => SchemaNode::AgentContext,
        SchemaRoot::AgentShutdownHookResponse => SchemaNode::AgentShutdownHookResponse,
        SchemaRoot::AgentShutdownRequest => SchemaNode::AgentShutdownRequest,
        SchemaRoot::AgentStartupHookResponse => SchemaNode::AgentStartupHookResponse,
        SchemaRoot::AgentStartupRequest => SchemaNode::AgentStartupRequest,
        SchemaRoot::ApprovalRequest => SchemaNode::ApprovalRequest,
        SchemaRoot::ApprovalResolution => SchemaNode::ApprovalResolution,
        SchemaRoot::DeclarationErrorCode => SchemaNode::Leaf,
        SchemaRoot::HostDeclaration => SchemaNode::HostDeclaration,
        SchemaRoot::HostErrorReason => SchemaNode::Leaf,
        SchemaRoot::HostWarningReason => SchemaNode::Leaf,
        SchemaRoot::InputHookResponse => SchemaNode::InputHookResponse,
        SchemaRoot::InputRequest => SchemaNode::InputRequest,
        SchemaRoot::InterceptionPoint => SchemaNode::Leaf,
        SchemaRoot::InterceptionRecord => SchemaNode::InterceptionRecord,
        SchemaRoot::OutputHookResponse => SchemaNode::OutputHookResponse,
        SchemaRoot::OutputRequest => SchemaNode::OutputRequest,
        SchemaRoot::PostModelCallRequest => SchemaNode::PostModelCallRequest,
        SchemaRoot::PostModelHookResponse => SchemaNode::PostModelHookResponse,
        SchemaRoot::PostToolCallRequest => SchemaNode::PostToolCallRequest,
        SchemaRoot::PostToolHookResponse => SchemaNode::PostToolHookResponse,
        SchemaRoot::PreModelCallRequest => SchemaNode::PreModelCallRequest,
        SchemaRoot::PreModelHookResponse => SchemaNode::PreModelHookResponse,
        SchemaRoot::PreToolCallRequest => SchemaNode::PreToolCallRequest,
        SchemaRoot::PreToolHookResponse => SchemaNode::PreToolHookResponse,
    }
}

fn expand_node(node: SchemaNode, out: &mut Vec<SchemaNode>) {
    match node {
        SchemaNode::AgentContext => {
            expand_node(SchemaNode::AgentStartupRequest, out);
            expand_node(SchemaNode::InputRequest, out);
            expand_node(SchemaNode::PreModelCallRequest, out);
            expand_node(SchemaNode::PostModelCallRequest, out);
            expand_node(SchemaNode::PreToolCallRequest, out);
            expand_node(SchemaNode::PostToolCallRequest, out);
            expand_node(SchemaNode::OutputRequest, out);
            expand_node(SchemaNode::AgentShutdownRequest, out);
        }
        SchemaNode::ApprovalResolution => {
            expand_node(SchemaNode::ApproveResolution, out);
            expand_node(SchemaNode::RejectResolution, out);
            expand_node(SchemaNode::UnresolvedResolution, out);
        }
        SchemaNode::InputHookResponseVerdict => {
            expand_node(SchemaNode::AllowVerdict, out);
            expand_node(SchemaNode::DenyVerdict, out);
            expand_node(SchemaNode::InputTransformVerdict, out);
        }
        SchemaNode::NonTransformVerdict => {
            expand_node(SchemaNode::AllowVerdict, out);
            expand_node(SchemaNode::DenyVerdict, out);
        }
        SchemaNode::OutputHookResponseVerdict => {
            expand_node(SchemaNode::AllowVerdict, out);
            expand_node(SchemaNode::DenyVerdict, out);
            expand_node(SchemaNode::OutputTransformVerdict, out);
        }
        SchemaNode::PostModelHookResponseVerdict => {
            expand_node(SchemaNode::AllowVerdict, out);
            expand_node(SchemaNode::DenyVerdict, out);
            expand_node(SchemaNode::PostModelTransformVerdict, out);
        }
        SchemaNode::PostToolHookResponseVerdict => {
            expand_node(SchemaNode::AllowVerdict, out);
            expand_node(SchemaNode::DenyVerdict, out);
            expand_node(SchemaNode::PostToolTransformVerdict, out);
        }
        SchemaNode::PreModelHookResponseVerdict => {
            expand_node(SchemaNode::AllowVerdict, out);
            expand_node(SchemaNode::DenyVerdict, out);
            expand_node(SchemaNode::PreModelTransformVerdict, out);
        }
        SchemaNode::PreToolHookResponseVerdict => {
            expand_node(SchemaNode::AllowVerdict, out);
            expand_node(SchemaNode::DenyVerdict, out);
            expand_node(SchemaNode::PreToolTransformVerdict, out);
        }
        SchemaNode::Surface => {
            expand_node(SchemaNode::BufferedSurface, out);
            expand_node(SchemaNode::UnbufferedSurface, out);
        }
        other => {
            if !out.contains(&other) {
                out.push(other);
            }
        }
    }
}

fn step_property(node: SchemaNode, key: &str) -> Option<SchemaNode> {
    match (node, key) {
        (SchemaNode::AgentInit, "tools_registered") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::AgentShutdownHookResponse, "verdict") => Some(SchemaNode::NonTransformVerdict),
        (SchemaNode::AgentShutdownHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentShutdownRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentShutdownRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentShutdownRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::AgentShutdownRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentShutdownRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentShutdownRequest, "summary") => Some(SchemaNode::Summary),
        (SchemaNode::AgentStartupHookResponse, "verdict") => Some(SchemaNode::NonTransformVerdict),
        (SchemaNode::AgentStartupHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentStartupRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentStartupRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentStartupRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::AgentStartupRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentStartupRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::AgentStartupRequest, "agent_init") => Some(SchemaNode::AgentInit),
        (SchemaNode::AllowVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::AllowVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::AllowVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::AllowVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::AllowVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::AllowVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::ApprovalConfig, "resolver") => Some(SchemaNode::Leaf),
        (SchemaNode::ApprovalConfig, "redactor") => Some(SchemaNode::Leaf),
        (SchemaNode::ApprovalRequest, "context_identity") => Some(SchemaNode::Leaf),
        (SchemaNode::ApprovalRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::ApprovalRequest, "verdict") => Some(SchemaNode::LiftableDeny),
        (SchemaNode::ApprovalRequest, "context") => Some(SchemaNode::AgentContext),
        (SchemaNode::ApproveResolution, "context_identity") => Some(SchemaNode::Leaf),
        (SchemaNode::ApproveResolution, "outcome") => Some(SchemaNode::Leaf),
        (SchemaNode::ApproveResolution, "verdict") => Some(SchemaNode::AllowVerdict),
        (SchemaNode::Binding, "id") => Some(SchemaNode::Leaf),
        (SchemaNode::Binding, "kind") => Some(SchemaNode::Leaf),
        (SchemaNode::Binding, "config") => Some(SchemaNode::Leaf),
        (SchemaNode::Binding, "at") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::Binding, "timeout_ms") => Some(SchemaNode::Leaf),
        (SchemaNode::Binding, "on_error") => Some(SchemaNode::Leaf),
        (SchemaNode::BufferedSurface, "interception_points") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::BufferedSurface, "capabilities") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::BufferedSurface, "profiles") => Some(SchemaNode::ProfileSupport),
        (SchemaNode::BufferedSurface, "buffered_output") => Some(SchemaNode::Leaf),
        (SchemaNode::BufferedSurface, "exposure_bound") => Some(SchemaNode::Leaf),
        (SchemaNode::CompositionConfig, "profile") => Some(SchemaNode::Leaf),
        (SchemaNode::CompositionConfig, "on_approval") => Some(SchemaNode::Leaf),
        (SchemaNode::CompositionConfig, "on_disagreement") => Some(SchemaNode::Leaf),
        (SchemaNode::CompositionConfig, "on_transform_conflict") => Some(SchemaNode::Leaf),
        (SchemaNode::Configuration, "mode") => Some(SchemaNode::Leaf),
        (SchemaNode::Configuration, "composition") => Some(SchemaNode::CompositionConfig),
        (SchemaNode::Configuration, "identity_provider") => Some(SchemaNode::Leaf),
        (SchemaNode::Configuration, "approval") => Some(SchemaNode::ApprovalConfig),
        (SchemaNode::Configuration, "posture") => Some(SchemaNode::PostureConfig),
        (SchemaNode::Configuration, "timeouts") => Some(SchemaNode::TimeoutsConfig),
        (SchemaNode::Configuration, "records") => Some(SchemaNode::RecordsConfig),
        (SchemaNode::Configuration, "failure") => Some(SchemaNode::FailureConfig),
        (SchemaNode::DenyVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::DenyVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::DenyVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::DenyVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::DenyVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::DenyVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::DenyVerdict, "approval") => Some(SchemaNode::Leaf),
        (SchemaNode::Evidence, "artefact") => Some(SchemaNode::Leaf),
        (SchemaNode::Evidence, "verification_pointers") => Some(SchemaNode::Leaf),
        (SchemaNode::FailureConfig, "on_error") => Some(SchemaNode::Leaf),
        (SchemaNode::FirstDenySupport, "on_approval") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::Host, "name") => Some(SchemaNode::Leaf),
        (SchemaNode::Host, "version") => Some(SchemaNode::Leaf),
        (SchemaNode::HostDeclaration, "configuration") => Some(SchemaNode::Configuration),
        (SchemaNode::HostDeclaration, "bindings") => Some(SchemaNode::ArrayOfBinding),
        (SchemaNode::HostDeclaration, "$schema") => Some(SchemaNode::Leaf),
        (SchemaNode::HostDeclaration, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::HostDeclaration, "id") => Some(SchemaNode::Leaf),
        (SchemaNode::HostDeclaration, "host") => Some(SchemaNode::Host),
        (SchemaNode::HostDeclaration, "surface") => Some(SchemaNode::Surface),
        (SchemaNode::HostDeclaration, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::Input, "content") => Some(SchemaNode::Leaf),
        (SchemaNode::Input, "role") => Some(SchemaNode::Leaf),
        (SchemaNode::InputHookResponse, "verdict") => Some(SchemaNode::InputHookResponseVerdict),
        (SchemaNode::InputHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::InputHookTransform, "input") => Some(SchemaNode::Input),
        (SchemaNode::InputRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::InputRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::InputRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::InputRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::InputRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::InputRequest, "input") => Some(SchemaNode::Input),
        (SchemaNode::InputTransformVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::InputTransformVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::InputTransformVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::InputTransformVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::InputTransformVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::InputTransformVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::InputTransformVerdict, "transform") => Some(SchemaNode::InputHookTransform),
        (SchemaNode::InterceptionRecord, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "mode") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "verdict") => Some(SchemaNode::VerdictProjection),
        (SchemaNode::InterceptionRecord, "input_identity") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "enforced_identity") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "identity_provider") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::InterceptionRecord, "decided_by") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "composition") => {
            Some(SchemaNode::InterceptionRecordComposition)
        }
        (SchemaNode::InterceptionRecord, "verdicts") => Some(SchemaNode::ArrayOfVerdictSlot),
        (SchemaNode::InterceptionRecord, "fold_truncated") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "resolved_by") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecord, "interceptors_registered") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecordComposition, "profile") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecordComposition, "on_approval") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecordComposition, "on_disagreement") => Some(SchemaNode::Leaf),
        (SchemaNode::InterceptionRecordComposition, "on_transform_conflict") => {
            Some(SchemaNode::Leaf)
        }
        (SchemaNode::LiftableDeny, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::Message, "role") => Some(SchemaNode::Leaf),
        (SchemaNode::Message, "content") => Some(SchemaNode::Leaf),
        (SchemaNode::Model, "id") => Some(SchemaNode::Leaf),
        (SchemaNode::Model, "vendor") => Some(SchemaNode::Leaf),
        (SchemaNode::Model, "params") => Some(SchemaNode::Leaf),
        (SchemaNode::Output, "content") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputHookResponse, "verdict") => Some(SchemaNode::OutputHookResponseVerdict),
        (SchemaNode::OutputHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputHookTransform, "output") => Some(SchemaNode::Output),
        (SchemaNode::OutputRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::OutputRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputRequest, "output") => Some(SchemaNode::Output),
        (SchemaNode::OutputTransformVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputTransformVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputTransformVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::OutputTransformVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::OutputTransformVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::OutputTransformVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::OutputTransformVerdict, "transform") => Some(SchemaNode::OutputHookTransform),
        (SchemaNode::PostModelCallRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelCallRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelCallRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::PostModelCallRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelCallRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelCallRequest, "model") => Some(SchemaNode::Model),
        (SchemaNode::PostModelCallRequest, "response") => Some(SchemaNode::Response),
        (SchemaNode::PostModelCallRequest, "request_id") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelCallRequest, "usage") => Some(SchemaNode::Usage),
        (SchemaNode::PostModelHookResponse, "verdict") => {
            Some(SchemaNode::PostModelHookResponseVerdict)
        }
        (SchemaNode::PostModelHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelHookTransform, "response") => Some(SchemaNode::Response),
        (SchemaNode::PostModelTransformVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelTransformVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelTransformVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::PostModelTransformVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::PostModelTransformVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::PostModelTransformVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::PostModelTransformVerdict, "transform") => {
            Some(SchemaNode::PostModelHookTransform)
        }
        (SchemaNode::PostToolCallRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolCallRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolCallRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::PostToolCallRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolCallRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolCallRequest, "tool_call") => Some(SchemaNode::ToolCall),
        (SchemaNode::PostToolCallRequest, "tool_result") => Some(SchemaNode::ToolResult),
        (SchemaNode::PostToolHookResponse, "verdict") => {
            Some(SchemaNode::PostToolHookResponseVerdict)
        }
        (SchemaNode::PostToolHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolHookTransform, "value") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolTransformVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolTransformVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolTransformVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::PostToolTransformVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::PostToolTransformVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::PostToolTransformVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::PostToolTransformVerdict, "transform") => {
            Some(SchemaNode::PostToolHookTransform)
        }
        (SchemaNode::PostureConfig, "tool_seam_host_error") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelCallRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelCallRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelCallRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::PreModelCallRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelCallRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelCallRequest, "model") => Some(SchemaNode::Model),
        (SchemaNode::PreModelCallRequest, "messages") => Some(SchemaNode::ArrayOfMessage),
        (SchemaNode::PreModelCallRequest, "tools") => Some(SchemaNode::ArrayOfToolDecl),
        (SchemaNode::PreModelCallRequest, "request_id") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelHookResponse, "verdict") => {
            Some(SchemaNode::PreModelHookResponseVerdict)
        }
        (SchemaNode::PreModelHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelHookTransform, "messages") => Some(SchemaNode::ArrayOfMessage),
        (SchemaNode::PreModelTransformVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelTransformVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelTransformVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::PreModelTransformVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::PreModelTransformVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::PreModelTransformVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::PreModelTransformVerdict, "transform") => {
            Some(SchemaNode::PreModelHookTransform)
        }
        (SchemaNode::PreToolCallRequest, "spec") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolCallRequest, "timestamp") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolCallRequest, "trace") => Some(SchemaNode::Trace),
        (SchemaNode::PreToolCallRequest, "interception_point") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolCallRequest, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolCallRequest, "tool_call") => Some(SchemaNode::ToolCall),
        (SchemaNode::PreToolHookResponse, "verdict") => {
            Some(SchemaNode::PreToolHookResponseVerdict)
        }
        (SchemaNode::PreToolHookResponse, "extensions") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolHookTransform, "args") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolTransformVerdict, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolTransformVerdict, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolTransformVerdict, "warnings") => Some(SchemaNode::ArrayOfWarning),
        (SchemaNode::PreToolTransformVerdict, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::PreToolTransformVerdict, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::PreToolTransformVerdict, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::PreToolTransformVerdict, "transform") => {
            Some(SchemaNode::PreToolHookTransform)
        }
        (SchemaNode::ProfileSupport, "sequential/first_deny") => Some(SchemaNode::FirstDenySupport),
        (SchemaNode::ProfileSupport, "sequential/run_all") => Some(SchemaNode::RunAllSupport),
        (SchemaNode::ProfileSupport, "parallel/strictest") => Some(SchemaNode::StrictestSupport),
        (SchemaNode::ProfileSupport, "parallel/unanimous") => Some(SchemaNode::UnanimousSupport),
        (SchemaNode::RecordsConfig, "max_buffered") => Some(SchemaNode::Leaf),
        (SchemaNode::RejectResolution, "context_identity") => Some(SchemaNode::Leaf),
        (SchemaNode::RejectResolution, "outcome") => Some(SchemaNode::Leaf),
        (SchemaNode::RejectResolution, "verdict") => Some(SchemaNode::DenyVerdict),
        (SchemaNode::Response, "content") => Some(SchemaNode::Leaf),
        (SchemaNode::Response, "tool_calls") => Some(SchemaNode::ArrayOfToolCallRequest),
        (SchemaNode::Response, "finish_reason") => Some(SchemaNode::Leaf),
        (SchemaNode::StrictestSupport, "on_transform_conflict") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::Summary, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::Summary, "tool_calls") => Some(SchemaNode::Leaf),
        (SchemaNode::Summary, "errors") => Some(SchemaNode::Leaf),
        (SchemaNode::Summary, "duration_seconds") => Some(SchemaNode::Leaf),
        (SchemaNode::TimeoutsConfig, "interceptor_ms") => Some(SchemaNode::Leaf),
        (SchemaNode::TimeoutsConfig, "approval_resolver_ms") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolCall, "id") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolCall, "name") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolCall, "args") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolCall, "content_hash") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolCallRequest, "id") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolCallRequest, "name") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolCallRequest, "args") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolDecl, "name") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolDecl, "description") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolDecl, "schema") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolResult, "value") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolResult, "is_error") => Some(SchemaNode::Leaf),
        (SchemaNode::ToolResult, "duration_ms") => Some(SchemaNode::Leaf),
        (SchemaNode::Trace, "trace_id") => Some(SchemaNode::Leaf),
        (SchemaNode::Trace, "span_id") => Some(SchemaNode::Leaf),
        (SchemaNode::UnanimousSupport, "on_disagreement") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::UnbufferedSurface, "interception_points") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::UnbufferedSurface, "capabilities") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::UnbufferedSurface, "profiles") => Some(SchemaNode::ProfileSupport),
        (SchemaNode::UnbufferedSurface, "buffered_output") => Some(SchemaNode::Leaf),
        (SchemaNode::UnbufferedSurface, "exposure_bound") => Some(SchemaNode::Leaf),
        (SchemaNode::UnresolvedResolution, "context_identity") => Some(SchemaNode::Leaf),
        (SchemaNode::UnresolvedResolution, "outcome") => Some(SchemaNode::Leaf),
        (SchemaNode::UnresolvedResolution, "verdict") => Some(SchemaNode::Leaf),
        (SchemaNode::Usage, "prompt_tokens") => Some(SchemaNode::Leaf),
        (SchemaNode::Usage, "completion_tokens") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictProjection, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictProjection, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictProjection, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictProjection, "warnings") => Some(SchemaNode::ArrayOfWarningProjection),
        (SchemaNode::VerdictProjection, "evidence") => Some(SchemaNode::Evidence),
        (SchemaNode::VerdictProjection, "result_labels") => Some(SchemaNode::ArrayOfLeaf),
        (SchemaNode::VerdictProjection, "approval") => Some(SchemaNode::ApprovalPresence),
        (SchemaNode::VerdictSlot, "index") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictSlot, "decision") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictSlot, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictSlot, "name") => Some(SchemaNode::Leaf),
        (SchemaNode::VerdictSlot, "substituted_for") => Some(SchemaNode::Leaf),
        (SchemaNode::Warning, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::Warning, "message") => Some(SchemaNode::Leaf),
        (SchemaNode::WarningProjection, "reason") => Some(SchemaNode::Leaf),
        (SchemaNode::WarningProjection, "message") => Some(SchemaNode::Leaf),
        _ => None,
    }
}

fn step_array(node: SchemaNode) -> Option<SchemaNode> {
    match node {
        SchemaNode::ArrayOfBinding => Some(SchemaNode::Binding),
        SchemaNode::ArrayOfLeaf => Some(SchemaNode::Leaf),
        SchemaNode::ArrayOfMessage => Some(SchemaNode::Message),
        SchemaNode::ArrayOfToolCallRequest => Some(SchemaNode::ToolCallRequest),
        SchemaNode::ArrayOfToolDecl => Some(SchemaNode::ToolDecl),
        SchemaNode::ArrayOfVerdictSlot => Some(SchemaNode::VerdictSlot),
        SchemaNode::ArrayOfWarning => Some(SchemaNode::Warning),
        SchemaNode::ArrayOfWarningProjection => Some(SchemaNode::WarningProjection),
        _ => None,
    }
}

/// Restricts a JSON Pointer to schema-declared property names and array
/// indices along the TypeSpec schema graph for `root`, stopping at the first
/// opaque map, `unknown` value, primitive, or undeclared key.
pub fn sanitize_pointer(root: SchemaRoot, pointer: &str) -> String {
    let Some(rest) = pointer.strip_prefix('/') else {
        return String::new();
    };
    let mut current = Vec::new();
    expand_node(root_schema_node(root), &mut current);
    let mut sanitized = String::new();
    for raw_segment in rest.split('/') {
        let Some(segment) = unescape_pointer_segment(raw_segment) else {
            break;
        };
        let mut next = Vec::new();
        for &node in &current {
            if let Some(child) = step_property(node, &segment) {
                expand_node(child, &mut next);
            }
        }
        if !next.is_empty() {
            sanitized.push('/');
            sanitized.push_str(&escape_pointer_segment(&segment));
            current = next;
            continue;
        }
        if is_rfc6901_index(&segment) {
            for &node in &current {
                if let Some(elem) = step_array(node) {
                    expand_node(elem, &mut next);
                }
            }
            if !next.is_empty() {
                sanitized.push('/');
                sanitized.push_str(&segment);
                current = next;
                continue;
            }
        }
        break;
    }
    sanitized
}
