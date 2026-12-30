//! `poly-core` — the one dependency a cargo crate needs.
//!
//! ```ignore
//! use poly_core::prelude::*;
//!
//! #[derive(Serialize, Deserialize, Wire)]
//! pub struct AddRequest { pub left: i32, pub right: i32 }
//! // ...
//! #[port]
//! pub fn add(req: AddRequest) -> Result<AddResponse, MyError> { /* ... */ }
//!
//! poly_core::ports! { types: [AddRequest, AddResponse], ports: [add] }
//!
//! // src/bin/<exe>.rs
//! fn main() -> std::process::ExitCode {
//!     poly_core::runtime::cli::run(&my_crate::registry(), env!("CARGO_BIN_NAME"))
//! }
//! ```
//!
//! In-process faces (`wasm`, later `python` / `uniffi`) are generated into the cargo crate
//! by `poly gen` and are mutually exclusive per build.

#[cfg(any(
    all(feature = "wasm", feature = "python"),
    all(feature = "wasm", feature = "uniffi"),
    all(feature = "python", feature = "uniffi"),
))]
compile_error!(
    "`poly-core` in-process faces (`wasm`, `python`, `uniffi`) are mutually exclusive; enable at most one face per build"
);

pub use poly_contract as contract;
pub use poly_macros::{Wire, port, ports};
pub use poly_runtime as runtime;

/// What a cargo crate writes against.
pub mod prelude {
    pub use poly_macros::{Wire, port, ports};
    pub use poly_runtime::{Registry, RuntimeError, WireEnvelope, WireError, wire_error};
}

/// Paths `ports!` expands to. Not public API.
#[doc(hidden)]
pub mod __private {
    pub use poly_runtime::{PortEntry, Registry};
}
