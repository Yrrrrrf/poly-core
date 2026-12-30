//! The errors this crate's ports return.
//!
//! A concrete enum (never `miette::Report`) so callers match exhaustively. Each variant's
//! `#[diagnostic(code(...))]` is the wire `code` every target sees. Protocol failures
//! (unknown port, malformed input) belong to `poly_core::runtime::RuntimeError`.

use miette::Diagnostic;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error, Diagnostic)]
pub enum CalcError {
    #[error("integer overflow adding {left} and {right}")]
    #[diagnostic(
        code(poly_core::math::overflow),
        help("keep the sum within signed 32-bit integer bounds (i32::MIN..=i32::MAX)")
    )]
    Overflow { left: i32, right: i32 },
}
