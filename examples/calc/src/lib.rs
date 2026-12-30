//! `poly-example-calc` — a cargo crate built on `poly-core`.
//!
//! Pure, stateless logic (no I/O, no FFI types, no globals). Its executable
//! (`src/bin/polyc.rs`) serves it to every exe-lane target; `poly gen` writes the
//! in-process WASM face into `src/face/wasm.rs`.

pub mod contract;
pub mod diagnostic;
pub mod port;

#[cfg(feature = "wasm")]
pub mod face {
    pub mod wasm;
}

pub use contract::{AddRequest, AddResponse, EchoMeta, EchoRequest, EchoResponse};
pub use diagnostic::CalcError;
pub use port::{add, echo, registry};

#[cfg(test)]
mod tests {
    use poly_core::runtime::WireEnvelope;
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
        assert_eq!(
            poly_core::runtime::wire_error(&err).code,
            "poly_core::math::overflow"
        );
    }

    #[test]
    fn dispatch_unknown_port() {
        let WireEnvelope::Err { error } = registry().call_envelope("nope", "{}") else {
            panic!("unknown port must fail");
        };
        assert_eq!(error.code, "poly_core::port::unknown");
    }

    #[test]
    fn manifest_lists_every_type_and_port() {
        let manifest = registry().manifest("polyc");
        manifest.validate().unwrap();
        assert_eq!(manifest.package, "poly-example-calc");
        assert_eq!(manifest.types.len(), 5);
        assert_eq!(
            manifest
                .ports
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            ["add", "echo"]
        );
    }
}
