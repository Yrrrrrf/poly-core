//! Concrete diagnostic errors returned by `polyglot-core`.
//!
//! `core` depends on `miette` *without* the `fancy` feature and always returns
//! this concrete enum — never `miette::Report` — so callers can match exhaustively.

use miette::Diagnostic;
use thiserror::Error;

use crate::contract::WireError;

/// Concrete error enum for all `polyglot-core` ports.
#[derive(Debug, Clone, PartialEq, Eq, Error, Diagnostic)]
pub enum CoreError {
    #[error("integer overflow adding {left} and {right}")]
    #[diagnostic(
        code(poly_core::math::overflow),
        help("keep the sum within signed 32-bit integer bounds (i32::MIN..=i32::MAX)")
    )]
    Overflow { left: i32, right: i32 },

    #[error("invalid input: {message}")]
    #[diagnostic(code(poly_core::contract::invalid_input))]
    InvalidInput { message: String },

    #[error("unknown port `{name}`")]
    #[diagnostic(code(poly_core::port::unknown))]
    UnknownPort { name: String },
}

impl CoreError {
    /// Stable diagnostic code derived directly from `#[diagnostic(code(...))]`
    /// (single source of truth — zero duplicated string tables).
    pub fn code_string(&self) -> String {
        self.code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "poly_core::internal".to_owned())
    }

    /// Convert into the deterministic wire error shape.
    pub fn to_wire(&self) -> WireError {
        WireError {
            code: self.code_string(),
            message: self.to_string(),
        }
    }
}
