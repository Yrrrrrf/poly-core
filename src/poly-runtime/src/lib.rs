//! `poly-runtime` — the executable protocol, linked into the cargo crate's own binary.
//!
//! The executable belongs to the cargo crate (`polyc` for the example, `axion` for axion);
//! this crate gives it the protocol every exe-lane target speaks:
//!
//! * [`Registry`]: the port table `ports!` builds — dispatch + manifest export.
//! * [`WireEnvelope`] / [`WireError`]: the JSON reply on stdout.
//! * [`cli`] (feature `cli`): `call <port> [--input JSON] [--json]` and `ir`, either as a
//!   whole `main` ([`cli::run`]) or as a subcommand to embed in an existing CLI.
//!
//! Zero I/O outside [`cli`], no globals, and `miette` without `fancy` unless a binary asks.

#[cfg(feature = "cli")]
pub mod cli;
pub mod error;
pub mod registry;
pub mod wire;

pub use error::{RuntimeError, wire_error};
pub use registry::{PortEntry, PortMeta, Registry, WireSpec};
pub use wire::{WireEnvelope, WireError};

pub use poly_contract::Manifest;
