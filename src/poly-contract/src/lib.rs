//! `poly-contract` — the contract between a cargo crate and every target.
//!
//! * [`Manifest`] (`ports.json`): the wire types and ports a cargo crate exposes.
//! * [`LatticeType`]: the parsed Type Lattice every target maps from.
//! * [`Target`]: the plugin trait each language or face crate implements.
//!
//! Depends on nothing but `serde` and `thiserror`, so targets and tools share one
//! contract without linking the runtime.

pub mod emit;
#[doc(hidden)]
pub mod fixture;
pub mod lattice;
pub mod manifest;
pub mod naming;
pub mod target;

pub use lattice::LatticeType;
pub use manifest::{FieldDef, Manifest, PortDef, TypeDef};
pub use naming::{Name, Reserved};
pub use target::{EmitCx, GenError, GenFile, Lane, Parity, Target};

/// The manifest schema this crate reads and writes.
pub const SCHEMA_VERSION: u32 = 1;
