//! Core `Generator` trait and output artifact types.

use poly_core_ir::IrManifest;
use thiserror::Error;

/// A single generated file relative to the workspace root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Error)]
pub enum CodegenError {
    #[error("invalid IR manifest: {0}")]
    InvalidIr(String),

    #[error("unsupported lattice type `{ty}` in target `{target}`: {reason}")]
    UnsupportedType {
        target: &'static str,
        ty: String,
        reason: String,
    },
}

/// Every target language / lane implements this trait over [`IrManifest`].
pub trait Generator {
    fn name(&self) -> &'static str;
    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError>;
}
