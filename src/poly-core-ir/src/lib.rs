//! Shared IR manifest and recursive [`LatticeType`] AST for `ports.json`.
//!
//! Single source of truth consumed by both `polyglot-core` (exporter) and
//! `poly-core-codegen` (emitters).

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

impl TypeDef {
    /// Build a [`TypeDef`] from the static spec emitted by `#[derive(Wire)]`.
    pub fn from_wire(
        spec: (
            &'static str,
            &'static str,
            &'static [(&'static str, &'static str)],
        ),
    ) -> Self {
        Self {
            name: spec.0.to_owned(),
            doc: spec.1.to_owned(),
            fields: spec
                .2
                .iter()
                .map(|(name, ty)| FieldDef {
                    name: (*name).to_owned(),
                    ty: (*ty).to_owned(),
                })
                .collect(),
        }
    }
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

impl PortDef {
    /// Build a [`PortDef`] from the static metadata emitted by `#[port]`.
    pub fn from_meta(
        meta: (
            &'static str,
            &'static str,
            &'static str,
            &'static str,
            &'static str,
        ),
    ) -> Self {
        Self {
            name: meta.0.to_owned(),
            doc: meta.1.to_owned(),
            input: meta.2.to_owned(),
            output: meta.3.to_owned(),
            error: meta.4.to_owned(),
        }
    }
}

/// Parsed Type Lattice AST — shared across every codegen target so compound
/// types (`Option<T>`, `Vec<T>`, `HashMap<String, V>`, `Vec<u8>`, nested records)
/// are parsed once instead of re-parsed in every language emitter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatticeType {
    Bool,
    I8,
    I16,
    I32,
    U8,
    U16,
    U32,
    F32,
    F64,
    String,
    Bytes,
    Option(Box<LatticeType>),
    Vec(Box<LatticeType>),
    Map(Box<LatticeType>),
    Named(String),
}

impl LatticeType {
    /// Parse a canonical IR type string (e.g. `i32`, `Vec<u8>`, `Option<Vec<String>>`, `HashMap<String, i32>`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        let s = raw.trim();
        match s {
            "bool" => Ok(Self::Bool),
            "i8" => Ok(Self::I8),
            "i16" => Ok(Self::I16),
            "i32" => Ok(Self::I32),
            "u8" => Ok(Self::U8),
            "u16" => Ok(Self::U16),
            "u32" => Ok(Self::U32),
            "f32" => Ok(Self::F32),
            "f64" => Ok(Self::F64),
            "String" => Ok(Self::String),
            "Vec<u8>" => Ok(Self::Bytes),
            _ => {
                if let Some(inner) = strip_generic(s, "Option") {
                    return Ok(Self::Option(Box::new(Self::parse(inner)?)));
                }
                if let Some(inner) = strip_generic(s, "Vec") {
                    return Ok(Self::Vec(Box::new(Self::parse(inner)?)));
                }
                if let Some(inner) = strip_generic(s, "HashMap") {
                    let (key, val) = inner
                        .split_once(',')
                        .ok_or_else(|| format!("invalid HashMap type `{s}`"))?;
                    if key.trim() != "String" {
                        return Err(format!("HashMap key must be String, got `{}`", key.trim()));
                    }
                    return Ok(Self::Map(Box::new(Self::parse(val)?)));
                }
                if s.is_empty() || s.contains(['<', '>', '&', '(', ')', '[', ']']) {
                    return Err(format!("unsupported lattice type `{s}`"));
                }
                Ok(Self::Named(s.to_owned()))
            }
        }
    }
}

fn strip_generic<'a>(s: &'a str, wrapper: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(wrapper)?.strip_prefix('<')?;
    rest.strip_suffix('>')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_primitives_and_compounds() {
        assert_eq!(LatticeType::parse("i32").unwrap(), LatticeType::I32);
        assert_eq!(LatticeType::parse("Vec<u8>").unwrap(), LatticeType::Bytes);
        assert_eq!(
            LatticeType::parse("Option<Vec<String>>").unwrap(),
            LatticeType::Option(Box::new(LatticeType::Vec(Box::new(LatticeType::String))))
        );
        assert_eq!(
            LatticeType::parse("HashMap<String, AddResponse>").unwrap(),
            LatticeType::Map(Box::new(LatticeType::Named("AddResponse".to_owned())))
        );
    }
}
