// Copyright (c) Microsoft. All rights reserved.

use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use std::cmp::Ordering;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::str::FromStr;

/// A structural error in contract JSON. It never contains wire data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WireError(pub(super) &'static str);

impl WireError {
    /// Create a payload-free host/adapter diagnostic.
    pub const fn new(message: &'static str) -> Self {
        Self(message)
    }

    pub const fn message(&self) -> &'static str {
        self.0
    }
}

impl fmt::Display for WireError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for WireError {}

pub(super) type WireResult<T> = Result<T, WireError>;
pub(super) type Members = BTreeMap<String, Json>;

pub(super) fn encode(value: &impl Serialize) -> WireResult<Json> {
    let text = serde_json::to_string(value).map_err(|_| WireError("cannot encode wire value"))?;
    Json::from_raw_str(&text)
}

pub(super) fn decode<T: serde::de::DeserializeOwned>(json: &Json) -> WireResult<T> {
    serde_json::from_str(json.as_raw_str()).map_err(|_| WireError("unexpected wire shape"))
}

pub(super) fn member<'a>(members: &'a Members, name: &str) -> WireResult<&'a Json> {
    members
        .get(name)
        .ok_or(WireError("missing required member"))
}

/// Maximum container nesting depth accepted by the wire codec and validator.
pub const MAX_JSON_DEPTH: usize = 127;

/// Largest integer magnitude representable exactly in I-JSON / RFC 8785 (2^53 - 1).
pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

const JSON_DEPTH_ERROR: &str = "contract JSON recursion limit exceeded";

pub(super) fn enter_container<E: serde::ser::Error>(budget: usize) -> Result<usize, E> {
    budget
        .checked_sub(1)
        .ok_or_else(|| E::custom(JSON_DEPTH_ERROR))
}

pub(super) trait Wire: Sized {
    fn decode(raw: &RawValue) -> WireResult<Self>;
    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error>;
}

pub(super) struct Checked<'a, T>(pub(super) &'a T, pub(super) usize);

impl<T: Wire> Serialize for Checked<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, self.1)
    }
}

pub(super) fn from_json<T: Wire>(raw: &RawValue) -> WireResult<T> {
    check_json(raw.get(), MAX_JSON_DEPTH)?;
    T::decode(raw)
}

macro_rules! json_serde {
    ($name:ident) => {
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                <Self as super::super::wire::Wire>::encode(
                    self,
                    serializer,
                    super::super::wire::MAX_JSON_DEPTH,
                )
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = Box::<serde_json::value::RawValue>::deserialize(deserializer).map_err(
                    |_| <D::Error as serde::de::Error>::custom("expected contract JSON"),
                )?;
                super::super::wire::from_json(&raw).map_err(serde::de::Error::custom)
            }
        }
    };
}

pub(super) use json_serde;

// RawValue checks syntax but doesn't decode strings or check key uniqueness.
// Check both without parsing or copying number tokens.
pub(super) fn check_json_detailed(text: &str, budget: usize) -> Result<(), &'static str> {
    let bytes = text.as_bytes();
    let mut string_start = None;
    let mut containers = Vec::<Option<HashSet<String>>>::new();
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        index += 1;
        match byte {
            b'"' => {
                if let Some(start) = string_start.take() {
                    if let Some(Some(keys)) = containers.last_mut() {
                        let next = bytes[index..]
                            .iter()
                            .find(|&&byte| !byte.is_ascii_whitespace());
                        if next == Some(&b':') {
                            let key = serde_json::from_str::<String>(&text[start..index])
                                .map_err(|_| "json_syntax")?;
                            if !keys.insert(key) {
                                return Err("duplicate_key");
                            }
                        }
                    }
                } else {
                    string_start = Some(index - 1);
                }
            }
            b'\\' if string_start.is_some() => {
                let escape = bytes.get(index).ok_or("json_syntax")?;
                index += 1;
                if *escape == b'u' {
                    let code = hex_quad(bytes, index).map_err(|_| "unicode")?;
                    index += 4;
                    match code {
                        0xd800..=0xdbff => {
                            if bytes.get(index..index + 2) != Some(b"\\u")
                                || !(0xdc00..=0xdfff)
                                    .contains(&hex_quad(bytes, index + 2).map_err(|_| "unicode")?)
                            {
                                return Err("unicode");
                            }
                            index += 6;
                        }
                        0xdc00..=0xdfff => return Err("unicode"),
                        _ => {}
                    }
                }
            }
            b'{' | b'[' if string_start.is_none() => {
                if containers.len() >= budget {
                    return Err("max_depth");
                }
                containers.push((byte == b'{').then(HashSet::new));
            }
            b'}' | b']' if string_start.is_none() => {
                containers.pop().ok_or("json_syntax")?;
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn check_json(text: &str, budget: usize) -> WireResult<()> {
    check_json_detailed(text, budget).map_err(|code| match code {
        "duplicate_key" => WireError("duplicate contract field"),
        "max_depth" => WireError(JSON_DEPTH_ERROR),
        "unicode" => WireError("unpaired JSON surrogate"),
        _ => WireError("invalid contract JSON"),
    })
}

fn hex_quad(bytes: &[u8], index: usize) -> WireResult<u16> {
    let digits = bytes
        .get(index..index + 4)
        .ok_or(WireError("incomplete JSON unicode escape"))?;
    digits.iter().try_fold(0, |result, &byte| {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => return Err(WireError("invalid JSON unicode escape")),
        };
        Ok((result << 4) | u16::from(digit))
    })
}

/// An opaque, validated JSON token. Preserves raw numeric spelling and
/// arbitrary-precision tokens without coercing to floating point.
///
/// `PartialEq` and `Eq` compare exact raw JSON token text (preserving
/// whitespace, object member order, and numeric spelling).
#[derive(Clone, Debug)]
pub struct Json(Box<RawValue>);

impl Json {
    /// Parses and validates a raw JSON token (rejecting duplicate keys,
    /// unpaired surrogates, and nesting deeper than [`MAX_JSON_DEPTH`]).
    pub fn from_raw_str(text: &str) -> Result<Self, WireError> {
        let raw: Box<RawValue> =
            serde_json::from_str(text).map_err(|_| WireError("expected one JSON value"))?;
        check_json(raw.get(), MAX_JSON_DEPTH)?;
        Ok(Self(raw))
    }

    /// Returns the validated raw JSON text verbatim.
    pub fn as_raw_str(&self) -> &str {
        self.0.get()
    }

    /// Serializes a `serde_json::Value` into a validated raw `Json` token.
    pub fn from_value(value: &serde_json::Value) -> Result<Self, WireError> {
        let text = serde_json::to_string(value)
            .map_err(|_| WireError("failed to serialize JSON value"))?;
        Self::from_raw_str(&text)
    }

    /// Parses this raw token into a `serde_json::Value` without silently losing
    /// numeric identity.
    ///
    /// Rejects any JSON number token (recursively across objects and arrays)
    /// that cannot be represented losslessly in `serde_json::Value` —
    /// specifically integers outside `i64`/`u64`, floating-point integer or
    /// fractional spellings that lose precision in `f64` (such as
    /// `9007199254740993.0` or `1.0000000000000000001`), and overflowing or
    /// non-zero underflowing floats (such as `1e400` or `1e-400`). Use
    /// [`Json::to_value_lossy`] if floating-point approximation is acceptable.
    pub fn to_value(&self) -> Result<serde_json::Value, WireError> {
        check_lossless_json_value_numbers(self.as_raw_str())?;
        serde_json::from_str(self.as_raw_str()).map_err(|_| WireError("invalid JSON value"))
    }

    /// Parses this raw token into a `serde_json::Value`, allowing `serde_json`
    /// to approximate out-of-range integers or underflowing decimals as `f64`.
    pub fn to_value_lossy(&self) -> Result<serde_json::Value, WireError> {
        serde_json::from_str(self.as_raw_str()).map_err(|_| WireError("invalid JSON value"))
    }
}

impl PartialEq for Json {
    fn eq(&self, other: &Self) -> bool {
        self.as_raw_str() == other.as_raw_str()
    }
}

impl Eq for Json {}

impl fmt::Display for Json {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_raw_str())
    }
}

impl FromStr for Json {
    type Err = WireError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_raw_str(text)
    }
}

impl From<bool> for Json {
    fn from(value: bool) -> Self {
        let raw = RawValue::from_string(if value {
            "true".to_owned()
        } else {
            "false".to_owned()
        })
        .expect("bool literal is valid JSON");
        Self(raw)
    }
}

impl From<i64> for Json {
    fn from(value: i64) -> Self {
        let raw = RawValue::from_string(value.to_string()).expect("i64 literal is valid JSON");
        Self(raw)
    }
}

impl From<u64> for Json {
    fn from(value: u64) -> Self {
        let raw = RawValue::from_string(value.to_string()).expect("u64 literal is valid JSON");
        Self(raw)
    }
}

impl From<&str> for Json {
    fn from(value: &str) -> Self {
        let text = serde_json::to_string(value).expect("UTF-8 string serializes to valid JSON");
        let raw = RawValue::from_string(text).expect("serialized string is valid JSON");
        Self(raw)
    }
}

impl From<String> for Json {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

impl Wire for Json {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self(raw.to_owned()))
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        if budget < MAX_JSON_DEPTH {
            check_json(self.as_raw_str(), budget).map_err(S::Error::custom)?;
        }
        self.0.serialize(serializer)
    }
}

impl Serialize for Json {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.encode(serializer, MAX_JSON_DEPTH)
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(deserializer)
            .map_err(|_| D::Error::custom("expected contract JSON"))?;
        from_json(&raw).map_err(D::Error::custom)
    }
}

/// An RFC 3339 date-time string whose exact wire spelling is preserved for
/// §10.2 `jcs-sha256` payload identity hashing.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PayloadTimestamp(String);

impl PayloadTimestamp {
    /// Validates an RFC 3339 date-time string and preserves its exact wire spelling.
    pub fn new(value: impl Into<String>) -> Result<Self, WireError> {
        let text = value.into();
        if !is_valid_rfc3339_datetime(&text) {
            return Err(WireError("expected an RFC 3339 date-time string"));
        }
        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl AsRef<str> for PayloadTimestamp {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for PayloadTimestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for PayloadTimestamp {
    type Err = WireError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl TryFrom<String> for PayloadTimestamp {
    type Error = WireError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for PayloadTimestamp {
    type Error = WireError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<PayloadTimestamp> for String {
    fn from(value: PayloadTimestamp) -> Self {
        value.0
    }
}

impl Wire for PayloadTimestamp {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::new(String::decode(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl Serialize for PayloadTimestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.encode(serializer, MAX_JSON_DEPTH)
    }
}

impl<'de> Deserialize<'de> for PayloadTimestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(deserializer)
            .map_err(|_| D::Error::custom("expected RFC 3339 timestamp string"))?;
        from_json(&raw).map_err(D::Error::custom)
    }
}

/// Checks whether `text` is a valid RFC 3339 `date-time` string.
///
/// Enforces strict RFC 3339 grammar and calendar semantics:
/// - `YYYY-MM-DD[Tt]HH:MM:SS` with optional fractional seconds (`.<digits>`)
///   and required `Z`/`z` or `[+-]HH:MM` offset with colon (rejects space
///   separators and colon-less offsets such as `+0530`);
/// - Gregorian calendar date and leap-year validation;
/// - For leap seconds (`ss == 60`), normalizes to UTC and accepts only ITU-R
///   TF.460 primary UTC leap-second endpoints: June 30 or December 31 at
///   `23:59:60Z` from 1972 onward (rejecting non-endpoint month ends such as
///   `2001-02-28T23:59:60Z`, while accepting `2016-12-31T23:59:60Z` and
///   offset-converted forms such as `2017-01-01T00:59:60+01:00`).
pub fn is_valid_rfc3339_datetime(text: &str) -> bool {
    let bytes = text.as_bytes();
    // Minimum valid length: "YYYY-MM-DDTHH:MM:SSZ" = 20 bytes.
    if bytes.len() < 20 {
        return false;
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return false;
    }
    let Some(year) = parse_ascii_u32(&bytes[0..4]) else {
        return false;
    };
    let Some(month) = parse_ascii_u32(&bytes[5..7]) else {
        return false;
    };
    let Some(day) = parse_ascii_u32(&bytes[8..10]) else {
        return false;
    };
    let Some(hour) = parse_ascii_u32(&bytes[11..13]) else {
        return false;
    };
    let Some(minute) = parse_ascii_u32(&bytes[14..16]) else {
        return false;
    };
    let Some(second) = parse_ascii_u32(&bytes[17..19]) else {
        return false;
    };

    if !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year as i32, month)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return false;
    }

    let mut pos = 19;
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        let frac_start = pos;
        while bytes.get(pos).is_some_and(u8::is_ascii_digit) {
            pos += 1;
        }
        if pos == frac_start {
            return false;
        }
    }

    let offset_minutes: i32 = match bytes.get(pos) {
        Some(b'Z' | b'z') => {
            pos += 1;
            0
        }
        Some(&sign @ (b'+' | b'-')) => {
            if bytes.len() != pos + 6 || bytes[pos + 3] != b':' {
                return false;
            }
            let Some(off_hour) = parse_ascii_u32(&bytes[pos + 1..pos + 3]) else {
                return false;
            };
            let Some(off_min) = parse_ascii_u32(&bytes[pos + 4..pos + 6]) else {
                return false;
            };
            if off_hour > 23 || off_min > 59 {
                return false;
            }
            pos += 6;
            let mins = (off_hour * 60 + off_min) as i32;
            if sign == b'+' {
                mins
            } else {
                -mins
            }
        }
        _ => return false,
    };

    if pos != bytes.len() {
        return false;
    }

    if second == 60 {
        let total_min = (hour as i32) * 60 + (minute as i32) - offset_minutes;
        let day_delta = total_min.div_euclid(1440);
        let utc_min = total_min.rem_euclid(1440);
        let utc_hour = utc_min / 60;
        let utc_minute = utc_min % 60;
        if utc_hour != 23 || utc_minute != 59 {
            return false;
        }
        let (utc_year, utc_month, utc_day) = shift_ymd(year as i32, month, day, day_delta);
        let is_primary_leap_endpoint = utc_year >= 1972
            && ((utc_month == 6 && utc_day == 30) || (utc_month == 12 && utc_day == 31));
        if !is_primary_leap_endpoint {
            return false;
        }
    }

    true
}

fn parse_ascii_u32(slice: &[u8]) -> Option<u32> {
    let mut acc = 0u32;
    for &b in slice {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc * 10 + u32::from(b - b'0');
    }
    Some(acc)
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn shift_ymd(year: i32, month: u32, day: u32, delta: i32) -> (i32, u32, u32) {
    match delta {
        0 => (year, month, day),
        1 => {
            if day < days_in_month(year, month) {
                (year, month, day + 1)
            } else if month < 12 {
                (year, month + 1, 1)
            } else {
                (year + 1, 1, 1)
            }
        }
        -1 => {
            if day > 1 {
                (year, month, day - 1)
            } else if month > 1 {
                let prev_month = month - 1;
                (year, prev_month, days_in_month(year, prev_month))
            } else {
                (year - 1, 12, 31)
            }
        }
        _ => unreachable!("UTC offset delta is within -1..=1 days"),
    }
}

/// Checks that a raw JSON number token uses strict integer spelling (no `.`,
/// `e`, or `E`) and lies within `±(2^53 - 1)` (§7.7.3, §10.2).
pub fn parse_strict_safe_int(raw: &str) -> Result<i64, WireError> {
    let bytes = raw.as_bytes();
    if bytes.is_empty() {
        return Err(WireError("expected strict safe integer"));
    }
    let (negative, digits) = if bytes[0] == b'-' {
        (true, &bytes[1..])
    } else {
        (false, bytes)
    };
    if digits.is_empty() || (digits.len() > 1 && digits[0] == b'0') {
        return Err(WireError("expected strict safe integer"));
    }
    if !digits.iter().all(u8::is_ascii_digit) {
        return Err(WireError("expected strict safe integer"));
    }
    let mut magnitude = 0u64;
    for &b in digits {
        magnitude = magnitude
            .checked_mul(10)
            .and_then(|v| v.checked_add(u64::from(b - b'0')))
            .ok_or(WireError("integer exceeds safe I-JSON range"))?;
        if magnitude > MAX_SAFE_INTEGER {
            return Err(WireError("integer exceeds safe I-JSON range"));
        }
    }
    if negative {
        Ok(-(magnitude as i64))
    } else {
        Ok(magnitude as i64)
    }
}

/// Scans raw JSON text and rejects any strict-integer-spelling number token
/// whose magnitude exceeds `±(2^53 - 1)` (§7.7.3, §7.7.6, §10.2).
pub fn check_raw_safe_integers(raw_json: &str) -> Result<(), WireError> {
    const LIMIT: &[u8] = b"9007199254740991";
    let bytes = raw_json.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 2,
                        b'"' => break,
                        _ => i += 1,
                    }
                }
                i += 1;
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                let mut integer_syntax = true;
                while i < bytes.len() {
                    match bytes[i] {
                        b'0'..=b'9' | b'-' | b'+' => i += 1,
                        b'.' | b'e' | b'E' => {
                            integer_syntax = false;
                            i += 1;
                        }
                        _ => break,
                    }
                }
                if integer_syntax {
                    let digits = &bytes[start..i];
                    let digits = if digits.first() == Some(&b'-') {
                        &digits[1..]
                    } else {
                        digits
                    };
                    if digits.len() > LIMIT.len() || (digits.len() == LIMIT.len() && digits > LIMIT)
                    {
                        return Err(WireError("integer exceeds safe I-JSON range"));
                    }
                }
            }
            _ => i += 1,
        }
    }
    Ok(())
}

// RawValue has already validated JSON grammar; verify number token syntax and
// mathematical integrality without floating-point conversion.
pub(super) fn is_json_integer(text: &str) -> bool {
    let mut digits = text.bytes().peekable();
    if digits.peek() == Some(&b'-') {
        digits.next();
    }
    if !matches!(digits.peek(), Some(b'0'..=b'9')) {
        return false;
    }
    let mut after_dot = false;
    let mut fraction = 0usize;
    let mut trailing_zeros = 0usize;
    let mut nonzero = false;
    for digit in digits.by_ref() {
        match digit {
            b'e' | b'E' => break,
            b'.' => after_dot = true,
            b'0'..=b'9' => {
                fraction += usize::from(after_dot);
                if digit == b'0' {
                    trailing_zeros += 1;
                } else {
                    trailing_zeros = 0;
                    nonzero = true;
                }
            }
            _ => return false,
        }
    }
    if !nonzero {
        return true;
    }
    let negative = digits.peek() == Some(&b'-');
    if matches!(digits.peek(), Some(b'+' | b'-')) {
        digits.next();
    }
    let cap = text.len().saturating_add(1);
    let mut exponent = 0usize;
    for digit in digits {
        if !digit.is_ascii_digit() {
            return false;
        }
        exponent = exponent
            .saturating_mul(10)
            .saturating_add(usize::from(digit - b'0'))
            .min(cap);
    }
    if negative {
        trailing_zeros
            .checked_sub(fraction)
            .is_some_and(|places| exponent <= places)
    } else {
        exponent >= fraction.saturating_sub(trailing_zeros)
    }
}

pub(super) fn is_json_number(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    if bytes.get(i) == Some(&b'-') {
        i += 1;
    }
    match bytes.get(i) {
        Some(b'0') => {
            i += 1;
        }
        Some(b'1'..=b'9') => {
            i += 1;
            while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        _ => return false,
    }
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        let frac_start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == frac_start {
            return false;
        }
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exp_start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == exp_start {
            return false;
        }
    }
    i == bytes.len()
}

pub(super) fn is_finite_json_float(text: &str) -> bool {
    if !matches!(text.as_bytes().first(), Some(b'-' | b'0'..=b'9')) {
        return false;
    }
    let Ok(result) = text.parse::<f64>() else {
        return false;
    };
    let underflow = result == 0.0
        && text
            .bytes()
            .take_while(|digit| !matches!(digit, b'e' | b'E'))
            .any(|digit| matches!(digit, b'1'..=b'9'));
    result.is_finite() && !underflow
}

fn check_lossless_value_number(token: &str) -> WireResult<()> {
    const LOSSY_ERR: WireError =
        WireError("JSON number cannot be represented losslessly as serde_json::Value");
    if is_json_integer(token) {
        let (negative, magnitude) = parse_json_int_parts(token).map_err(|_| LOSSY_ERR)?;
        if negative {
            let min_mag = u128::from(i64::MAX as u64) + 1;
            if magnitude > min_mag {
                return Err(LOSSY_ERR);
            }
        } else if magnitude > u128::from(u64::MAX) {
            return Err(LOSSY_ERR);
        }
    } else if !is_finite_json_float(token) {
        return Err(LOSSY_ERR);
    }
    // Validate the exact serde_json::Number actually constructed for serde_json::Value,
    // since serde_json's own parser can round differently from str::parse::<f64>().
    let parsed: serde_json::Number = serde_json::from_str(token).map_err(|_| LOSSY_ERR)?;
    let formatted = serde_json::to_string(&parsed).map_err(|_| LOSSY_ERR)?;
    if compare_json_numbers(token, &formatted) != Ordering::Equal {
        return Err(LOSSY_ERR);
    }
    Ok(())
}

fn check_lossless_json_value_numbers(raw_json: &str) -> WireResult<()> {
    visit_numbers(raw_json, check_lossless_value_number)
}

pub(super) fn visit_numbers(
    raw_json: &str,
    check: impl Fn(&str) -> WireResult<()>,
) -> WireResult<()> {
    let bytes = raw_json.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 2,
                        b'"' => break,
                        _ => i += 1,
                    }
                }
                i += 1;
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                while i < bytes.len() {
                    match bytes[i] {
                        b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E' => i += 1,
                        _ => break,
                    }
                }
                check(&raw_json[start..i])?;
            }
            _ => i += 1,
        }
    }
    Ok(())
}

enum DecimalNumber<'a> {
    Zero,
    NonZero {
        negative: bool,
        int_part: &'a [u8],
        frac_part: &'a [u8],
        first: usize,
        last: usize,
        effective_pow: i128,
    },
}

impl<'a> DecimalNumber<'a> {
    fn parse(token: &'a str) -> Self {
        let bytes = token.as_bytes();
        let (negative, rest) = if bytes.first() == Some(&b'-') {
            (true, &bytes[1..])
        } else {
            (false, bytes)
        };
        let exp_pos = rest.iter().position(|&b| b == b'e' || b == b'E');
        let mantissa = match exp_pos {
            Some(idx) => &rest[..idx],
            None => rest,
        };
        let dot_pos = mantissa.iter().position(|&b| b == b'.');
        let (int_part, frac_part) = match dot_pos {
            Some(idx) => (&mantissa[..idx], &mantissa[idx + 1..]),
            None => (mantissa, &[][..]),
        };

        let mut first_idx: Option<usize> = None;
        let mut last_idx = 0usize;
        let total_len = int_part.len() + frac_part.len();
        for idx in 0..total_len {
            let d = if idx < int_part.len() {
                int_part[idx]
            } else {
                frac_part[idx - int_part.len()]
            };
            if d != b'0' {
                if first_idx.is_none() {
                    first_idx = Some(idx);
                }
                last_idx = idx;
            }
        }

        let Some(first) = first_idx else {
            return Self::Zero;
        };

        let mantissa_pow: i128 = if first < int_part.len() {
            (int_part.len() - 1 - first) as i128
        } else {
            -(((first - int_part.len()) + 1) as i128)
        };

        let exp: i128 = match exp_pos {
            None => 0,
            Some(idx) => {
                let exp_bytes = &rest[idx + 1..];
                let (exp_neg, exp_digits) = match exp_bytes.first() {
                    Some(&b'-') => (true, &exp_bytes[1..]),
                    Some(&b'+') => (false, &exp_bytes[1..]),
                    _ => (false, exp_bytes),
                };
                const CLAMP: i128 = 1_000_000_000_000_000;
                let mut acc = 0i128;
                for &b in exp_digits {
                    acc = acc
                        .saturating_mul(10)
                        .saturating_add(i128::from(b - b'0'))
                        .min(CLAMP);
                }
                if exp_neg {
                    -acc
                } else {
                    acc
                }
            }
        };

        Self::NonZero {
            negative,
            int_part,
            frac_part,
            first,
            last: last_idx,
            effective_pow: mantissa_pow.saturating_add(exp),
        }
    }
}

// Exact arbitrary-precision comparison of two validated JSON number tokens
// purely on parsed decimal representation (sign, significant digits, base-10
// exponent) without heap allocation or floating-point conversion.
pub(super) fn compare_json_numbers(left: &str, right: &str) -> Ordering {
    match (DecimalNumber::parse(left), DecimalNumber::parse(right)) {
        (DecimalNumber::Zero, DecimalNumber::Zero) => Ordering::Equal,
        (DecimalNumber::Zero, DecimalNumber::NonZero { negative, .. }) => {
            if negative {
                Ordering::Greater
            } else {
                Ordering::Less
            }
        }
        (DecimalNumber::NonZero { negative, .. }, DecimalNumber::Zero) => {
            if negative {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        }
        (
            DecimalNumber::NonZero {
                negative: l_neg,
                int_part: l_int,
                frac_part: l_frac,
                first: l_first,
                last: l_last,
                effective_pow: l_pow,
            },
            DecimalNumber::NonZero {
                negative: r_neg,
                int_part: r_int,
                frac_part: r_frac,
                first: r_first,
                last: r_last,
                effective_pow: r_pow,
            },
        ) => {
            if l_neg != r_neg {
                return if l_neg {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
            let mag_ord = match l_pow.cmp(&r_pow) {
                Ordering::Equal => {
                    let l_len = l_last - l_first + 1;
                    let r_len = r_last - r_first + 1;
                    let cmp_len = l_len.min(r_len);
                    let mut ord = Ordering::Equal;
                    for offset in 0..cmp_len {
                        let li = l_first + offset;
                        let ri = r_first + offset;
                        let ld = if li < l_int.len() {
                            l_int[li]
                        } else {
                            l_frac[li - l_int.len()]
                        };
                        let rd = if ri < r_int.len() {
                            r_int[ri]
                        } else {
                            r_frac[ri - r_int.len()]
                        };
                        match ld.cmp(&rd) {
                            Ordering::Equal => {}
                            non_eq => {
                                ord = non_eq;
                                break;
                            }
                        }
                    }
                    if ord == Ordering::Equal {
                        l_len.cmp(&r_len)
                    } else {
                        ord
                    }
                }
                non_eq => non_eq,
            };
            if l_neg {
                mag_ord.reverse()
            } else {
                mag_ord
            }
        }
    }
}

pub(super) fn parse_json_int_parts(text: &str) -> WireResult<(bool, u128)> {
    let bytes = text.as_bytes();
    if !matches!(bytes.first(), Some(b'-' | b'0'..=b'9')) {
        return Err(WireError("expected a JSON integer"));
    }
    let (negative, rest) = if bytes[0] == b'-' {
        (true, &bytes[1..])
    } else {
        (false, bytes)
    };
    let exp_pos = rest.iter().position(|&b| b == b'e' || b == b'E');
    let mantissa = match exp_pos {
        Some(idx) => &rest[..idx],
        None => rest,
    };
    let dot_pos = mantissa.iter().position(|&b| b == b'.');
    let (int_part, frac_part) = match dot_pos {
        Some(idx) => (&mantissa[..idx], &mantissa[idx + 1..]),
        None => (mantissa, &[][..]),
    };

    let mut first_idx: Option<usize> = None;
    let mut last_idx = 0usize;
    let total_len = int_part.len() + frac_part.len();
    for idx in 0..total_len {
        let d = if idx < int_part.len() {
            int_part[idx]
        } else {
            frac_part[idx - int_part.len()]
        };
        if !d.is_ascii_digit() {
            return Err(WireError("expected a JSON integer"));
        }
        if d != b'0' {
            if first_idx.is_none() {
                first_idx = Some(idx);
            }
            last_idx = idx;
        }
    }

    let Some(first) = first_idx else {
        // Mathematically 0 (including -0, -0.0, 0e-999999999999).
        return Ok((false, 0));
    };

    let exp: i128 = match exp_pos {
        None => 0,
        Some(idx) => {
            let exp_bytes = &rest[idx + 1..];
            let (exp_neg, exp_digits) = match exp_bytes.first() {
                Some(&b'-') => (true, &exp_bytes[1..]),
                Some(&b'+') => (false, &exp_bytes[1..]),
                _ => (false, exp_bytes),
            };
            if exp_digits.is_empty() {
                return Err(WireError("expected a JSON integer"));
            }
            const CLAMP: i128 = 1_000_000_000;
            let mut acc = 0i128;
            for &b in exp_digits {
                if !b.is_ascii_digit() {
                    return Err(WireError("expected a JSON integer"));
                }
                acc = acc
                    .saturating_mul(10)
                    .saturating_add(i128::from(b - b'0'))
                    .min(CLAMP);
            }
            if exp_neg {
                -acc
            } else {
                acc
            }
        }
    };

    // Scale of the least-significant nonzero digit:
    // if last_idx is in int_part, its base scale is (int_part.len() - 1 - last_idx);
    // if last_idx is in frac_part, its base scale is -((last_idx - int_part.len()) + 1).
    let base_scale: i128 = if last_idx < int_part.len() {
        (int_part.len() - 1 - last_idx) as i128
    } else {
        -(((last_idx - int_part.len()) + 1) as i128)
    };
    let final_scale = base_scale.saturating_add(exp);
    if final_scale < 0 {
        return Err(WireError("expected a JSON integer"));
    }
    if final_scale > 38 {
        return Err(WireError("JSON integer out of range"));
    }

    let mut value = 0u128;
    for idx in first..=last_idx {
        let d = if idx < int_part.len() {
            int_part[idx]
        } else {
            frac_part[idx - int_part.len()]
        };
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(u128::from(d - b'0')))
            .ok_or(WireError("JSON integer out of range"))?;
    }
    for _ in 0..(final_scale as u32) {
        value = value
            .checked_mul(10)
            .ok_or(WireError("JSON integer out of range"))?;
    }
    Ok((negative, value))
}

impl Wire for u64 {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let (negative, magnitude) = parse_json_int_parts(raw.get())?;
        if negative || magnitude > u128::from(u64::MAX) {
            return Err(WireError("JSON integer out of u64 range"));
        }
        Ok(magnitude as u64)
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(*self)
    }
}

impl Wire for i64 {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let (negative, magnitude) = parse_json_int_parts(raw.get())?;
        if negative {
            let min_mag = u128::from(i64::MAX as u64) + 1;
            if magnitude > min_mag {
                return Err(WireError("JSON integer out of i64 range"));
            }
            if magnitude == min_mag {
                Ok(i64::MIN)
            } else {
                Ok(-(magnitude as i64))
            }
        } else {
            if magnitude > u128::from(i64::MAX as u64) {
                return Err(WireError("JSON integer out of i64 range"));
            }
            Ok(magnitude as i64)
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(*self)
    }
}

macro_rules! json_primitive {
    ($type:ty) => {
        impl Wire for $type {
            fn decode(raw: &RawValue) -> WireResult<Self> {
                serde_json::from_str(raw.get())
                    .map_err(|_| WireError(concat!("expected JSON ", stringify!($type))))
            }

            fn encode<S: Serializer>(
                &self,
                serializer: S,
                _budget: usize,
            ) -> Result<S::Ok, S::Error> {
                self.serialize(serializer)
            }
        }
    };
}

json_primitive!(String);
json_primitive!(bool);
json_primitive!(());

impl Wire for f64 {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        if !is_finite_json_float(raw.get()) {
            return Err(WireError("expected a representable JSON float"));
        }
        raw.get()
            .parse::<Self>()
            .map_err(|_| WireError("expected a representable JSON float"))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        if !self.is_finite() {
            return Err(S::Error::custom("nonfinite contract float"));
        }
        serializer.serialize_f64(*self)
    }
}

impl<T: Wire> Wire for Option<T> {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        if raw.get() == "null" {
            Ok(None)
        } else {
            T::decode(raw).map(Some)
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Some(value) => serializer.serialize_some(&Checked(value, budget)),
            None => serializer.serialize_none(),
        }
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let items: Vec<Box<RawValue>> =
            serde_json::from_str(raw.get()).map_err(|_| WireError("expected a JSON array"))?;
        items.iter().map(|value| T::decode(value)).collect()
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        let budget = enter_container::<S::Error>(budget)?;
        serializer.collect_seq(self.iter().map(|value| Checked(value, budget)))
    }
}

impl<T: Wire> Wire for BTreeMap<String, T> {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Object::parse(raw)?.additional()
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        let budget = enter_container::<S::Error>(budget)?;
        serializer.collect_map(
            self.iter()
                .map(|(key, value)| (key, Checked(value, budget))),
        )
    }
}

pub(super) enum Tag {
    Missing,
    Boolean(bool),
    Text(String),
}

pub(super) struct Object(HashMap<String, Box<RawValue>>);

impl Object {
    pub(super) fn parse(raw: &RawValue) -> WireResult<Self> {
        serde_json::from_str(raw.get())
            .map_err(|_| WireError("expected a JSON object with unique keys"))
    }

    pub(super) fn get(&self, key: &str) -> Option<&RawValue> {
        self.0.get(key).map(|v| v.as_ref())
    }

    pub(super) fn contains_key(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&String, &Box<RawValue>)> {
        self.0.iter()
    }

    pub(super) fn tag(&self, key: &str) -> WireResult<Tag> {
        let Some(value) = self.0.get(key) else {
            return Ok(Tag::Missing);
        };
        match value.get().as_bytes().first() {
            Some(b't') => Ok(Tag::Boolean(true)),
            Some(b'f') => Ok(Tag::Boolean(false)),
            Some(b'"') => String::decode(value).map(Tag::Text),
            _ => Err(WireError("invalid contract tag type")),
        }
    }

    pub(super) fn required<T: Wire>(&mut self, key: &str) -> WireResult<T> {
        let value = self
            .0
            .remove(key)
            .ok_or(WireError("missing required contract field"))?;
        T::decode(&value)
    }

    pub(super) fn optional<T: Wire>(&mut self, key: &str) -> WireResult<Option<T>> {
        self.0
            .remove(key)
            .map(|value| T::decode(&value))
            .transpose()
    }

    pub(super) fn required_literal_str(&mut self, key: &str, expected: &str) -> WireResult<()> {
        let value = self
            .0
            .remove(key)
            .ok_or(WireError("missing required contract literal field"))?;
        if String::decode(&value)? != expected {
            return Err(WireError("wrong contract literal value"));
        }
        Ok(())
    }

    pub(super) fn required_literal_bool(&mut self, key: &str, expected: bool) -> WireResult<()> {
        let value = self
            .0
            .remove(key)
            .ok_or(WireError("missing required contract literal field"))?;
        if bool::decode(&value)? != expected {
            return Err(WireError("wrong contract literal value"));
        }
        Ok(())
    }

    pub(super) fn optional_literal_bool(
        &mut self,
        key: &str,
        expected: bool,
    ) -> WireResult<Option<bool>> {
        let Some(value) = self.0.remove(key) else {
            return Ok(None);
        };
        let actual = bool::decode(&value)?;
        if actual != expected {
            return Err(WireError("wrong contract literal value"));
        }
        Ok(Some(actual))
    }

    #[allow(dead_code)]
    pub(super) fn optional_literal_str(
        &mut self,
        key: &str,
        expected: &str,
    ) -> WireResult<Option<String>> {
        let Some(value) = self.0.remove(key) else {
            return Ok(None);
        };
        let actual = String::decode(&value)?;
        if actual != expected {
            return Err(WireError("wrong contract literal value"));
        }
        Ok(Some(actual))
    }

    pub(super) fn check_additional(&self, allow_except: Option<&[&str]>) -> WireResult<()> {
        match allow_except {
            None if !self.0.is_empty() => Err(WireError("unexpected contract field")),
            Some(keys) if keys.iter().any(|key| self.0.contains_key(*key)) => {
                Err(WireError("prohibited contract field"))
            }
            _ => Ok(()),
        }
    }

    pub(super) fn additional<T: Wire>(self) -> WireResult<BTreeMap<String, T>> {
        self.0
            .into_iter()
            .map(|(key, value)| Ok((key, T::decode(&value)?)))
            .collect()
    }
}

impl<'de> Deserialize<'de> for Object {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor;

        impl<'de> Visitor<'de> for ObjectVisitor {
            type Value = Object;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object with unique keys")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Object, A::Error> {
                let mut fields = HashMap::new();
                while let Some(key) = access.next_key::<String>()? {
                    match fields.entry(key) {
                        Entry::Vacant(slot) => slot.insert(access.next_value::<Box<RawValue>>()?),
                        Entry::Occupied(_) => {
                            return Err(A::Error::custom("duplicate contract field"));
                        }
                    };
                }
                Ok(Object(fields))
            }
        }

        deserializer.deserialize_map(ObjectVisitor)
    }
}

pub(super) fn reject_collisions<T, E: serde::ser::Error>(
    fields: &BTreeMap<String, T>,
    known: &[&str],
) -> Result<(), E> {
    if known.iter().any(|key| fields.contains_key(*key)) {
        return Err(E::custom("additional field collides with contract field"));
    }
    Ok(())
}
