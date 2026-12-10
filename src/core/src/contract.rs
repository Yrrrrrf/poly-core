//! Frozen wire contract types shared by every face.
//!
//! Every type here derives `Wire` so its fields are validated against the
//! poly-core Type Lattice at compile time and exported to `ports.json` automatically.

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
