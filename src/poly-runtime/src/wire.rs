//! The JSON reply every exe-lane target parses.

use serde::{Deserialize, Serialize};

/// Deterministic error payload serialized across every JSON boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireError {
    pub code: String,
    pub message: String,
}

/// Canonical envelope: `{"status":"ok","value":...}` or `{"status":"err","error":{...}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum WireEnvelope<T> {
    Ok { value: T },
    Err { error: WireError },
}

impl<T> WireEnvelope<T> {
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok { .. })
    }
}
