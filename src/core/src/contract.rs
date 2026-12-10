//! Frozen wire contract types shared by every face.
//!
//! Every type here derives `Wire` so its fields are validated against the
//! poly-core Type Lattice at compile time and exported to `ports.json` automatically.

use std::collections::HashMap;

use poly_core_macros::Wire;
use serde::{Deserialize, Serialize};

/// Input payload for the `add` port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(deny_unknown_fields)]
pub struct AddRequest {
    pub left: i32,
    pub right: i32,
}

/// Output payload for the `add` port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(deny_unknown_fields)]
pub struct AddResponse {
    pub sum: i32,
}

/// Nested metadata record exercising `String` and `bool` lattice fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(deny_unknown_fields)]
pub struct EchoMeta {
    pub label: String,
    pub enabled: bool,
}

/// Compound input payload exercising every core lattice category:
/// primitives, `Option<T>`, `Vec<T>`, `Vec<u8>`, `HashMap<String, V>`, and nested records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(deny_unknown_fields)]
pub struct EchoRequest {
    pub message: String,
    pub count: u32,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub bytes: Vec<u8>,
    pub scores: HashMap<String, i32>,
    pub meta: EchoMeta,
}

/// Compound output payload returned by the `echo` port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(deny_unknown_fields)]
pub struct EchoResponse {
    pub message: String,
    pub count: u32,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub bytes: Vec<u8>,
    pub scores: HashMap<String, i32>,
    pub meta: EchoMeta,
}

/// Deterministic error payload serialized across every JSON boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireError {
    pub code: String,
    pub message: String,
}

/// Canonical JSON envelope for subprocess / parity boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum WireEnvelope<T> {
    Ok { value: T },
    Err { error: WireError },
}
