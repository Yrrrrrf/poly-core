//! Static IR description exported to `ports.json`.
//!
//! Emitted deterministically by `poly ir` (never from inside a proc-macro),
//! then consumed by `poly-core-codegen` to generate per-language faces and shims.

use serde::{Deserialize, Serialize};

/// Top-level IR manifest serialized to `ports.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrManifest {
    pub schema_version: u32,
    pub package: String,
    pub version: String,
    pub binary: String,
    pub types: Vec<TypeDef>,
    pub ports: Vec<PortDef>,
}

/// Named record type in the wire contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeDef {
    pub name: String,
    pub doc: String,
    pub fields: Vec<FieldDef>,
}

/// Field of a named record type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub ty: String,
}

/// Stateless port entry point exposed to every face.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortDef {
    pub name: String,
    pub doc: String,
    pub input: String,
    pub output: String,
    pub error: String,
}

/// Export the canonical IR manifest for all ports in `polyglot-core`.
pub fn export_ir() -> IrManifest {
    IrManifest {
        schema_version: 1,
        package: env!("CARGO_PKG_NAME").to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        binary: "polyc".to_owned(),
        types: vec![
            TypeDef {
                name: "AddRequest".to_owned(),
                doc: "Input payload for the `add` port.".to_owned(),
                fields: vec![
                    FieldDef {
                        name: "left".to_owned(),
                        ty: "i32".to_owned(),
                    },
                    FieldDef {
                        name: "right".to_owned(),
                        ty: "i32".to_owned(),
                    },
                ],
            },
            TypeDef {
                name: "AddResponse".to_owned(),
                doc: "Output payload for the `add` port.".to_owned(),
                fields: vec![FieldDef {
                    name: "sum".to_owned(),
                    ty: "i32".to_owned(),
                }],
            },
        ],
        ports: vec![PortDef {
            name: "add".to_owned(),
            doc: "Adds two 32-bit signed integers with checked overflow.".to_owned(),
            input: "AddRequest".to_owned(),
            output: "AddResponse".to_owned(),
            error: "CoreError".to_owned(),
        }],
    }
}
