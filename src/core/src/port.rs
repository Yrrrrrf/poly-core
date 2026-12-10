//! Stateless `#[port]` functions and single-table port registry (`declare_ports!`).

use poly_core_ir::{IrManifest, PortDef, TypeDef};
use poly_core_macros::port;
use serde_json::Value;

use crate::contract::{AddRequest, AddResponse, EchoMeta, EchoRequest, EchoResponse, WireEnvelope};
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

/// Echoes a compound lattice payload verbatim to prove cross-language type parity.
#[port]
pub fn echo(req: EchoRequest) -> Result<EchoResponse, CoreError> {
    Ok(EchoResponse {
        message: req.message,
        count: req.count,
        note: req.note,
        tags: req.tags,
        bytes: req.bytes,
        scores: req.scores,
        meta: req.meta,
    })
}

/// Declares every wire type and port in ONE place, generating both
/// `dispatch_json` and `export_ir` without manual duplication.
macro_rules! declare_ports {
    (
        types: [ $($ty:ident),* $(,)? ],
        ports: [ $( $port_fn:ident => ($req_ty:ident, $meta_const:ident) ),* $(,)? ]
    ) => {
        /// Pure, stateless JSON dispatcher used by the subprocess floor (`polyc`)
        /// and parity tests. No I/O, no state, no decisions left to wrappers.
        pub fn dispatch_json(port: &str, input_json: &str) -> Result<Value, CoreError> {
            match port {
                $(
                    stringify!($port_fn) => {
                        let req: $req_ty =
                            serde_json::from_str(input_json).map_err(|err| CoreError::InvalidInput {
                                message: err.to_string(),
                            })?;
                        let resp = $port_fn(req)?;
                        serde_json::to_value(resp).map_err(|err| CoreError::InvalidInput {
                            message: err.to_string(),
                        })
                    }
                )*
                other => Err(CoreError::UnknownPort {
                    name: other.to_owned(),
                }),
            }
        }

        /// Export the canonical IR manifest for all registered types and ports.
        /// `binary` is supplied by the CLI layer (`poly ir`), keeping `core` decoupled from CLI names.
        pub fn export_ir(binary: &str) -> IrManifest {
            IrManifest {
                schema_version: 1,
                package: env!("CARGO_PKG_NAME").to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                binary: binary.to_owned(),
                types: vec![
                    $( TypeDef::from_wire($ty::wire_spec()), )*
                ],
                ports: vec![
                    $( PortDef::from_meta($meta_const), )*
                ],
            }
        }
    };
}

declare_ports! {
    types: [AddRequest, AddResponse, EchoMeta, EchoRequest, EchoResponse],
    ports: [
        add => (AddRequest, __POLY_PORT_ADD),
        echo => (EchoRequest, __POLY_PORT_ECHO),
    ]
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
