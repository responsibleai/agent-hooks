// Copyright (c) Microsoft. All rights reserved.

// Included in the generated draft module so its macros and types share that scope.
use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::{Error as _, SerializeMap};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::str::FromStr;

/// A structural error in draft contract JSON. It does not contain wire data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WireError(&'static str);

impl fmt::Display for WireError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for WireError {}

type WireResult<T> = Result<T, WireError>;

const MAX_JSON_DEPTH: usize = 127;
const JSON_DEPTH_ERROR: &str = "draft contract JSON recursion limit exceeded";

fn enter_container<E: serde::ser::Error>(budget: usize) -> Result<usize, E> {
    budget
        .checked_sub(1)
        .ok_or_else(|| E::custom(JSON_DEPTH_ERROR))
}

trait Wire: Sized {
    fn decode(raw: &RawValue) -> WireResult<Self>;
    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error>;
}

struct Checked<'a, T>(&'a T, usize);

impl<T: Wire> Serialize for Checked<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, self.1)
    }
}

fn from_json<T: Wire>(raw: &RawValue) -> WireResult<T> {
    check_json(raw.get(), MAX_JSON_DEPTH)?;
    T::decode(raw)
}

macro_rules! json_serde {
    ($name:ident) => {
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.encode(serializer, MAX_JSON_DEPTH)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = Box::<RawValue>::deserialize(deserializer)
                    .map_err(|_| D::Error::custom("expected draft contract JSON"))?;
                from_json(&raw).map_err(D::Error::custom)
            }
        }
    };
}

// RawValue checks syntax but doesn't decode strings or check key uniqueness.
// Check both without parsing or copying number tokens.
fn check_json(text: &str, budget: usize) -> WireResult<()> {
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
                                .map_err(|_| WireError("invalid JSON object key"))?;
                            if !keys.insert(key) {
                                return Err(WireError("duplicate draft contract field"));
                            }
                        }
                    }
                } else {
                    string_start = Some(index - 1);
                }
            }
            b'\\' if string_start.is_some() => {
                let escape = bytes
                    .get(index)
                    .ok_or(WireError("incomplete JSON escape"))?;
                index += 1;
                if *escape == b'u' {
                    let code = hex_quad(bytes, index)?;
                    index += 4;
                    match code {
                        0xd800..=0xdbff => {
                            if bytes.get(index..index + 2) != Some(b"\\u")
                                || !(0xdc00..=0xdfff).contains(&hex_quad(bytes, index + 2)?)
                            {
                                return Err(WireError("unpaired JSON surrogate"));
                            }
                            index += 6;
                        }
                        0xdc00..=0xdfff => return Err(WireError("unpaired JSON surrogate")),
                        _ => {}
                    }
                }
            }
            b'{' | b'[' if string_start.is_none() => {
                if containers.len() >= budget {
                    return Err(WireError(JSON_DEPTH_ERROR));
                }
                containers.push((byte == b'{').then(HashSet::new));
            }
            b'}' | b']' if string_start.is_none() => {
                containers
                    .pop()
                    .ok_or(WireError("invalid JSON container"))?;
            }
            _ => {}
        }
    }
    Ok(())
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

/// An opaque, validated JSON token. Use its text to retain numeric precision.
#[derive(Clone, Debug)]
pub struct Json(Box<RawValue>);

impl Json {
    pub fn as_str(&self) -> &str {
        self.0.get()
    }
}

impl FromStr for Json {
    type Err = WireError;

    fn from_str(text: &str) -> WireResult<Self> {
        let raw: Box<RawValue> =
            serde_json::from_str(text).map_err(|_| WireError("expected one JSON value"))?;
        check_json(raw.get(), MAX_JSON_DEPTH)?;
        Ok(Self(raw))
    }
}

impl Wire for Json {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Ok(Self(raw.to_owned()))
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        if budget < MAX_JSON_DEPTH {
            check_json(self.as_str(), budget).map_err(S::Error::custom)?;
        }
        self.0.serialize(serializer)
    }
}

json_serde!(Json);

/// A JSON number with integral mathematical value and its original spelling.
#[derive(Clone, Debug)]
pub struct Integer(Box<RawValue>);

impl Integer {
    pub fn as_str(&self) -> &str {
        self.0.get()
    }
}

impl FromStr for Integer {
    type Err = WireError;

    fn from_str(text: &str) -> WireResult<Self> {
        let raw: Box<RawValue> =
            serde_json::from_str(text).map_err(|_| WireError("expected one JSON number"))?;
        Self::decode(&raw)
    }
}

impl Wire for Integer {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        if !is_integer(raw.get()) {
            return Err(WireError("expected a JSON integer"));
        }
        Ok(Self(raw.to_owned()))
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

json_serde!(Integer);

// RawValue has already validated number grammar. Count places and trailing
// zeros without a floating-point conversion, large powers, or an unbounded
// exponent accumulator.
fn is_integer(text: &str) -> bool {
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
        let result = raw
            .get()
            .parse::<Self>()
            .map_err(|_| WireError("expected a representable JSON float"))?;
        let underflow = result == 0.0
            && raw
                .get()
                .bytes()
                .take_while(|digit| !matches!(digit, b'e' | b'E'))
                .any(|digit| matches!(digit, b'1'..=b'9'));
        if !result.is_finite() || underflow {
            return Err(WireError("expected a representable JSON float"));
        }
        Ok(result)
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        if !self.is_finite() {
            return Err(S::Error::custom("nonfinite draft contract float"));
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

macro_rules! wire_literal {
    ($name:ident, $base:ty, $value:expr $(,)?) => {
        /// A single fixed wire value.
        #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
        pub struct $name;

        impl Wire for $name {
            fn decode(raw: &RawValue) -> WireResult<Self> {
                if <$base>::decode(raw)? != $value {
                    return Err(WireError("wrong draft contract literal"));
                }
                Ok(Self)
            }

            fn encode<S: Serializer>(
                &self,
                serializer: S,
                _budget: usize,
            ) -> Result<S::Ok, S::Error> {
                $value.serialize(serializer)
            }
        }

        json_serde!($name);
    };
}

enum Tag {
    Missing,
    Boolean(bool),
    Text(String),
}

struct Object(HashMap<String, Box<RawValue>>);

impl Object {
    fn parse(raw: &RawValue) -> WireResult<Self> {
        serde_json::from_str(raw.get())
            .map_err(|_| WireError("expected a JSON object with unique keys"))
    }

    fn tag(&self, key: &str) -> WireResult<Tag> {
        let Some(value) = self.0.get(key) else {
            return Ok(Tag::Missing);
        };
        match value.get().as_bytes().first() {
            Some(b't') => Ok(Tag::Boolean(true)),
            Some(b'f') => Ok(Tag::Boolean(false)),
            Some(b'"') => String::decode(value).map(Tag::Text),
            _ => Err(WireError("invalid draft contract tag type")),
        }
    }

    fn required<T: Wire>(&mut self, key: &str) -> WireResult<T> {
        let value = self
            .0
            .remove(key)
            .ok_or(WireError("missing required draft contract field"))?;
        T::decode(&value)
    }

    fn optional<T: Wire>(&mut self, key: &str) -> WireResult<Option<T>> {
        self.0
            .remove(key)
            .map(|value| T::decode(&value))
            .transpose()
    }

    fn check_additional(&self, allow_except: Option<&[&str]>) -> WireResult<()> {
        match allow_except {
            None if !self.0.is_empty() => Err(WireError("unexpected draft contract field")),
            Some(keys) if keys.iter().any(|key| self.0.contains_key(*key)) => {
                Err(WireError("prohibited draft contract field"))
            }
            _ => Ok(()),
        }
    }

    fn additional<T: Wire>(self) -> WireResult<BTreeMap<String, T>> {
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
                            return Err(A::Error::custom("duplicate draft contract field"));
                        }
                    };
                }
                Ok(Object(fields))
            }
        }

        deserializer.deserialize_map(ObjectVisitor)
    }
}

fn reject_collisions<T, E: serde::ser::Error>(
    fields: &BTreeMap<String, T>,
    known: &[&str],
) -> Result<(), E> {
    if known.iter().any(|key| fields.contains_key(*key)) {
        return Err(E::custom(
            "additional field collides with draft contract field",
        ));
    }
    Ok(())
}
