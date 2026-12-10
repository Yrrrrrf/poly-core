//! `poly-core` — the per-language faces over [`polyglot_core`].
//!
//! Its root exports the Rust-native `prelude`. In-process faces (`wasm`, and later
//! `python` / `uniffi`) live under `face/` behind mutually exclusive Cargo features.

#[cfg(any(
    all(feature = "wasm", feature = "python"),
    all(feature = "wasm", feature = "uniffi"),
    all(feature = "python", feature = "uniffi"),
))]
compile_error!(
    "`poly-core` in-process faces (`wasm`, `python`, `uniffi`) are mutually exclusive; enable at most one face per build"
);

#[cfg(feature = "wasm")]
pub mod face {
    pub mod wasm;
}

pub mod prelude {
    pub use polyglot_core::*;
}

pub use prelude::*;
