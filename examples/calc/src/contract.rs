//! The wire types this crate serves.
//!
//! Every type derives `Wire`, so its fields are checked against the poly-core Type
//! Lattice at compile time and exported to `ports.json` by `ports!`.

use std::collections::HashMap;

use poly_core::Wire;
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
