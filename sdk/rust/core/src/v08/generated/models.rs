// Copyright (c) Microsoft. All rights reserved.

// @generated from spec/0.8 by @agent-hooks/emitter-rust. Do not edit.

use super::super::wire::{
    enter_container, json_serde, reject_collisions, Checked, Json, Object, PayloadTimestamp, Tag,
    Wire, WireError, WireResult,
};
use super::enums::*;
use super::SPEC_VERSION;
use serde::ser::{Error as _, SerializeMap};
use serde::Serializer;
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BoundedTimeoutMs(u64);

impl BoundedTimeoutMs {
    pub const MIN: u64 = 1;
    pub const MAX: u64 = 3600000;

    pub fn new(value: u64) -> Result<Self, WireError> {
        if !(1..=3600000).contains(&value) {
            return Err(WireError("contract integer out of range"));
        }
        Ok(Self(value))
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn into_inner(self) -> u64 {
        self.0
    }
}

impl fmt::Display for BoundedTimeoutMs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl TryFrom<u64> for BoundedTimeoutMs {
    type Error = WireError;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<BoundedTimeoutMs> for u64 {
    fn from(value: BoundedTimeoutMs) -> Self {
        value.0
    }
}

impl PartialEq<u64> for BoundedTimeoutMs {
    fn eq(&self, other: &u64) -> bool {
        self.0 == *other
    }
}

impl Wire for BoundedTimeoutMs {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::new(u64::decode(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        if !(1..=3600000).contains(&self.0) {
            return Err(S::Error::custom("contract integer out of range"));
        }
        self.0.encode(serializer, budget)
    }
}

json_serde!(BoundedTimeoutMs);

/// Namespaced extensions (§4.6): any value under a key that follows the
/// namespace rule.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Extensions(BTreeMap<String, Json>);

impl Extensions {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn as_map(&self) -> &BTreeMap<String, Json> {
        &self.0
    }

    pub fn into_inner(self) -> BTreeMap<String, Json> {
        self.0
    }

    pub fn is_valid_key(key: &str) -> bool {
        super::validate::match_pattern_0(key)
    }

    pub fn insert(
        &mut self,
        key: impl Into<String>,
        value: Json,
    ) -> Result<Option<Json>, WireError> {
        let key = key.into();
        if !Self::is_valid_key(&key) {
            return Err(WireError("property name does not match required pattern"));
        }
        Ok(self.0.insert(key, value))
    }

    pub fn remove(&mut self, key: &str) -> Option<Json> {
        self.0.remove(key)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl Deref for Extensions {
    type Target = BTreeMap<String, Json>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl TryFrom<BTreeMap<String, Json>> for Extensions {
    type Error = WireError;

    fn try_from(value: BTreeMap<String, Json>) -> Result<Self, Self::Error> {
        if value.keys().any(|key| !Self::is_valid_key(key)) {
            return Err(WireError("property name does not match required pattern"));
        }
        Ok(Self(value))
    }
}

impl From<Extensions> for BTreeMap<String, Json> {
    fn from(value: Extensions) -> Self {
        value.0
    }
}

impl IntoIterator for Extensions {
    type Item = (String, Json);
    type IntoIter = std::collections::btree_map::IntoIter<String, Json>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Extensions {
    type Item = (&'a String, &'a Json);
    type IntoIter = std::collections::btree_map::Iter<'a, String, Json>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl Wire for Extensions {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let map: BTreeMap<String, Json> = Object::parse(raw)?.additional()?;
        if map.keys().any(|key| !Self::is_valid_key(key)) {
            return Err(WireError("property name does not match required pattern"));
        }
        Ok(Self(map))
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        if self.0.keys().any(|key| !Self::is_valid_key(key)) {
            return Err(S::Error::custom(
                "property name does not match required pattern",
            ));
        }
        self.0.encode(serializer, budget)
    }
}

json_serde!(Extensions);

/// An open JSON object, not an arbitrary JSON value.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct JsonObject(BTreeMap<String, Json>);

impl JsonObject {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn as_map(&self) -> &BTreeMap<String, Json> {
        &self.0
    }

    pub fn as_map_mut(&mut self) -> &mut BTreeMap<String, Json> {
        &mut self.0
    }

    pub fn into_inner(self) -> BTreeMap<String, Json> {
        self.0
    }
}

impl Deref for JsonObject {
    type Target = BTreeMap<String, Json>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for JsonObject {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<BTreeMap<String, Json>> for JsonObject {
    fn from(value: BTreeMap<String, Json>) -> Self {
        Self(value)
    }
}

impl FromIterator<(String, Json)> for JsonObject {
    fn from_iter<I: IntoIterator<Item = (String, Json)>>(iter: I) -> Self {
        Self(BTreeMap::from_iter(iter))
    }
}

impl From<JsonObject> for BTreeMap<String, Json> {
    fn from(value: JsonObject) -> Self {
        value.0
    }
}

impl IntoIterator for JsonObject {
    type Item = (String, Json);
    type IntoIter = std::collections::btree_map::IntoIter<String, Json>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a JsonObject {
    type Item = (&'a String, &'a Json);
    type IntoIter = std::collections::btree_map::Iter<'a, String, Json>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut JsonObject {
    type Item = (&'a String, &'a mut Json);
    type IntoIter = std::collections::btree_map::IterMut<'a, String, Json>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

impl Wire for JsonObject {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Object::parse(raw)?.additional().map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(JsonObject);

/// Grammar of a registered name: provider, resolver, redactor or binding id.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Reference(String);

impl Reference {
    pub fn new(value: impl Into<String>) -> Result<Self, WireError> {
        let text = value.into();
        if !super::validate::match_pattern_1(&text) {
            return Err(WireError("contract string does not match required pattern"));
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

impl Deref for Reference {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

impl AsRef<str> for Reference {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for Reference {
    type Err = WireError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl TryFrom<String> for Reference {
    type Error = WireError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for Reference {
    type Error = WireError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Reference> for String {
    fn from(value: Reference) -> Self {
        value.0
    }
}

impl PartialEq<str> for Reference {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Reference {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Reference {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Wire for Reference {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::new(String::decode(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, _budget: usize) -> Result<S::Ok, S::Error> {
        if !super::validate::match_pattern_1(self.as_str()) {
            return Err(S::Error::custom(
                "contract string does not match required pattern",
            ));
        }
        serializer.serialize_str(self.as_str())
    }
}

json_serde!(Reference);

/// A bound in milliseconds; null is unbounded.
pub type TimeoutMs = Option<BoundedTimeoutMs>;

/// Named URIs an auditor MAY consult. Hosts MUST NOT dereference automatically (§14).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct VerificationPointers(BTreeMap<String, String>);

impl VerificationPointers {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn as_map(&self) -> &BTreeMap<String, String> {
        &self.0
    }

    pub fn as_map_mut(&mut self) -> &mut BTreeMap<String, String> {
        &mut self.0
    }

    pub fn into_inner(self) -> BTreeMap<String, String> {
        self.0
    }
}

impl Deref for VerificationPointers {
    type Target = BTreeMap<String, String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for VerificationPointers {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<BTreeMap<String, String>> for VerificationPointers {
    fn from(value: BTreeMap<String, String>) -> Self {
        Self(value)
    }
}

impl FromIterator<(String, String)> for VerificationPointers {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(iter: I) -> Self {
        Self(BTreeMap::from_iter(iter))
    }
}

impl From<VerificationPointers> for BTreeMap<String, String> {
    fn from(value: VerificationPointers) -> Self {
        value.0
    }
}

impl IntoIterator for VerificationPointers {
    type Item = (String, String);
    type IntoIter = std::collections::btree_map::IntoIter<String, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a VerificationPointers {
    type Item = (&'a String, &'a String);
    type IntoIter = std::collections::btree_map::Iter<'a, String, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut VerificationPointers {
    type Item = (&'a String, &'a mut String);
    type IntoIter = std::collections::btree_map::IterMut<'a, String, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

impl Wire for VerificationPointers {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Object::parse(raw)?.additional().map(Self)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        self.0.encode(serializer, budget)
    }
}

json_serde!(VerificationPointers);

/// Conditional payload of agent_startup (§4.2).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AgentInit {
    pub tools_registered: Vec<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentInit {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// agent_shutdown response: transforms are forbidden.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentShutdownHookResponse {
    pub verdict: NonTransformVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentShutdownHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentShutdownHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentShutdownHookResponse);

/// Candidate request at agent_shutdown; unknown members are ignored (§4.5).
#[derive(Clone, Debug, PartialEq)]
pub struct AgentShutdownRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub summary: Summary,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentShutdownRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::AgentShutdown;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "agent_shutdown")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            summary: object.required("summary")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "summary",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "agent_shutdown")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("summary", &Checked(&self.summary, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentShutdownRequest);

/// agent_startup response: transforms are forbidden.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentStartupHookResponse {
    pub verdict: NonTransformVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentStartupHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for AgentStartupHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentStartupHookResponse);

/// Candidate request at agent_startup; unknown members are ignored (§4.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentStartupRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub agent_init: AgentInit,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AgentStartupRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::AgentStartup;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "agent_startup")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            agent_init: object.required("agent_init")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "agent_init",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "agent_startup")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("agent_init", &Checked(&self.agent_init, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AgentStartupRequest);

/// allow: proceed. Absorbs warn through warnings[] (§5.1).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AllowVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl AllowVerdict {
    pub const DECISION: Decision = Decision::Allow;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "allow")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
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
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "allow")?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(AllowVerdict);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ApprovalConfig {
    /// §9. A registered approval resolver by reference, or null: liftable denies
    /// stay denies.
    pub resolver: Option<Option<String>>,
    /// §9 redaction seam. A registered approval redactor by reference, or null.
    pub redactor: Option<Option<String>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApprovalConfig {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            resolver: object.optional("resolver")?,
            redactor: object.optional("redactor")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ApprovalConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["resolver", "redactor"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.resolver {
            map.serialize_entry("resolver", &Checked(value, budget))?;
        }
        if let Some(value) = &self.redactor {
            map.serialize_entry("redactor", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ApprovalConfig);

/// Presence only; members are stripped by the projection.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ApprovalPresence {
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApprovalPresence {
    pub(super) fn from_object(object: Object) -> WireResult<Self> {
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
#[derive(Clone, Debug, PartialEq)]
pub struct ApprovalRequest {
    pub context_identity: Option<String>,
    pub interception_point: OpenInterceptionPoint,
    pub verdict: LiftableDeny,
    /// The AgentContext as presented to the resolver. MAY be redacted per host policy.
    pub context: Option<AgentContext>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApprovalRequest {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            context_identity: object.required("context_identity")?,
            interception_point: object.required("interception_point")?,
            verdict: object.required("verdict")?,
            context: object.optional("context")?,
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
                "context_identity",
                "interception_point",
                "verdict",
                "context",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("context_identity", &Checked(&self.context_identity, budget))?;
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.context {
            map.serialize_entry("context", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ApprovalRequest);

/// approve: the resolver lifts the deny with an allow verdict.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ApproveResolution {
    /// MUST equal the request's context_identity byte for byte (echo rule, §9);
    /// null echoes as null.
    pub context_identity: Option<String>,
    pub verdict: AllowVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ApproveResolution {
    pub const OUTCOME: Outcome = Outcome::Approve;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("outcome", "approve")?;
        Ok(Self {
            context_identity: object.required("context_identity")?,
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
        map.serialize_entry("outcome", "approve")?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ApproveResolution);

/// One interceptor binding (§7.7.4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Binding {
    /// Unique in the array; stamped on verdicts[].name (§10.3).
    pub id: Reference,
    /// A lookup key into the host's kind registry and nothing more: never a path,
    /// class name, URL or module the loader interprets. At least one dot, so every
    /// kind carries a namespace the host controls. The first segments agent_hooks
    /// and ctk are reserved. This specification defines no kinds.
    pub kind: String,
    /// Kind-specific; handed to the kind resolver unchanged. The loader interprets
    /// none of it; its one check here is the document-wide integer bound of §7.7.6
    /// (no integer token above 2^53 - 1, so the resolved form canonicalises).
    /// Default {}.
    pub config: Option<Json>,
    /// Points this binding runs at, each in the surface. Default: every surface
    /// point.
    pub at: Option<Vec<OpenInterceptionPoint>>,
    /// Per-binding bound. Default: configuration.timeouts.interceptor_ms; null is unbounded.
    pub timeout_ms: Option<TimeoutMs>,
    /// §6.3.1 failure posture for this binding: what the host does when the
    /// interceptor raises, times out or returns an invalid verdict. Default:
    /// configuration.failure.on_error.
    pub on_error: Option<OnError>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Binding {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            id: object.required("id")?,
            kind: object.required("kind")?,
            config: object.optional("config")?,
            at: object.optional("at")?,
            timeout_ms: object.optional("timeout_ms")?,
            on_error: object.optional("on_error")?,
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
            &["id", "kind", "config", "at", "timeout_ms", "on_error"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("id", &Checked(&self.id, budget))?;
        map.serialize_entry("kind", &Checked(&self.kind, budget))?;
        if let Some(value) = &self.config {
            map.serialize_entry("config", &Checked(value, budget))?;
        }
        if let Some(value) = &self.at {
            map.serialize_entry("at", &Checked(value, budget))?;
        }
        if let Some(value) = &self.timeout_ms {
            map.serialize_entry("timeout_ms", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_error {
            map.serialize_entry("on_error", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Binding);

/// The surface of a host that buffers output (§12.1a), the default:
/// exposure_bound is absent. An exposure_bound member is invalid here despite
/// openness (§4.5, §7.7.4).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BufferedSurface {
    /// Points the host emits; always includes agent_startup, input, output and
    /// agent_shutdown (§3.2), and omits the model or tool points only in pairs.
    pub interception_points: Option<Vec<OpenInterceptionPoint>>,
    pub capabilities: Option<Vec<Capability>>,
    pub profiles: Option<ProfileSupport>,
    /// §12.1a. false must be declared explicitly and requires exposure_bound.
    pub buffered_output: Option<bool>,
    /// Additional wire members, excluding the model's declared and prohibited keys.
    pub additional: BTreeMap<String, Json>,
}

impl BufferedSurface {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.check_additional(Some(&["exposure_bound"]))?;
        Ok(Self {
            interception_points: object.optional("interception_points")?,
            capabilities: object.optional("capabilities")?,
            profiles: object.optional("profiles")?,
            buffered_output: object.optional_literal_bool("buffered_output", true)?,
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
                "interception_points",
                "capabilities",
                "profiles",
                "buffered_output",
                "exposure_bound",
            ],
        )?;
        if self.buffered_output == Some(false) {
            return Err(S::Error::custom(
                "invalid fixed literal value for buffered_output",
            ));
        }
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.interception_points {
            map.serialize_entry("interception_points", &Checked(value, budget))?;
        }
        if let Some(value) = &self.capabilities {
            map.serialize_entry("capabilities", &Checked(value, budget))?;
        }
        if let Some(value) = &self.profiles {
            map.serialize_entry("profiles", &Checked(value, budget))?;
        }
        if let Some(value) = &self.buffered_output {
            map.serialize_entry("buffered_output", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(BufferedSurface);

/// §7.2. A knob the declared profile does not consult is refused, never cleared;
/// a consulted knob left unset takes the §7.2 default.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CompositionConfig {
    pub profile: Option<CompositionProfile>,
    /// Consulted by sequential/first_deny only; refused under any other profile (§7.7.3).
    pub on_approval: Option<OnApproval>,
    /// Consulted by parallel/unanimous only.
    pub on_disagreement: Option<ConflictResolution>,
    /// Consulted by parallel/strictest only.
    pub on_transform_conflict: Option<ConflictResolution>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl CompositionConfig {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            profile: object.optional("profile")?,
            on_approval: object.optional("on_approval")?,
            on_disagreement: object.optional("on_disagreement")?,
            on_transform_conflict: object.optional("on_transform_conflict")?,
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
                "profile",
                "on_approval",
                "on_disagreement",
                "on_transform_conflict",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.profile {
            map.serialize_entry("profile", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_approval {
            map.serialize_entry("on_approval", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_disagreement {
            map.serialize_entry("on_disagreement", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_transform_conflict {
            map.serialize_entry("on_transform_conflict", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(CompositionConfig);

/// Host configuration (§7.1). Every member is OPTIONAL; defaults are the values
/// the specification already names and fail closed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Configuration {
    /// §8.
    pub mode: Option<Mode>,
    pub composition: Option<CompositionConfig>,
    /// §10.1: "jcs-sha256" (the default), a registered custom provider name
    /// (^[a-z][a-z0-9_-]{0,63}$, never a jcs prefix), or null (identity-unbound).
    pub identity_provider: Option<Option<String>>,
    pub approval: Option<ApprovalConfig>,
    pub posture: Option<PostureConfig>,
    pub timeouts: Option<TimeoutsConfig>,
    pub records: Option<RecordsConfig>,
    pub failure: Option<FailureConfig>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Configuration {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            mode: object.optional("mode")?,
            composition: object.optional("composition")?,
            identity_provider: object.optional("identity_provider")?,
            approval: object.optional("approval")?,
            posture: object.optional("posture")?,
            timeouts: object.optional("timeouts")?,
            records: object.optional("records")?,
            failure: object.optional("failure")?,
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
                "mode",
                "composition",
                "identity_provider",
                "approval",
                "posture",
                "timeouts",
                "records",
                "failure",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.mode {
            map.serialize_entry("mode", &Checked(value, budget))?;
        }
        if let Some(value) = &self.composition {
            map.serialize_entry("composition", &Checked(value, budget))?;
        }
        if let Some(value) = &self.identity_provider {
            map.serialize_entry("identity_provider", &Checked(value, budget))?;
        }
        if let Some(value) = &self.approval {
            map.serialize_entry("approval", &Checked(value, budget))?;
        }
        if let Some(value) = &self.posture {
            map.serialize_entry("posture", &Checked(value, budget))?;
        }
        if let Some(value) = &self.timeouts {
            map.serialize_entry("timeouts", &Checked(value, budget))?;
        }
        if let Some(value) = &self.records {
            map.serialize_entry("records", &Checked(value, budget))?;
        }
        if let Some(value) = &self.failure {
            map.serialize_entry("failure", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Configuration);

/// deny: stop the action. Absorbs escalate through the approval block (§5.1).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DenyVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    /// Present only on deny: marks the deny as liftable by the approval seam (§9).
    /// MAY be empty; reserved for approver-facing parameters.
    pub approval: Option<JsonObject>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl DenyVerdict {
    pub const DECISION: Decision = Decision::Deny;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "deny")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            approval: object.optional("approval")?,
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
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
                "approval",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "deny")?;
        if let Some(value) = &self.approval {
            map.serialize_entry("approval", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(DenyVerdict);

/// Offline-verifiable evidence attached to a verdict (§14).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Evidence {
    /// Content address (sha256:<hex>) or URI of an offline-verifiable proof.
    pub artefact: Option<String>,
    pub verification_pointers: Option<VerificationPointers>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Evidence {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FailureConfig {
    /// §6.3.1. The document default every binding's on_error inherits. deny keeps
    /// the §6.3 substituted deny; continue substitutes an allow carrying
    /// host_warning:control_failed and records the cause in substituted_for.
    pub on_error: Option<OnError>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl FailureConfig {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FirstDenySupport {
    pub on_approval: Option<Vec<OnApproval>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl FirstDenySupport {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Host {
    /// Lowercase host identifier, 1 to 64 characters.
    pub name: String,
    pub version: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Host {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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
/// its format and behavior; this file describes agent-hooks/0.8. Every object is
/// open: a loader ignores members this version does not define (§4.5), and they
/// never enter the resolved form. Value sets are open too; §4.5 gives each
/// unknown value its fail-safe meaning. This schema
/// is self-contained so a settings validator can use it alone. Rules it cannot
/// express (knob consistency, the §3.2 floor, surface against the host's code,
/// registered names) live in the loader (§7.7.6).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HostDeclaration {
    pub configuration: Option<Configuration>,
    /// Ordered: array order is dispatch order. REQUIRED, so an empty-deny host
    /// (zero bindings) is written down rather than arrived at by omission. Binding
    /// ids are unique.
    pub bindings: Vec<Binding>,
    /// Ignored by the loader; kept for editors.
    pub schema: Option<String>,
    /// OPTIONAL. An operator label for logs. Never stamped on records.
    pub id: Option<String>,
    pub host: Option<Host>,
    /// The declared surface (§13.1) in file form. OPTIONAL: when absent the host's
    /// own code surface applies. Every stated member must be a subset of what the
    /// host's code reports; a document a conformance claim cites carries this block
    /// explicitly.
    pub surface: Option<Surface>,
    /// Host-specific extras, kept verbatim and never read by the loader. Keys
    /// follow the §4.6 namespace rule; the §4.6 reserved namespaces apply.
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl HostDeclaration {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        Ok(Self {
            configuration: object.optional("configuration")?,
            bindings: object.required("bindings")?,
            schema: object.optional("$schema")?,
            id: object.optional("id")?,
            host: object.optional("host")?,
            surface: object.optional("surface")?,
            extensions: object.optional("extensions")?,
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
                "configuration",
                "bindings",
                "$schema",
                "spec",
                "id",
                "host",
                "surface",
                "extensions",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.configuration {
            map.serialize_entry("configuration", &Checked(value, budget))?;
        }
        map.serialize_entry("bindings", &Checked(&self.bindings, budget))?;
        if let Some(value) = &self.schema {
            map.serialize_entry("$schema", &Checked(value, budget))?;
        }
        map.serialize_entry("spec", SPEC_VERSION)?;
        if let Some(value) = &self.id {
            map.serialize_entry("id", &Checked(value, budget))?;
        }
        if let Some(value) = &self.host {
            map.serialize_entry("host", &Checked(value, budget))?;
        }
        if let Some(value) = &self.surface {
            map.serialize_entry("surface", &Checked(value, budget))?;
        }
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(HostDeclaration);

/// Conditional payload of input (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Input {
    pub content: Json,
    pub role: InputRole,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Input {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// input response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputHookResponse {
    pub verdict: InputHookResponseVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InputHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InputHookResponse);

/// Replaces the complete input payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputHookTransform {
    pub input: Input,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputHookTransform {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub input: Input,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::Input;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "input")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            input: object.required("input")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "input",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "input")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("input", &Checked(&self.input, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InputRequest);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputTransformVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: InputHookTransform,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InputTransformVerdict {
    pub const DECISION: Decision = Decision::Transform;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "transform")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for InputTransformVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
                "transform",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "transform")?;
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InputTransformVerdict);

/// Host-side record of one emission (AGENT-HOOKS-0.1 §10.3). Payload-free:
/// identities (when a provider is declared) bind the record to the exact
/// pre/post-composition context; decided_by provides attribution; composition
/// makes the record interpretable without out-of-band host configuration.
///
/// Two rules relate members and cannot be typed, so they are written as JSON
/// Schema in the allOf extension below and copied through by the emitter: verdicts
/// is REQUIRED under the multi-verdict profiles (§7.4), and the identities are
/// null when identity_provider is null (§10.3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InterceptionRecord {
    pub interception_point: OpenInterceptionPoint,
    pub mode: Mode,
    pub verdict: VerdictProjection,
    /// Identity provider output on the context before dispatch; null iff identity_provider is null.
    pub input_identity: Option<String>,
    /// Identity provider output after composition completes; null iff identity_provider is null.
    pub enforced_identity: Option<String>,
    /// The declared identity provider (§10.1): "jcs-sha256", a host-defined id
    /// (name rules enforced: ^[a-z][a-z0-9_-]*$ and never a jcs prefix), or null
    /// (identity-unbound).
    pub identity_provider: Option<String>,
    /// OPTIONAL. The context's RFC 3339 UTC timestamp as an instant (§10.3); absent
    /// when the context lacked the field.
    pub timestamp: Option<String>,
    /// OPTIONAL. W3C Trace Context identifiers echoed from the context's optional
    /// trace block (§4.5, §10.3); absent when the context carried neither member.
    pub trace: Option<Trace>,
    /// Registration index of the interceptor whose verdict won aggregation or whose
    /// liftable deny was consulted (§7.6); null for a pure-allow combination or a
    /// host-synthesized verdict.
    pub decided_by: Option<Option<u64>>,
    /// The composition profile and knobs in effect for this emission (§7.1).
    pub composition: InterceptionRecordComposition,
    /// Payload-free per-interceptor summary. REQUIRED in multi-verdict profiles
    /// (sequential/run_all, parallel/*) and whenever any slot carries
    /// substituted_for (§6.3.1); otherwise OPTIONAL in sequential/first_deny.
    pub verdicts: Option<Vec<VerdictSlot>>,
    /// true iff one or more registered interceptors were never invoked in this
    /// emission (short-circuit, approval-stop, or a failed fold-transform). Defined
    /// for the sequential profiles (§7.4).
    pub fold_truncated: Option<bool>,
    /// Consultation outcome (§7.6, §10.3): "approval" iff a permit resolution
    /// substituted for a verdict; "rejection" iff the seam was consulted and did not
    /// lift the deny; absent iff never consulted.
    pub resolved_by: Option<ResolvedBy>,
    /// Number of interceptors registered at emission time (§10.3).
    pub interceptors_registered: u64,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InterceptionRecord {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            interception_point: object.required("interception_point")?,
            mode: object.required("mode")?,
            verdict: object.required("verdict")?,
            input_identity: object.required("input_identity")?,
            enforced_identity: object.required("enforced_identity")?,
            identity_provider: object.required("identity_provider")?,
            timestamp: object.optional("timestamp")?,
            trace: object.optional("trace")?,
            decided_by: object.optional("decided_by")?,
            composition: object.required("composition")?,
            verdicts: object.optional("verdicts")?,
            fold_truncated: object.optional("fold_truncated")?,
            resolved_by: object.optional("resolved_by")?,
            interceptors_registered: object.required("interceptors_registered")?,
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
                "interception_point",
                "mode",
                "verdict",
                "input_identity",
                "enforced_identity",
                "identity_provider",
                "timestamp",
                "trace",
                "decided_by",
                "composition",
                "verdicts",
                "fold_truncated",
                "resolved_by",
                "interceptors_registered",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry(
            "interception_point",
            &Checked(&self.interception_point, budget),
        )?;
        map.serialize_entry("mode", &Checked(&self.mode, budget))?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        map.serialize_entry("input_identity", &Checked(&self.input_identity, budget))?;
        map.serialize_entry(
            "enforced_identity",
            &Checked(&self.enforced_identity, budget),
        )?;
        map.serialize_entry(
            "identity_provider",
            &Checked(&self.identity_provider, budget),
        )?;
        if let Some(value) = &self.timestamp {
            map.serialize_entry("timestamp", &Checked(value, budget))?;
        }
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        if let Some(value) = &self.decided_by {
            map.serialize_entry("decided_by", &Checked(value, budget))?;
        }
        map.serialize_entry("composition", &Checked(&self.composition, budget))?;
        if let Some(value) = &self.verdicts {
            map.serialize_entry("verdicts", &Checked(value, budget))?;
        }
        if let Some(value) = &self.fold_truncated {
            map.serialize_entry("fold_truncated", &Checked(value, budget))?;
        }
        if let Some(value) = &self.resolved_by {
            map.serialize_entry("resolved_by", &Checked(value, budget))?;
        }
        map.serialize_entry(
            "interceptors_registered",
            &Checked(&self.interceptors_registered, budget),
        )?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InterceptionRecord);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InterceptionRecordComposition {
    pub profile: CompositionProfile,
    pub on_approval: Option<OnApproval>,
    pub on_disagreement: Option<ConflictResolution>,
    pub on_transform_conflict: Option<ConflictResolution>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl InterceptionRecordComposition {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            profile: object.required("profile")?,
            on_approval: object.optional("on_approval")?,
            on_disagreement: object.optional("on_disagreement")?,
            on_transform_conflict: object.optional("on_transform_conflict")?,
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
                "profile",
                "on_approval",
                "on_disagreement",
                "on_transform_conflict",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("profile", &Checked(&self.profile, budget))?;
        if let Some(value) = &self.on_approval {
            map.serialize_entry("on_approval", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_disagreement {
            map.serialize_entry("on_disagreement", &Checked(value, budget))?;
        }
        if let Some(value) = &self.on_transform_conflict {
            map.serialize_entry("on_transform_conflict", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(InterceptionRecordComposition);

/// The liftable deny being consulted: an interceptor's (passes §5,
/// verdict.schema.json) or the host-synthesized §7.5 shape, whose reason is a
/// reserved host_error:* string that §5 forbids interceptors to emit — so this
/// member is validated against the §5 schema only when its reason is not
/// host_error:*.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LiftableDeny {
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl LiftableDeny {
    pub const DECISION: Decision = Decision::Deny;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "deny")?;
        Ok(Self {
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
        map.serialize_entry("decision", "deny")?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(LiftableDeny);

/// One message of the model request (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    pub role: String,
    pub content: Json,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Message {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            role: object.required("role")?,
            content: object.required("content")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Message {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["role", "content"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("role", &Checked(&self.role, budget))?;
        map.serialize_entry("content", &Checked(&self.content, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Message);

/// Conditional payload of pre_model_call and post_model_call (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Model {
    pub id: String,
    pub vendor: Option<String>,
    pub params: Option<JsonObject>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Model {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            id: object.required("id")?,
            vendor: object.optional("vendor")?,
            params: object.optional("params")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Model {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["id", "vendor", "params"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("id", &Checked(&self.id, budget))?;
        if let Some(value) = &self.vendor {
            map.serialize_entry("vendor", &Checked(value, budget))?;
        }
        if let Some(value) = &self.params {
            map.serialize_entry("params", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Model);

/// Conditional payload of output (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Output {
    pub content: Json,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Output {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// output response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputHookResponse {
    pub verdict: OutputHookResponseVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for OutputHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(OutputHookResponse);

/// Replaces the complete output payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputHookTransform {
    pub output: Output,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputHookTransform {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub output: Output,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::Output;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "output")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            output: object.required("output")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "output",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "output")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("output", &Checked(&self.output, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(OutputRequest);

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputTransformVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: OutputHookTransform,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl OutputTransformVerdict {
    pub const DECISION: Decision = Decision::Transform;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "transform")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for OutputTransformVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
                "transform",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "transform")?;
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(OutputTransformVerdict);

/// Candidate request at post_model_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostModelCallRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub model: Model,
    pub response: Response,
    pub request_id: Option<String>,
    pub usage: Option<Usage>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelCallRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::PostModelCall;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "post_model_call")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            model: object.required("model")?,
            response: object.required("response")?,
            request_id: object.optional("request_id")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "model",
                "response",
                "request_id",
                "usage",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "post_model_call")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("model", &Checked(&self.model, budget))?;
        map.serialize_entry("response", &Checked(&self.response, budget))?;
        if let Some(value) = &self.request_id {
            map.serialize_entry("request_id", &Checked(value, budget))?;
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostModelHookResponse {
    pub verdict: PostModelHookResponseVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostModelHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostModelHookResponse);

/// Replaces the complete model response payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostModelHookTransform {
    pub response: Response,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelHookTransform {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostModelTransformVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PostModelHookTransform,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostModelTransformVerdict {
    pub const DECISION: Decision = Decision::Transform;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "transform")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostModelTransformVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
                "transform",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "transform")?;
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostModelTransformVerdict);

/// Candidate request at post_tool_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug, PartialEq)]
pub struct PostToolCallRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub tool_call: ToolCall,
    pub tool_result: ToolResult,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolCallRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::PostToolCall;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "post_tool_call")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            tool_call: object.required("tool_call")?,
            tool_result: object.required("tool_result")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "tool_call",
                "tool_result",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "post_tool_call")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("tool_call", &Checked(&self.tool_call, budget))?;
        map.serialize_entry("tool_result", &Checked(&self.tool_result, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostToolCallRequest);

/// post_tool_call response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostToolHookResponse {
    pub verdict: PostToolHookResponseVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostToolHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostToolHookResponse);

/// Replaces only the value of the tool result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostToolHookTransform {
    pub value: Json,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolHookTransform {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostToolTransformVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PostToolHookTransform,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostToolTransformVerdict {
    pub const DECISION: Decision = Decision::Transform;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "transform")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PostToolTransformVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
                "transform",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "transform")?;
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PostToolTransformVerdict);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PostureConfig {
    /// §13.1. Must equal the posture the host's code implements.
    pub tool_seam_host_error: Option<ToolSeamHostError>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PostureConfig {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// Candidate request at pre_model_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreModelCallRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub model: Model,
    pub messages: Vec<Message>,
    pub tools: Option<Vec<ToolDecl>>,
    pub request_id: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelCallRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::PreModelCall;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "pre_model_call")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            model: object.required("model")?,
            messages: object.required("messages")?,
            tools: object.optional("tools")?,
            request_id: object.optional("request_id")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "model",
                "messages",
                "tools",
                "request_id",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "pre_model_call")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("model", &Checked(&self.model, budget))?;
        map.serialize_entry("messages", &Checked(&self.messages, budget))?;
        if let Some(value) = &self.tools {
            map.serialize_entry("tools", &Checked(value, budget))?;
        }
        if let Some(value) = &self.request_id {
            map.serialize_entry("request_id", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreModelCallRequest);

/// pre_model_call response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreModelHookResponse {
    pub verdict: PreModelHookResponseVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreModelHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreModelHookResponse);

/// Replaces the complete model-message array.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PreModelHookTransform {
    pub messages: Vec<Message>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelHookTransform {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PreModelTransformVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PreModelHookTransform,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreModelTransformVerdict {
    pub const DECISION: Decision = Decision::Transform;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "transform")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreModelTransformVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
                "transform",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "transform")?;
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreModelTransformVerdict);

/// Candidate request at pre_tool_call; unknown members are ignored (§4.5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreToolCallRequest {
    pub timestamp: PayloadTimestamp,
    /// Correlation identifiers; not authentication or authorization evidence.
    pub trace: Option<Trace>,
    pub extensions: Option<Extensions>,
    pub tool_call: ToolCall,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolCallRequest {
    pub const SPEC_VERSION: &'static str = SPEC_VERSION;
    pub const INTERCEPTION_POINT: InterceptionPoint = InterceptionPoint::PreToolCall;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("spec", SPEC_VERSION)?;
        object.required_literal_str("interception_point", "pre_tool_call")?;
        Ok(Self {
            timestamp: object.required("timestamp")?,
            trace: object.optional("trace")?,
            extensions: object.optional("extensions")?,
            tool_call: object.required("tool_call")?,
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
                "spec",
                "timestamp",
                "trace",
                "interception_point",
                "extensions",
                "tool_call",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("spec", SPEC_VERSION)?;
        map.serialize_entry("timestamp", &Checked(&self.timestamp, budget))?;
        if let Some(value) = &self.trace {
            map.serialize_entry("trace", &Checked(value, budget))?;
        }
        map.serialize_entry("interception_point", "pre_tool_call")?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        map.serialize_entry("tool_call", &Checked(&self.tool_call, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreToolCallRequest);

/// pre_tool_call response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreToolHookResponse {
    pub verdict: PreToolHookResponseVerdict,
    pub extensions: Option<Extensions>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolHookResponse {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            verdict: object.required("verdict")?,
            extensions: object.optional("extensions")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreToolHookResponse {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["verdict", "extensions"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        if let Some(value) = &self.extensions {
            map.serialize_entry("extensions", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreToolHookResponse);

/// Replaces the complete tool args for the pre-tool hook.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PreToolHookTransform {
    pub args: JsonObject,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolHookTransform {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// transform: proceed with the hook-specific replacement payload.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PreToolTransformVerdict {
    /// Interceptor-supplied machine identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11).
    pub reason: Option<String>,
    /// Human-readable text for the caller.
    pub message: Option<String>,
    /// Recorded concerns that do not affect control flow (§5.1). Permitted on any
    /// decision; unioned across an emission's verdicts (§7.3). Reasons starting with
    /// host_warning: are reserved for the host (§11.1).
    pub warnings: Option<Vec<Warning>>,
    pub evidence: Option<Evidence>,
    /// Interceptor-supplied labels the host MUST persist with the produced data and
    /// resurface on later interception points (§5.4).
    pub result_labels: Option<Vec<String>>,
    pub transform: PreToolHookTransform,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl PreToolTransformVerdict {
    pub const DECISION: Decision = Decision::Transform;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("decision", "transform")?;
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            transform: object.required("transform")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for PreToolTransformVerdict {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &[
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "decision",
                "transform",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        map.serialize_entry("decision", "transform")?;
        map.serialize_entry("transform", &Checked(&self.transform, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(PreToolTransformVerdict);

/// Profiles and the knob values supported under each (§13.1). Only the knobs a
/// profile consults may appear; an absent knob member means the §7.2 default
/// value only.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProfileSupport {
    pub sequential_first_deny: Option<FirstDenySupport>,
    pub sequential_run_all: Option<RunAllSupport>,
    pub parallel_strictest: Option<StrictestSupport>,
    pub parallel_unanimous: Option<UnanimousSupport>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ProfileSupport {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            sequential_first_deny: object.optional("sequential/first_deny")?,
            sequential_run_all: object.optional("sequential/run_all")?,
            parallel_strictest: object.optional("parallel/strictest")?,
            parallel_unanimous: object.optional("parallel/unanimous")?,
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
                "sequential/first_deny",
                "sequential/run_all",
                "parallel/strictest",
                "parallel/unanimous",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.sequential_first_deny {
            map.serialize_entry("sequential/first_deny", &Checked(value, budget))?;
        }
        if let Some(value) = &self.sequential_run_all {
            map.serialize_entry("sequential/run_all", &Checked(value, budget))?;
        }
        if let Some(value) = &self.parallel_strictest {
            map.serialize_entry("parallel/strictest", &Checked(value, budget))?;
        }
        if let Some(value) = &self.parallel_unanimous {
            map.serialize_entry("parallel/unanimous", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ProfileSupport);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RecordsConfig {
    /// In-memory record buffer bound; null (the default) is unbounded. The maximum
    /// is 2^53 - 1 so the resolved document always canonicalises (§4.4).
    pub max_buffered: Option<Option<u64>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl RecordsConfig {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        let value = Self {
            max_buffered: object.optional("max_buffered")?,
            additional: object.additional()?,
        };
        if let Some(Some(value)) = value.max_buffered {
            if !(1..=9007199254740991).contains(&value) {
                return Err(WireError("contract integer out of range"));
            }
        }
        Ok(value)
    }
}

impl Wire for RecordsConfig {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["max_buffered"])?;
        if let Some(Some(value)) = self.max_buffered {
            if !(1..=9007199254740991).contains(&value) {
                return Err(S::Error::custom("contract integer out of range"));
            }
        }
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

/// reject: the resolver keeps a deny.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RejectResolution {
    /// MUST equal the request's context_identity byte for byte (echo rule, §9);
    /// null echoes as null.
    pub context_identity: Option<String>,
    pub verdict: DenyVerdict,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl RejectResolution {
    pub const OUTCOME: Outcome = Outcome::Reject;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_str("outcome", "reject")?;
        Ok(Self {
            context_identity: object.required("context_identity")?,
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
        map.serialize_entry("outcome", "reject")?;
        map.serialize_entry("verdict", &Checked(&self.verdict, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(RejectResolution);

/// Conditional payload of post_model_call (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    pub content: Json,
    pub tool_calls: Vec<ToolCallRequest>,
    pub finish_reason: String,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Response {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            content: object.required("content")?,
            tool_calls: object.required("tool_calls")?,
            finish_reason: object.required("finish_reason")?,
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
            &["content", "tool_calls", "finish_reason"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("content", &Checked(&self.content, budget))?;
        map.serialize_entry("tool_calls", &Checked(&self.tool_calls, budget))?;
        map.serialize_entry("finish_reason", &Checked(&self.finish_reason, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Response);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RunAllSupport {
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl RunAllSupport {
    pub(super) fn from_object(object: Object) -> WireResult<Self> {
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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StrictestSupport {
    pub on_transform_conflict: Option<Vec<ConflictResolution>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl StrictestSupport {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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

/// Conditional payload of agent_shutdown (§4.2).
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub reason: SummaryReason,
    pub tool_calls: Option<u64>,
    pub errors: Option<u64>,
    pub duration_seconds: Option<f64>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Summary {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        let value = Self {
            reason: object.required("reason")?,
            tool_calls: object.optional("tool_calls")?,
            errors: object.optional("errors")?,
            duration_seconds: object.optional("duration_seconds")?,
            additional: object.additional()?,
        };
        if let Some(value) = value.duration_seconds {
            if value < 0.0 {
                return Err(WireError("contract number below minimum"));
            }
        }
        Ok(value)
    }
}

impl Wire for Summary {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(
            &self.additional,
            &["reason", "tool_calls", "errors", "duration_seconds"],
        )?;
        if let Some(value) = self.duration_seconds {
            if value < 0.0 {
                return Err(S::Error::custom("contract number below minimum"));
            }
        }
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("reason", &Checked(&self.reason, budget))?;
        if let Some(value) = &self.tool_calls {
            map.serialize_entry("tool_calls", &Checked(value, budget))?;
        }
        if let Some(value) = &self.errors {
            map.serialize_entry("errors", &Checked(value, budget))?;
        }
        if let Some(value) = &self.duration_seconds {
            map.serialize_entry("duration_seconds", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Summary);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TimeoutsConfig {
    /// §7 interceptor bound; default 5000. null means unbounded and must be written out.
    pub interceptor_ms: Option<TimeoutMs>,
    /// §9 resolver bound; defaults to the value of interceptor_ms.
    pub approval_resolver_ms: Option<TimeoutMs>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl TimeoutsConfig {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            interceptor_ms: object.optional("interceptor_ms")?,
            approval_resolver_ms: object.optional("approval_resolver_ms")?,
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
            &["interceptor_ms", "approval_resolver_ms"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.interceptor_ms {
            map.serialize_entry("interceptor_ms", &Checked(value, budget))?;
        }
        if let Some(value) = &self.approval_resolver_ms {
            map.serialize_entry("approval_resolver_ms", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(TimeoutsConfig);

/// Conditional payload of pre_tool_call and post_tool_call (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: JsonObject,
    pub content_hash: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolCall {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            id: object.required("id")?,
            name: object.required("name")?,
            args: object.required("args")?,
            content_hash: object.optional("content_hash")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ToolCall {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["id", "name", "args", "content_hash"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("id", &Checked(&self.id, budget))?;
        map.serialize_entry("name", &Checked(&self.name, budget))?;
        map.serialize_entry("args", &Checked(&self.args, budget))?;
        if let Some(value) = &self.content_hash {
            map.serialize_entry("content_hash", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ToolCall);

/// One tool call the model asked for (§4.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolCallRequest {
    pub id: Option<String>,
    pub name: String,
    pub args: JsonObject,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolCallRequest {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            id: object.optional("id")?,
            name: object.required("name")?,
            args: object.required("args")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for ToolCallRequest {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["id", "name", "args"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.id {
            map.serialize_entry("id", &Checked(value, budget))?;
        }
        map.serialize_entry("name", &Checked(&self.name, budget))?;
        map.serialize_entry("args", &Checked(&self.args, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ToolCallRequest);

/// One declared tool (§4.3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolDecl {
    pub name: String,
    pub description: Option<String>,
    pub schema: Option<JsonObject>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolDecl {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            name: object.required("name")?,
            description: object.optional("description")?,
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
        reject_collisions(&self.additional, &["name", "description", "schema"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("name", &Checked(&self.name, budget))?;
        if let Some(value) = &self.description {
            map.serialize_entry("description", &Checked(value, budget))?;
        }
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
#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    pub value: Json,
    pub is_error: bool,
    pub duration_ms: Option<f64>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl ToolResult {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        let value = Self {
            value: object.required("value")?,
            is_error: object.required("is_error")?,
            duration_ms: object.optional("duration_ms")?,
            additional: object.additional()?,
        };
        if let Some(value) = value.duration_ms {
            if value < 0.0 {
                return Err(WireError("contract number below minimum"));
            }
        }
        Ok(value)
    }
}

impl Wire for ToolResult {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["value", "is_error", "duration_ms"])?;
        if let Some(value) = self.duration_ms {
            if value < 0.0 {
                return Err(S::Error::custom("contract number below minimum"));
            }
        }
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("value", &Checked(&self.value, budget))?;
        map.serialize_entry("is_error", &Checked(&self.is_error, budget))?;
        if let Some(value) = &self.duration_ms {
            map.serialize_entry("duration_ms", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(ToolResult);

/// W3C Trace Context identifiers (§4.5, §10.3).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Trace {
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Trace {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            trace_id: object.optional("trace_id")?,
            span_id: object.optional("span_id")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Trace {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["trace_id", "span_id"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.trace_id {
            map.serialize_entry("trace_id", &Checked(value, budget))?;
        }
        if let Some(value) = &self.span_id {
            map.serialize_entry("span_id", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Trace);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UnanimousSupport {
    pub on_disagreement: Option<Vec<ConflictResolution>>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl UnanimousSupport {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnbufferedSurface {
    /// Points the host emits; always includes agent_startup, input, output and
    /// agent_shutdown (§3.2), and omits the model or tool points only in pairs.
    pub interception_points: Option<Vec<OpenInterceptionPoint>>,
    pub capabilities: Option<Vec<Capability>>,
    pub profiles: Option<ProfileSupport>,
    /// §12.1a. Present iff buffered_output is false.
    pub exposure_bound: String,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl UnbufferedSurface {
    pub const BUFFERED_OUTPUT: bool = false;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.required_literal_bool("buffered_output", false)?;
        Ok(Self {
            interception_points: object.optional("interception_points")?,
            capabilities: object.optional("capabilities")?,
            profiles: object.optional("profiles")?,
            exposure_bound: object.required("exposure_bound")?,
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
                "interception_points",
                "capabilities",
                "profiles",
                "buffered_output",
                "exposure_bound",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.interception_points {
            map.serialize_entry("interception_points", &Checked(value, budget))?;
        }
        if let Some(value) = &self.capabilities {
            map.serialize_entry("capabilities", &Checked(value, budget))?;
        }
        if let Some(value) = &self.profiles {
            map.serialize_entry("profiles", &Checked(value, budget))?;
        }
        map.serialize_entry("buffered_output", &false)?;
        map.serialize_entry("exposure_bound", &Checked(&self.exposure_bound, budget))?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(UnbufferedSurface);

/// unresolved: no decision; the deny stands and no verdict is carried.
/// A `verdict` member, even null, is invalid here despite openness (§4.5).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UnresolvedResolution {
    /// MUST equal the request's context_identity byte for byte (echo rule, §9);
    /// null echoes as null.
    pub context_identity: Option<String>,
    /// Additional wire members, excluding the model's declared and prohibited keys.
    pub additional: BTreeMap<String, Json>,
}

impl UnresolvedResolution {
    pub const OUTCOME: Outcome = Outcome::Unresolved;

    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        object.check_additional(Some(&["verdict"]))?;
        object.required_literal_str("outcome", "unresolved")?;
        Ok(Self {
            context_identity: object.required("context_identity")?,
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
        map.serialize_entry("outcome", "unresolved")?;
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(UnresolvedResolution);

/// Token usage of a model call (§4.3).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Usage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Usage {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            prompt_tokens: object.optional("prompt_tokens")?,
            completion_tokens: object.optional("completion_tokens")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Usage {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["prompt_tokens", "completion_tokens"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.prompt_tokens {
            map.serialize_entry("prompt_tokens", &Checked(value, budget))?;
        }
        if let Some(value) = &self.completion_tokens {
            map.serialize_entry("completion_tokens", &Checked(value, budget))?;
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerdictProjection {
    pub decision: Decision,
    /// Known host-synthesized values are listed by HostErrorReason (§11);
    /// interceptor-defined reasons remain open strings.
    pub reason: Option<String>,
    pub message: Option<String>,
    pub warnings: Option<Vec<WarningProjection>>,
    pub evidence: Option<Evidence>,
    pub result_labels: Option<Vec<String>>,
    pub approval: Option<ApprovalPresence>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl VerdictProjection {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            decision: object.required("decision")?,
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            warnings: object.optional("warnings")?,
            evidence: object.optional("evidence")?,
            result_labels: object.optional("result_labels")?,
            approval: object.optional("approval")?,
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
                "decision",
                "reason",
                "message",
                "warnings",
                "evidence",
                "result_labels",
                "approval",
            ],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        if let Some(value) = &self.warnings {
            map.serialize_entry("warnings", &Checked(value, budget))?;
        }
        if let Some(value) = &self.evidence {
            map.serialize_entry("evidence", &Checked(value, budget))?;
        }
        if let Some(value) = &self.result_labels {
            map.serialize_entry("result_labels", &Checked(value, budget))?;
        }
        if let Some(value) = &self.approval {
            map.serialize_entry("approval", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(VerdictProjection);

/// Payload-free summary of one interceptor's verdict (§10.3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerdictSlot {
    pub index: u64,
    pub decision: Decision,
    pub reason: Option<String>,
    /// Host-chosen payload-free registration identifier for the interceptor at index (§10.3).
    pub name: Option<String>,
    /// Present iff this slot's verdict is the allow the host substituted under
    /// on_error: continue (§6.3.1): the host_error reason the §6.3 deny would have
    /// carried. The entry's decision is allow and reason is absent.
    pub substituted_for: Option<SubstitutedFor>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl VerdictSlot {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            index: object.required("index")?,
            decision: object.required("decision")?,
            reason: object.optional("reason")?,
            name: object.optional("name")?,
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
            &["index", "decision", "reason", "name", "substituted_for"],
        )?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("index", &Checked(&self.index, budget))?;
        map.serialize_entry("decision", &Checked(&self.decision, budget))?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.name {
            map.serialize_entry("name", &Checked(value, budget))?;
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

/// A recorded concern that does not affect control flow (§5.1).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Warning {
    /// Interceptor-supplied warning identifier. The host_error: prefix is reserved
    /// for host-synthesized failures (§11) and host_warning: for host-synthesized
    /// warnings (§11.1); an interceptor warning with either prefix fails §5
    /// validation.
    pub reason: Option<String>,
    pub message: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl Warning {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for Warning {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["reason", "message"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(Warning);

/// Warning metadata retained in a payload-free record projection.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WarningProjection {
    pub reason: Option<String>,
    pub message: Option<String>,
    /// Additional wire members, excluding the model's declared keys.
    pub additional: BTreeMap<String, Json>,
}

impl WarningProjection {
    pub(super) fn from_object(mut object: Object) -> WireResult<Self> {
        Ok(Self {
            reason: object.optional("reason")?,
            message: object.optional("message")?,
            additional: object.additional()?,
        })
    }
}

impl Wire for WarningProjection {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        Self::from_object(Object::parse(raw)?)
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        reject_collisions(&self.additional, &["reason", "message"])?;
        let budget = enter_container::<S::Error>(budget)?;
        let mut map = serializer.serialize_map(None)?;
        if let Some(value) = &self.reason {
            map.serialize_entry("reason", &Checked(value, budget))?;
        }
        if let Some(value) = &self.message {
            map.serialize_entry("message", &Checked(value, budget))?;
        }
        for (key, value) in &self.additional {
            map.serialize_entry(key, &Checked(value, budget))?;
        }
        map.end()
    }
}

json_serde!(WarningProjection);

/// Payload a host constructs at each interception point (AGENT-HOOKS-0.1 §4).
/// Each variant requires its discriminator and own hook payload, with shared
/// metadata and optional namespaced extensions.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentContext {
    AgentStartup(Box<AgentStartupRequest>),
    Input(Box<InputRequest>),
    PreModelCall(Box<PreModelCallRequest>),
    PostModelCall(Box<PostModelCallRequest>),
    PreToolCall(Box<PreToolCallRequest>),
    PostToolCall(Box<PostToolCallRequest>),
    Output(Box<OutputRequest>),
    AgentShutdown(Box<AgentShutdownRequest>),
}

impl From<AgentStartupRequest> for AgentContext {
    fn from(value: AgentStartupRequest) -> Self {
        Self::AgentStartup(Box::new(value))
    }
}

impl From<InputRequest> for AgentContext {
    fn from(value: InputRequest) -> Self {
        Self::Input(Box::new(value))
    }
}

impl From<PreModelCallRequest> for AgentContext {
    fn from(value: PreModelCallRequest) -> Self {
        Self::PreModelCall(Box::new(value))
    }
}

impl From<PostModelCallRequest> for AgentContext {
    fn from(value: PostModelCallRequest) -> Self {
        Self::PostModelCall(Box::new(value))
    }
}

impl From<PreToolCallRequest> for AgentContext {
    fn from(value: PreToolCallRequest) -> Self {
        Self::PreToolCall(Box::new(value))
    }
}

impl From<PostToolCallRequest> for AgentContext {
    fn from(value: PostToolCallRequest) -> Self {
        Self::PostToolCall(Box::new(value))
    }
}

impl From<OutputRequest> for AgentContext {
    fn from(value: OutputRequest) -> Self {
        Self::Output(Box::new(value))
    }
}

impl From<AgentShutdownRequest> for AgentContext {
    fn from(value: AgentShutdownRequest) -> Self {
        Self::AgentShutdown(Box::new(value))
    }
}

impl Wire for AgentContext {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("interception_point")? {
            Tag::Text(value) if value == "agent_startup" => {
                AgentStartupRequest::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "input" => {
                InputRequest::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "pre_model_call" => {
                PreModelCallRequest::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "post_model_call" => {
                PostModelCallRequest::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "pre_tool_call" => {
                PreToolCallRequest::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "post_tool_call" => {
                PostToolCallRequest::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "output" => {
                OutputRequest::from_object(object).map(Self::from)
            }
            Tag::Text(value) if value == "agent_shutdown" => {
                AgentShutdownRequest::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::AgentStartup(value) => value.encode(serializer, budget),
            Self::Input(value) => value.encode(serializer, budget),
            Self::PreModelCall(value) => value.encode(serializer, budget),
            Self::PostModelCall(value) => value.encode(serializer, budget),
            Self::PreToolCall(value) => value.encode(serializer, budget),
            Self::PostToolCall(value) => value.encode(serializer, budget),
            Self::Output(value) => value.encode(serializer, budget),
            Self::AgentShutdown(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(AgentContext);

/// What the resolver returns (§9).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ApprovalResolution {
    Approve(Box<ApproveResolution>),
    Reject(Box<RejectResolution>),
    Unresolved(Box<UnresolvedResolution>),
}

impl From<ApproveResolution> for ApprovalResolution {
    fn from(value: ApproveResolution) -> Self {
        Self::Approve(Box::new(value))
    }
}

impl From<RejectResolution> for ApprovalResolution {
    fn from(value: RejectResolution) -> Self {
        Self::Reject(Box::new(value))
    }
}

impl From<UnresolvedResolution> for ApprovalResolution {
    fn from(value: UnresolvedResolution) -> Self {
        Self::Unresolved(Box::new(value))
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
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Approve(value) => value.encode(serializer, budget),
            Self::Reject(value) => value.encode(serializer, budget),
            Self::Unresolved(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(ApprovalResolution);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputHookResponseVerdict {
    Allow(Box<AllowVerdict>),
    Deny(Box<DenyVerdict>),
    Transform(Box<InputTransformVerdict>),
}

impl From<AllowVerdict> for InputHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::Allow(Box::new(value))
    }
}

impl From<DenyVerdict> for InputHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::Deny(Box::new(value))
    }
}

impl From<InputTransformVerdict> for InputHookResponseVerdict {
    fn from(value: InputTransformVerdict) -> Self {
        Self::Transform(Box::new(value))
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
                InputTransformVerdict::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Allow(value) => value.encode(serializer, budget),
            Self::Deny(value) => value.encode(serializer, budget),
            Self::Transform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(InputHookResponseVerdict);

/// Verdict choices for hooks that do not support transforms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NonTransformVerdict {
    Allow(Box<AllowVerdict>),
    Deny(Box<DenyVerdict>),
}

impl From<AllowVerdict> for NonTransformVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::Allow(Box::new(value))
    }
}

impl From<DenyVerdict> for NonTransformVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::Deny(Box::new(value))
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
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Allow(value) => value.encode(serializer, budget),
            Self::Deny(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(NonTransformVerdict);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OutputHookResponseVerdict {
    Allow(Box<AllowVerdict>),
    Deny(Box<DenyVerdict>),
    Transform(Box<OutputTransformVerdict>),
}

impl From<AllowVerdict> for OutputHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::Allow(Box::new(value))
    }
}

impl From<DenyVerdict> for OutputHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::Deny(Box::new(value))
    }
}

impl From<OutputTransformVerdict> for OutputHookResponseVerdict {
    fn from(value: OutputTransformVerdict) -> Self {
        Self::Transform(Box::new(value))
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
                OutputTransformVerdict::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Allow(value) => value.encode(serializer, budget),
            Self::Deny(value) => value.encode(serializer, budget),
            Self::Transform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(OutputHookResponseVerdict);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PostModelHookResponseVerdict {
    Allow(Box<AllowVerdict>),
    Deny(Box<DenyVerdict>),
    Transform(Box<PostModelTransformVerdict>),
}

impl From<AllowVerdict> for PostModelHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::Allow(Box::new(value))
    }
}

impl From<DenyVerdict> for PostModelHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::Deny(Box::new(value))
    }
}

impl From<PostModelTransformVerdict> for PostModelHookResponseVerdict {
    fn from(value: PostModelTransformVerdict) -> Self {
        Self::Transform(Box::new(value))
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
                PostModelTransformVerdict::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Allow(value) => value.encode(serializer, budget),
            Self::Deny(value) => value.encode(serializer, budget),
            Self::Transform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PostModelHookResponseVerdict);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PostToolHookResponseVerdict {
    Allow(Box<AllowVerdict>),
    Deny(Box<DenyVerdict>),
    Transform(Box<PostToolTransformVerdict>),
}

impl From<AllowVerdict> for PostToolHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::Allow(Box::new(value))
    }
}

impl From<DenyVerdict> for PostToolHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::Deny(Box::new(value))
    }
}

impl From<PostToolTransformVerdict> for PostToolHookResponseVerdict {
    fn from(value: PostToolTransformVerdict) -> Self {
        Self::Transform(Box::new(value))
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
                PostToolTransformVerdict::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Allow(value) => value.encode(serializer, budget),
            Self::Deny(value) => value.encode(serializer, budget),
            Self::Transform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PostToolHookResponseVerdict);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreModelHookResponseVerdict {
    Allow(Box<AllowVerdict>),
    Deny(Box<DenyVerdict>),
    Transform(Box<PreModelTransformVerdict>),
}

impl From<AllowVerdict> for PreModelHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::Allow(Box::new(value))
    }
}

impl From<DenyVerdict> for PreModelHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::Deny(Box::new(value))
    }
}

impl From<PreModelTransformVerdict> for PreModelHookResponseVerdict {
    fn from(value: PreModelTransformVerdict) -> Self {
        Self::Transform(Box::new(value))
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
                PreModelTransformVerdict::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Allow(value) => value.encode(serializer, budget),
            Self::Deny(value) => value.encode(serializer, budget),
            Self::Transform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PreModelHookResponseVerdict);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PreToolHookResponseVerdict {
    Allow(Box<AllowVerdict>),
    Deny(Box<DenyVerdict>),
    Transform(Box<PreToolTransformVerdict>),
}

impl From<AllowVerdict> for PreToolHookResponseVerdict {
    fn from(value: AllowVerdict) -> Self {
        Self::Allow(Box::new(value))
    }
}

impl From<DenyVerdict> for PreToolHookResponseVerdict {
    fn from(value: DenyVerdict) -> Self {
        Self::Deny(Box::new(value))
    }
}

impl From<PreToolTransformVerdict> for PreToolHookResponseVerdict {
    fn from(value: PreToolTransformVerdict) -> Self {
        Self::Transform(Box::new(value))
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
                PreToolTransformVerdict::from_object(object).map(Self::from)
            }
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Allow(value) => value.encode(serializer, budget),
            Self::Deny(value) => value.encode(serializer, budget),
            Self::Transform(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(PreToolHookResponseVerdict);

/// The declared surface (§13.1) in file form, by output posture.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Surface {
    Buffered(Box<BufferedSurface>),
    Unbuffered(Box<UnbufferedSurface>),
}

impl From<BufferedSurface> for Surface {
    fn from(value: BufferedSurface) -> Self {
        Self::Buffered(Box::new(value))
    }
}

impl From<UnbufferedSurface> for Surface {
    fn from(value: UnbufferedSurface) -> Self {
        Self::Unbuffered(Box::new(value))
    }
}

impl Wire for Surface {
    fn decode(raw: &RawValue) -> WireResult<Self> {
        let object = Object::parse(raw)?;
        match object.tag("buffered_output")? {
            Tag::Missing => BufferedSurface::from_object(object).map(Self::from),
            Tag::Boolean(true) => BufferedSurface::from_object(object).map(Self::from),
            Tag::Boolean(false) => UnbufferedSurface::from_object(object).map(Self::from),
            _ => Err(WireError("unknown contract tag")),
        }
    }

    fn encode<S: Serializer>(&self, serializer: S, budget: usize) -> Result<S::Ok, S::Error> {
        match self {
            Self::Buffered(value) => value.encode(serializer, budget),
            Self::Unbuffered(value) => value.encode(serializer, budget),
        }
    }
}

json_serde!(Surface);
