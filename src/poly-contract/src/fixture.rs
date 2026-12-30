//! A compound manifest every target's tests share: nested records, `Option`, `Vec<u8>`,
//! `HashMap`, and a doc string full of comment terminators. Not public API.

use crate::manifest::{FieldDef, Manifest, PortDef, TypeDef};

fn field(name: &str, ty: &str) -> FieldDef {
    FieldDef {
        name: name.to_owned(),
        ty: ty.to_owned(),
    }
}

pub fn compound() -> Manifest {
    Manifest {
        schema_version: crate::SCHEMA_VERSION,
        package: "fixture".to_owned(),
        version: "0.0.0".to_owned(),
        binary: "polyc".to_owned(),
        types: vec![
            TypeDef {
                name: "Meta".to_owned(),
                doc: "Nested meta <tag> & */ \"\"\"".to_owned(),
                fields: vec![field("label", "String"), field("enabled", "bool")],
            },
            TypeDef {
                name: "EchoRequest".to_owned(),
                doc: "Compound request".to_owned(),
                fields: vec![
                    field("note", "Option<String>"),
                    field("bytes", "Vec<u8>"),
                    field("scores", "HashMap<String, i32>"),
                    field("meta", "Meta"),
                ],
            },
        ],
        ports: vec![PortDef {
            name: "echo".to_owned(),
            doc: "Echo compound payload.".to_owned(),
            input: "EchoRequest".to_owned(),
            output: "EchoRequest".to_owned(),
            error: "CoreError".to_owned(),
        }],
    }
}

/// Names that are keywords or runtime members somewhere: every target must escape them
/// in code and keep them as JSON keys.
pub fn keywords() -> Manifest {
    Manifest {
        schema_version: crate::SCHEMA_VERSION,
        package: "fixture".to_owned(),
        version: "0.0.0".to_owned(),
        binary: "polyc".to_owned(),
        types: vec![
            TypeDef {
                name: "Inner".to_owned(),
                doc: "Nested record".to_owned(),
                fields: vec![
                    field("is", "bool"),
                    field("default", "Vec<String>"),
                    field("inner", "i32"),
                ],
            },
            TypeDef {
                name: "Query".to_owned(),
                doc: "Keyword fields".to_owned(),
                fields: vec![
                    field("from", "String"),
                    field("type", "i32"),
                    field("object", "Option<Inner>"),
                    field("in", "HashMap<String, Inner>"),
                ],
            },
        ],
        ports: vec![
            PortDef {
                name: "delete".to_owned(),
                doc: "JS keyword port.".to_owned(),
                input: "Query".to_owned(),
                output: "Query".to_owned(),
                error: "CoreError".to_owned(),
            },
            PortDef {
                name: "return".to_owned(),
                doc: "Keyword in most targets.".to_owned(),
                input: "Query".to_owned(),
                output: "Inner".to_owned(),
                error: "CoreError".to_owned(),
            },
        ],
    }
}
