// Copyright (c) Microsoft. All rights reserved.

use super::wire::{
    decode, encode, is_finite_json_float, is_json_integer, member, parse_json_int_parts,
    visit_numbers, Members, WireResult, MAX_SAFE_INTEGER,
};
use super::{parse_strict_safe_int, validate_wire_json, InterceptionPoint, Json, WireError};
use serde_json::{value::RawValue, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write;

/// A host-defined opaque identity. Errors must not contain request payloads.
pub trait IdentityProvider: std::any::Any + Send + Sync {
    fn provider_name(&self) -> &str;
    fn compute(&self, point: InterceptionPoint, request: &Json) -> Result<String, WireError>;
}

#[derive(Debug, Default)]
pub struct JcsSha256IdentityProvider;

impl IdentityProvider for JcsSha256IdentityProvider {
    fn provider_name(&self) -> &str {
        "jcs-sha256"
    }

    fn compute(&self, point: InterceptionPoint, request: &Json) -> WireResult<String> {
        compute_context_identity(point, request.as_raw_str())
    }
}

/// RFC 8785 serialization within the spec's interoperable numeric domain.
pub struct JsonCanonicalizer;

impl JsonCanonicalizer {
    pub fn canonicalize(json: &Json) -> WireResult<String> {
        let token =
            serde_json::from_str(json.as_raw_str()).map_err(|_| WireError("invalid JSON"))?;
        crate::jcs::to_string(&domain_value(token)?)
            .map_err(|_| WireError("cannot canonicalize JSON"))
    }

    pub fn compute_context_identity(
        point: InterceptionPoint,
        raw_request_json: &str,
    ) -> WireResult<String> {
        compute_context_identity(point, raw_request_json)
    }
}

const SAFE_INT_ERROR: WireError =
    WireError("integer exceeds the safe range; string-encode large identifiers (spec §4.3)");

fn domain_number(token: &str) -> WireResult<f64> {
    if !token.contains(['.', 'e', 'E']) {
        return parse_strict_safe_int(token)
            .map(|n| n as f64)
            .map_err(|_| SAFE_INT_ERROR);
    }
    if !is_finite_json_float(token) {
        return Err(WireError("number is outside the finite binary64 domain"));
    }
    token.parse().map_err(|_| WireError("invalid number"))
}

pub(super) fn check_finite_floats(raw: &Json) -> WireResult<()> {
    visit_numbers(raw.as_raw_str(), |token| {
        if token.contains(['.', 'e', 'E']) && !is_finite_json_float(token) {
            Err(WireError("number is outside the finite binary64 domain"))
        } else {
            Ok(())
        }
    })
}

// §10.2 requires rejecting any mathematically integral number outside ±(2^53 - 1)
// in the identity projection regardless of JSON spelling (e.g. `9007199254740993.0` or `1e20`).
fn check_projection_safe_integers(raw: &Json) -> WireResult<()> {
    visit_numbers(raw.as_raw_str(), |token| {
        if is_json_integer(token) {
            let (_, magnitude) = parse_json_int_parts(token).map_err(|_| SAFE_INT_ERROR)?;
            if magnitude > u128::from(MAX_SAFE_INTEGER) {
                return Err(SAFE_INT_ERROR);
            }
        }
        Ok(())
    })
}

// Inspect numeric tokens before conversion. Rust's correctly rounded binary64
// parser also avoids serde_json's optional (feature-dependent) float rounding.
fn domain_value(raw: &RawValue) -> WireResult<Value> {
    let text = raw.get();
    let invalid = |_| WireError("invalid JSON value");
    match text.as_bytes()[0] {
        b'{' => {
            let members: BTreeMap<String, &RawValue> =
                serde_json::from_str(text).map_err(invalid)?;
            members
                .into_iter()
                .map(|(k, v)| Ok((k, domain_value(v)?)))
                .collect::<WireResult<_>>()
                .map(Value::Object)
        }
        b'[' => {
            let items: Vec<&RawValue> = serde_json::from_str(text).map_err(invalid)?;
            items
                .into_iter()
                .map(domain_value)
                .collect::<WireResult<_>>()
                .map(Value::Array)
        }
        b'-' | b'0'..=b'9' => domain_number(text).map(Value::from),
        _ => serde_json::from_str(text).map_err(invalid),
    }
}

/// Hash only the generated required-member projection. Optional and unknown
/// members are never converted to `Value` or included in the hash.
pub fn compute_context_identity(
    point: InterceptionPoint,
    raw_request_json: &str,
) -> WireResult<String> {
    let meta = point.metadata();
    validate_wire_json(meta.schema_root, raw_request_json)
        .map_err(|_| WireError("invalid request for interception point"))?;
    let all: Members =
        serde_json::from_str(raw_request_json).map_err(|_| WireError("invalid request"))?;
    let mut projection = Members::new();
    for field in meta.jcs_required_members {
        let value = member(&all, field.key)?;
        let value = if let Some(keys) = field.subfields {
            let nested: Members = decode(value)?;
            let mut selected = Members::new();
            for key in keys {
                selected.insert((*key).to_owned(), member(&nested, key)?.clone());
            }
            encode(&selected)?
        } else {
            value.clone()
        };
        projection.insert(field.key.into(), value);
    }
    let projected = encode(&projection)?;
    check_finite_floats(&projected)?;
    check_projection_safe_integers(&projected)?;
    let bytes = JsonCanonicalizer::canonicalize(&projected)?;
    let mut identity = String::with_capacity(71);
    identity.push_str("sha256:");
    for byte in Sha256::digest(bytes.as_bytes()) {
        write!(&mut identity, "{byte:02x}").expect("writing to a String");
    }
    Ok(identity)
}
