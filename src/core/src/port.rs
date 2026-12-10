//! Stateless `#[port]` functions and canonical JSON dispatch.

use poly_core_macros::port;
use serde_json::Value;

use crate::contract::{AddRequest, AddResponse, WireEnvelope};
use crate::diagnostic::CoreError;

/// Adds two 32-bit signed integers with checked overflow.
#[port]
pub fn add(req: AddRequest) -> Result<AddResponse, CoreError> {
    let sum = req.left.checked_add(req.right).ok_or(CoreError::Overflow {
        left: req.left,
        right: req.right,
    })?;
    Ok(AddResponse { sum })
}

/// Pure, stateless JSON dispatcher used by the subprocess floor (`polyc`)
/// and parity tests. No I/O, no state, no decisions left to wrappers.
pub fn dispatch_json(port: &str, input_json: &str) -> Result<Value, CoreError> {
    match port {
        "add" => {
            let req: AddRequest =
                serde_json::from_str(input_json).map_err(|err| CoreError::InvalidInput {
                    message: err.to_string(),
                })?;
            let resp = add(req)?;
            serde_json::to_value(resp).map_err(|err| CoreError::InvalidInput {
                message: err.to_string(),
            })
        }
        other => Err(CoreError::UnknownPort {
            name: other.to_owned(),
        }),
    }
}

/// Dispatches a JSON request and wraps the result in the canonical [`WireEnvelope`].
pub fn dispatch_envelope(port: &str, input_json: &str) -> WireEnvelope<Value> {
    match dispatch_json(port, input_json) {
        Ok(value) => WireEnvelope::Ok { value },
        Err(err) => WireEnvelope::Err {
            error: err.to_wire(),
        },
    }
}
