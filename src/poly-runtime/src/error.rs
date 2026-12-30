//! Errors the protocol itself raises, and the one conversion every error takes to the wire.

use miette::Diagnostic;
use thiserror::Error;

use crate::wire::WireError;

/// Code used when an error carries no `#[diagnostic(code(...))]`.
pub const INTERNAL_CODE: &str = "poly_core::internal";

/// Failures that happen before or after a port runs (never inside one).
#[derive(Debug, Clone, PartialEq, Eq, Error, Diagnostic)]
pub enum RuntimeError {
    #[error("invalid input: {message}")]
    #[diagnostic(code(poly_core::contract::invalid_input))]
    InvalidInput { message: String },

    #[error("unknown port `{name}`")]
    #[diagnostic(code(poly_core::port::unknown))]
    UnknownPort { name: String },
}

impl RuntimeError {
    pub fn to_wire(&self) -> WireError {
        wire_error(self)
    }
}

/// Convert any diagnostic into the wire shape: its `code` (single source of truth, no
/// string tables) and its `Display` message.
pub fn wire_error<E: Diagnostic + ?Sized>(err: &E) -> WireError {
    WireError {
        code: err
            .code()
            .map(|code| code.to_string())
            .unwrap_or_else(|| INTERNAL_CODE.to_owned()),
        message: err.to_string(),
    }
}
