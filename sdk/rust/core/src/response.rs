// Copyright (c) Microsoft. All rights reserved.

//! Optional hosted/cross-process interceptor response envelope (§5.5).

use crate::types::{AgentContext, HostError, SpecVersion, Verdict};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;

/// Maximum RFC 8785 canonical byte length of `extensions` (§5.5).
pub const RESPONSE_METADATA_MAX_BYTES: usize = 65_536;

/// A normalized transport response. A bare Verdict parses to this shape with
/// no extensions; serialization emits the bare Verdict when extensions are
/// empty (§5.5).
#[derive(Debug, Clone, PartialEq)]
pub struct InterceptorResponse {
    pub verdict: Verdict,
    pub extensions: BTreeMap<String, Value>,
}

impl InterceptorResponse {
    /// Parse a JSON value. Use [`from_json`] when duplicate-member rejection
    /// must be enforced on raw transport text.
    pub fn from_wire(raw: &Value, spec: SpecVersion) -> Result<Self, (HostError, String)> {
        Self::decode(raw, false, |v| crate::verdict::from_wire(v, spec))
    }

    fn decode(
        raw: &Value,
        allow_unknown_root: bool,
        verdict_from_wire: impl Fn(&Value) -> Result<Verdict, (HostError, String)>,
    ) -> Result<Self, (HostError, String)> {
        crate::verdict::check_json_domain(raw)?;
        let Some(obj) = raw.as_object() else {
            return Err((
                HostError::VerdictInvalid,
                "interceptor response must be a JSON object (§5.5)".into(),
            ));
        };
        if !obj.contains_key("verdict") {
            return Ok(Self {
                verdict: verdict_from_wire(raw)?,
                extensions: BTreeMap::new(),
            });
        }

        if !allow_unknown_root {
            for key in obj.keys() {
                if !matches!(key.as_str(), "verdict" | "extensions") {
                    return Err((
                        HostError::VerdictInvalid,
                        "interceptor response contains an unknown root member (§5.5)".into(),
                    ));
                }
            }
        }
        let verdict = verdict_from_wire(&obj["verdict"])?;
        let extensions = match obj.get("extensions") {
            None => None,
            Some(value @ Value::Object(object)) => {
                for namespace in object.keys() {
                    if !valid_namespace(namespace) {
                        return Err((
                            HostError::VerdictInvalid,
                            "interceptor response contains an invalid extension namespace (§5.5)"
                                .into(),
                        ));
                    }
                }
                Some(value)
            }
            Some(_) => {
                return Err((
                    HostError::VerdictInvalid,
                    "interceptor response extensions must be an object (§5.5)".into(),
                ))
            }
        };

        if let Some(metadata) = extensions {
            crate::canonical::check_i_json(metadata, "$").map_err(|_| {
                (
                    HostError::VerdictInvalid,
                    "response metadata integer exceeds 2^53; encode it as a string (§4.4)".into(),
                )
            })?;
        }
        let metadata_bytes = extensions
            .map(|value| crate::canonical::canonical_json(value).len())
            .unwrap_or_default();
        if metadata_bytes > RESPONSE_METADATA_MAX_BYTES {
            return Err((
                HostError::VerdictInvalid,
                format!(
                    "interceptor response metadata canonical size {metadata_bytes} exceeds {RESPONSE_METADATA_MAX_BYTES} bytes (§5.5)"
                ),
            ));
        }

        Ok(Self {
            verdict,
            extensions: extensions
                .and_then(Value::as_object)
                .map(|object| object.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default(),
        })
    }

    /// Reject duplicates during JSON parsing and unsafe metadata integer tokens
    /// before `from_wire` checks depth, metadata I-JSON, Verdict semantics and size.
    pub fn from_json(text: &str, spec: SpecVersion) -> Result<Self, (HostError, String)> {
        let raw = parse_checked(text)?;
        if raw.get("verdict").is_some() {
            let members: BTreeMap<String, &serde_json::value::RawValue> =
                serde_json::from_str(text).map_err(|_| {
                    (
                        HostError::VerdictInvalid,
                        "response must be an object".into(),
                    )
                })?;
            if let Some(metadata) = members.get("extensions") {
                // Verdict transform values retain the existing §5.2/§10.2
                // application checks; only new transport metadata is scanned here.
                crate::canonical::scan_raw_integer_domain(metadata.get())
                    .map_err(|(_, detail)| (HostError::VerdictInvalid, detail))?;
            }
        }
        Self::from_wire(&raw, spec)
    }

    /// Always serialize the normalized envelope shape.
    pub fn to_envelope_value(&self) -> Value {
        let mut out = Map::new();
        out.insert(
            "verdict".into(),
            serde_json::to_value(&self.verdict).expect("verdict serialize"),
        );
        if !self.extensions.is_empty() {
            out.insert(
                "extensions".into(),
                serde_json::to_value(&self.extensions).expect("extensions serialize"),
            );
        }
        Value::Object(out)
    }

    /// Serialize a bare Verdict when no transport metadata is present.
    pub fn to_wire_value(&self) -> Value {
        if self.extensions.is_empty() {
            serde_json::to_value(&self.verdict).expect("verdict serialize")
        } else {
            self.to_envelope_value()
        }
    }
}

/// Decode a draft `PreToolHookResponse` for a Rust interceptor bound at
/// `pre_tool_call` (draft §5.2.5). A transform replaces all arguments.
/// The returned in-process verdict is not the draft wire representation.
/// Unknown members on the open draft objects are ignored (§4.5), while
/// every non-replacement member must stay within the I-JSON domain (§4.3).
/// Extensions are validated as provider metadata and do not enter the verdict.
/// Provider responses cannot claim a specification-reserved extension namespace.
///
/// Pass the actual, schema-validated request supplied to the interceptor.
/// For a valid pre-tool request the sole writable member is an open JSON
/// object: replacing it with another object preserves the strict request
/// shape. Use the emitter's effective arguments, not a pre-emission copy.
pub fn draft_pre_tool_verdict_from_json(
    ctx: &AgentContext,
    text: &str,
) -> Result<Verdict, (HostError, String)> {
    if SpecVersion::of_context(ctx) != Some(SpecVersion::Draft)
        || ctx.get("interception_point").and_then(Value::as_str) != Some("pre_tool_call")
    {
        return Err((
            HostError::ContextInvalid,
            "expected a draft pre_tool_call context".into(),
        ));
    }
    let raw = parse_checked_as(text, ResponseFormat::DraftPreTool)?;
    if raw.get("verdict").is_none() {
        return Err((HostError::VerdictInvalid, "missing verdict envelope".into()));
    }
    // Every member of the open response except a transform verdict's
    // replacement args must stay within the I-JSON domain (§4.3, §4.5).
    check_draft_pre_tool_i_json(&raw)?;
    if raw
        .get("extensions")
        .and_then(Value::as_object)
        .is_some_and(|ext| {
            ["agent_hooks", "acs", "ctk"]
                .iter()
                .any(|key| ext.contains_key(*key))
        })
    {
        return Err((
            HostError::VerdictInvalid,
            "reserved response extension namespace (§5.5)".into(),
        ));
    }
    Ok(InterceptorResponse::decode(&raw, true, crate::verdict::from_draft_pre_tool_wire)?.verdict)
}

fn check_draft_pre_tool_i_json(raw: &Value) -> Result<(), (HostError, String)> {
    crate::verdict::check_json_domain(raw)?;
    let err = |_| {
        (
            HostError::VerdictInvalid,
            "response integer exceeds 2^53; encode it as a string (§4.3)".into(),
        )
    };
    let Some(root) = raw.as_object() else {
        return Ok(());
    };
    for (key, value) in root {
        if key != "verdict" {
            crate::canonical::check_i_json(value, "$").map_err(err)?;
            continue;
        }
        let Some(verdict) = value.as_object() else {
            crate::canonical::check_i_json(value, "$").map_err(err)?;
            continue;
        };
        let is_transform = verdict.get("decision").and_then(Value::as_str) == Some("transform");
        for (vkey, vval) in verdict {
            if is_transform && vkey == "transform" {
                if let Some(transform) = vval.as_object() {
                    for (tkey, tval) in transform {
                        if tkey != "args" {
                            crate::canonical::check_i_json(tval, "$").map_err(err)?;
                        }
                    }
                    continue;
                }
            }
            crate::canonical::check_i_json(vval, "$").map_err(err)?;
        }
    }
    Ok(())
}

impl Serialize for InterceptorResponse {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_wire_value().serialize(serializer)
    }
}

fn valid_namespace(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[derive(Clone, Copy)]
enum ResponseFormat {
    Legacy,
    DraftPreTool,
}

impl ResponseFormat {
    fn number(self, text: &str) -> serde_json::Result<serde_json::Number> {
        use serde_json::Number;
        match self {
            Self::Legacy => {
                let n = text.parse::<Number>()?;
                if n.is_u64() || n.is_i64() {
                    Ok(n)
                } else {
                    n.as_f64()
                        .and_then(Number::from_f64)
                        .ok_or_else(|| de::Error::custom("non-finite number"))
                }
            }
            Self::DraftPreTool if text.contains(['.', 'e', 'E']) => {
                // RawValue already checked JSON syntax. Round to the nearest
                // binary64 independently of serde_json's optional features.
                text.parse::<f64>()
                    .ok()
                    .and_then(Number::from_f64)
                    .ok_or_else(|| de::Error::custom("non-finite number"))
            }
            Self::DraftPreTool => {
                // Never let an integer token fall back to a rounded float.
                // The identity provider checks the narrower range at finalize.
                let n = if text.starts_with('-') {
                    text.parse::<i64>().map(Number::from)
                } else {
                    text.parse::<u64>().map(Number::from)
                };
                n.map_err(|_| {
                    de::Error::custom("integer outside Rust JSON range; encode it as a string")
                })
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Checked {
    depth: usize,
    format: ResponseFormat,
}

impl Checked {
    fn child(self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self
        }
    }
}

impl<'de> DeserializeSeed<'de> for Checked {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        if self.depth >= crate::canonical::MAX_DEPTH {
            return Err(de::Error::custom("response exceeds the JSON nesting limit"));
        }
        let text = <&RawValue>::deserialize(d)?.get();
        let mut input = serde_json::Deserializer::from_str(text);
        // With serde_json/arbitrary_precision, deserialize_any presents some
        // numbers as synthetic maps. Dispatch on the actual wire token so a
        // decimal can't become an object (or a real object become a number).
        match text.as_bytes()[0] {
            b'{' => input.deserialize_map(self),
            b'[' => input.deserialize_seq(self),
            b'-' | b'0'..=b'9' => self.format.number(text).map(Value::Number),
            _ => Value::deserialize(&mut input),
        }
        .map_err(de::Error::custom)
    }
}

impl<'de> Visitor<'de> for Checked {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(value) = seq.next_element_seed(self.child())? {
            out.push(value);
        }
        Ok(Value::Array(out))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if out.contains_key(&key) {
                return Err(de::Error::custom("duplicate object member"));
            }
            let value = map.next_value_seed(self.child())?;
            out.insert(key, value);
        }
        Ok(Value::Object(out))
    }
}

pub(crate) fn parse_checked(text: &str) -> Result<Value, (HostError, String)> {
    parse_checked_as(text, ResponseFormat::Legacy)
}

fn parse_checked_as(text: &str, format: ResponseFormat) -> Result<Value, (HostError, String)> {
    // RawValue locates the end of a subtree before invoking Checked. Bound
    // that initial scan without allocating a stack; serde checks the grammar.
    let container_limit = match format {
        // The released serde_json visitor rejected the 128th open container.
        ResponseFormat::Legacy => crate::canonical::MAX_DEPTH - 1,
        ResponseFormat::DraftPreTool => crate::canonical::MAX_DEPTH,
    };
    let mut depth = 0usize;
    let mut quoted = false;
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        match b {
            b'\\' if quoted => {
                bytes.next();
            }
            b'"' => quoted = !quoted,
            b'[' | b'{' if !quoted => {
                depth += 1;
                if depth > container_limit {
                    return Err((
                        HostError::VerdictInvalid,
                        "response exceeds the JSON nesting limit".into(),
                    ));
                }
            }
            b']' | b'}' if !quoted => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let value = Checked { depth: 0, format }
        .deserialize(&mut deserializer)
        .map_err(|e| {
            (
                HostError::VerdictInvalid,
                format!("invalid result JSON: {e}"),
            )
        })?;
    deserializer.end().map_err(|e| {
        (
            HostError::VerdictInvalid,
            format!("trailing content after interceptor response: {e}"),
        )
    })?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::SpecVersion;
    use serde_json::json;

    #[test]
    fn raw_nesting_limit_precedes_subtree_parsing() {
        let depth = crate::canonical::MAX_DEPTH;
        // The last container is empty, so the deepest value is at the limit.
        let at_limit = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        assert!(parse_checked_as(&at_limit, ResponseFormat::DraftPreTool).is_ok());
        assert!(parse_checked(&at_limit).is_err());

        // Even an incomplete subtree must hit the limit before a raw-value
        // deserializer tries to find its end.
        let too_deep = "[".repeat(depth + 1);
        let (error, detail) = parse_checked(&too_deep).unwrap_err();
        assert_eq!(error, HostError::VerdictInvalid);
        assert!(detail.contains("nesting limit"), "{detail}");

        let quoted = json!({"data": format!("\\\"{}\\", "[{".repeat(depth))});
        assert_eq!(parse_checked(&quoted.to_string()).unwrap(), quoted);
    }

    #[test]
    fn bare_verdict_normalizes() {
        let response =
            InterceptorResponse::from_json(r#"{"decision":"allow"}"#, SpecVersion::Draft).unwrap();
        assert_eq!(response.verdict.decision, crate::Decision::Allow);
        assert_eq!(
            response.to_envelope_value(),
            json!({"verdict": {"decision": "allow"}})
        );
        assert_eq!(response.to_wire_value(), json!({"decision": "allow"}));
    }

    #[test]
    fn envelope_roundtrips_metadata() {
        let raw = json!({
            "verdict": {"decision": "deny", "reason": "policy"},
            "extensions": {"provider_name": {
                "receipt": {"evaluationId": "e1"}, "requestId": "r1"
            }}
        });
        let response = InterceptorResponse::from_wire(&raw, SpecVersion::Draft).unwrap();
        assert_eq!(response.to_wire_value(), raw);
    }

    #[test]
    fn malformed_envelopes_fail_closed() {
        for raw in [
            r#"{"verdict":{"decision":"allow"},"unknown":{}}"#,
            r#"{"decision":"allow","verdict":{"decision":"allow"}}"#,
            r#"{"receipt":{}}"#,
            r#"{"verdict":{"decision":"allow"},"receipt":"x"}"#,
            r#"{"verdict":{"decision":"allow"},"extensions":{"Bad-Name":{}}}"#,
            r#"{"verdict":{"decision":"allow"},"verdict":{"decision":"deny"}}"#,
        ] {
            assert!(
                InterceptorResponse::from_json(raw, SpecVersion::Draft).is_err(),
                "{raw}"
            );
        }
    }

    #[test]
    fn metadata_bound_is_enforced() {
        let raw = json!({
            "verdict": {"decision": "allow"},
            "extensions": {"provider": {"padding": "x".repeat(RESPONSE_METADATA_MAX_BYTES)}}
        });
        assert!(InterceptorResponse::from_wire(&raw, SpecVersion::Draft).is_err());
    }
}
