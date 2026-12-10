//! Deserialized representation of `ports.json` (the poly-core IR).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrManifest {
    pub schema_version: u32,
    pub package: String,
    pub version: String,
    pub binary: String,
    pub types: Vec<TypeDef>,
    pub ports: Vec<PortDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeDef {
    pub name: String,
    pub doc: String,
    pub fields: Vec<FieldDef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub ty: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortDef {
    pub name: String,
    pub doc: String,
    pub input: String,
    pub output: String,
    pub error: String,
}
