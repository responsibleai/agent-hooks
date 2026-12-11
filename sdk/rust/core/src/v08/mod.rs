// Copyright (c) Microsoft. All rights reserved.

//! Generated and validated `agent-hooks/0.8` wire contracts, hook traits, and
//! point metadata.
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

mod generated;
mod wire;

pub use generated::*;
pub use wire::{
    check_raw_safe_integers, is_valid_rfc3339_datetime, parse_strict_safe_int, Json,
    PayloadTimestamp, WireError, MAX_JSON_DEPTH, MAX_SAFE_INTEGER,
};
