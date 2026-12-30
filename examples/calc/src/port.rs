//! Stateless `#[port]` functions and the one registration table (`ports!`).

use poly_core::{port, ports};

use crate::contract::{AddRequest, AddResponse, EchoMeta, EchoRequest, EchoResponse};
use crate::diagnostic::CalcError;

/// Adds two 32-bit signed integers with checked overflow.
#[port]
pub fn add(req: AddRequest) -> Result<AddResponse, CalcError> {
    let sum = req.left.checked_add(req.right).ok_or(CalcError::Overflow {
        left: req.left,
        right: req.right,
    })?;
    Ok(AddResponse { sum })
}

/// Echoes a compound lattice payload verbatim to prove cross-language type parity.
#[port]
pub fn echo(req: EchoRequest) -> Result<EchoResponse, CalcError> {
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

ports! {
    types: [AddRequest, AddResponse, EchoMeta, EchoRequest, EchoResponse],
    ports: [add, echo],
}
