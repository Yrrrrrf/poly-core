//! The plugin contract every output language or face implements.
//!
//! A target lives in its own crate (`poly-lang-*`, `poly-face-*`), depends only on
//! `poly-contract`, and is registered in one place (`poly-cli`). Nothing else in the
//! workspace names a language, so adding one is adding a crate.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::lattice::LatticeType;
use crate::manifest::Manifest;
use crate::naming::{Name, Reserved};

/// How a target reaches the cargo crate's logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// Spawns the cargo crate's executable and speaks JSON over stdio.
    /// Output goes to `<dist>/<default_dir>` unless `[target.<id>] out` overrides it.
    Exe,
    /// Links the logic into the host process (WASM, PyO3, UniFFI). Generates Rust glue
    /// inside the cargo crate, so `[target.<id>] out` is required.
    InProcess,
}

/// One generated file, relative to the target's output directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenFile {
    pub path: String,
    pub content: String,
}

impl GenFile {
    pub fn new(path: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            content: content.into(),
        }
    }
}

/// Settings `poly.toml` passes to a target (`[target.<id>]`).
#[derive(Debug, Clone, Default)]
pub struct EmitCx {
    pub options: BTreeMap<String, String>,
}

impl EmitCx {
    pub fn option(&self, key: &str) -> Option<&str> {
        self.options.get(key).map(String::as_str)
    }
}

#[derive(Debug, Error)]
pub enum GenError {
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),

    #[error("unsupported lattice type `{ty}` in target `{target}`: {reason}")]
    UnsupportedType {
        target: &'static str,
        ty: String,
        reason: String,
    },

    #[error("target `{target}`: {message}")]
    Config {
        target: &'static str,
        message: String,
    },
}

/// How `poly parity` replays `vectors/` through a target's generated harness.
///
/// The command runs inside the target's output directory with `POLY_CORE_BIN` (the
/// cargo crate's executable) and `POLY_VECTORS_DIR` (holding `input/` and `expected/`)
/// set. It must exit 0 only if every vector matches.
#[derive(Debug, Clone, Copy)]
pub struct Parity {
    /// Candidate commands, tried in order; the first whose program is on `PATH` runs.
    pub runners: &'static [&'static [&'static str]],
    /// Extra environment for the runner.
    pub env: &'static [(&'static str, &'static str)],
}

/// An output language or in-process face.
pub trait Target: Send + Sync {
    /// Stable id used in `poly.toml` and on the command line (`"typescript"`).
    fn id(&self) -> &'static str;

    /// Other names accepted for [`Target::id`] (`["ts"]`).
    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }

    /// Human-readable name (`"TypeScript"`).
    fn label(&self) -> &'static str;

    fn lane(&self) -> Lane {
        Lane::Exe
    }

    /// Output folder under the dist root for [`Lane::Exe`] targets.
    fn default_dir(&self) -> &'static str {
        self.id()
    }

    /// How a lattice type is written in this target.
    fn type_name(&self, ty: &LatticeType) -> String;

    /// How a manifest name is spelled as an identifier here: casing plus keyword
    /// escaping. The JSON wire key stays the manifest name. Emitters must use this for
    /// every declaration and reference so [`crate::naming::check`] sees what they write.
    fn ident(&self, name: Name<'_>) -> String {
        name.raw().to_owned()
    }

    /// Top-level names the generated runtime already uses.
    fn reserved(&self) -> Reserved {
        Reserved::default()
    }

    /// Generate every file for `manifest`. Paths are relative to the output directory.
    fn emit(&self, manifest: &Manifest, cx: &EmitCx) -> Result<Vec<GenFile>, GenError>;

    /// How to replay parity vectors, if this target ships a harness.
    fn parity(&self) -> Option<Parity> {
        None
    }

    /// Whether `name` selects this target (id or alias, case-insensitive).
    fn answers_to(&self, name: &str) -> bool {
        self.id().eq_ignore_ascii_case(name)
            || self
                .aliases()
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(name))
    }
}
