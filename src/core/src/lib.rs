//! `polyglot-core` — pure, stateless domain logic and frozen wire contract.
//!
//! No I/O, no FFI types, no globals, no `miette/fancy`. Every face in
//! `poly-core` and `poly-cli` wraps this crate without adding decisions.

pub mod contract;
pub mod diagnostic;
pub mod ir;
pub mod port;

pub use contract::{
    AddRequest, AddResponse, EchoMeta, EchoRequest, EchoResponse, WireEnvelope, WireError,
};
pub use diagnostic::CoreError;
pub use ir::{FieldDef, IrManifest, LatticeType, PortDef, TypeDef, export_ir};
pub use port::{add, dispatch_envelope, dispatch_json, echo};

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn add_happy_path() {
        let res = add(AddRequest { left: 2, right: 2 }).unwrap();
        assert_eq!(res, AddResponse { sum: 4 });
    }

    #[test]
    fn add_overflow_returns_diagnostic() {
        let err = add(AddRequest {
            left: i32::MAX,
            right: 1,
        })
        .unwrap_err();
        assert_eq!(err.code_string(), "poly_core::math::overflow");
    }

    #[test]
    fn dispatch_unknown_port() {
        let err = dispatch_json("nope", "{}").unwrap_err();
        assert_eq!(err.code_string(), "poly_core::port::unknown");
    }
}
