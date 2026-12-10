//! Shared IR manifest and recursive [`LatticeType`] AST for `ports.json`.
//!
//! Single source of truth consumed by both `polyglot-core` (exporter) and
//! `poly-core-codegen` (emitters).

use std::collections::HashSet;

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

impl IrManifest {
    /// Validate IR invariants before codegen runs:
    /// - supported `schema_version` (`1`)
    /// - unique type and port names
    /// - every field type parses cleanly in the Type Lattice
    /// - every `Named(T)` field and port `input`/`output` resolves to a declared type
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err(format!(
                "unsupported IR schema_version {} (expected 1)",
                self.schema_version
            ));
        }

        if self.binary.trim().is_empty() {
            return Err("IR `binary` name cannot be empty".to_owned());
        }

        let mut type_names = HashSet::new();
        for ty in &self.types {
            if !is_valid_ident(&ty.name) {
                return Err(format!("invalid type identifier `{}` in IR", ty.name));
            }
            if ty.fields.is_empty() {
                return Err(format!(
                    "type `{}` has 0 fields (empty records are not portable to Kotlin data classes)",
                    ty.name
                ));
            }
            if !type_names.insert(ty.name.as_str()) {
                return Err(format!("duplicate type `{}` in IR", ty.name));
            }
            let mut field_names = HashSet::new();
            for field in &ty.fields {
                if !is_valid_ident(&field.name) {
                    return Err(format!(
                        "invalid field identifier `{}.{}` in IR",
                        ty.name, field.name
                    ));
                }
                if !field_names.insert(field.name.as_str()) {
                    return Err(format!(
                        "duplicate field `{}.{}` in IR",
                        ty.name, field.name
                    ));
                }
            }
        }

        for ty in &self.types {
            for field in &ty.fields {
                let parsed = LatticeType::parse(&field.ty).map_err(|err| {
                    format!("invalid type on `{}.{}`: {err}", ty.name, field.name)
                })?;
                validate_named_refs(&parsed, &type_names, &format!("{}.{}", ty.name, field.name))?;
            }
        }

        let mut port_names = HashSet::new();
        for port in &self.ports {
            if !is_valid_ident(&port.name) {
                return Err(format!("invalid port identifier `{}` in IR", port.name));
            }
            if !is_valid_ident(&port.error) {
                return Err(format!(
                    "invalid error identifier `{}` on port `{}`",
                    port.error, port.name
                ));
            }
            if !port_names.insert(port.name.as_str()) {
                return Err(format!("duplicate port `{}` in IR", port.name));
            }
            if !type_names.contains(port.input.as_str()) {
                return Err(format!(
                    "port `{}` references unknown input type `{}`",
                    port.name, port.input
                ));
            }
            if !type_names.contains(port.output.as_str()) {
                return Err(format!(
                    "port `{}` references unknown output type `{}`",
                    port.name, port.output
                ));
            }
        }

        Ok(())
    }
}

fn validate_named_refs(
    ty: &LatticeType,
    known: &HashSet<&str>,
    location: &str,
) -> Result<(), String> {
    match ty {
        LatticeType::Option(inner) | LatticeType::Vec(inner) | LatticeType::Map(inner) => {
            validate_named_refs(inner, known, location)
        }
        LatticeType::Named(name) => {
            if !known.contains(name.as_str()) {
                return Err(format!(
                    "dangling type reference `{name}` at `{location}` (not declared in IR types)"
                ));
            }
            Ok(())
        }
        _ => Ok(()),
    }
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

const BANNED_IDENTS: &[&str] = &[
    "u64",
    "i64",
    "u128",
    "i128",
    "usize",
    "isize",
    "char",
    "PathBuf",
    "OsString",
    "HashSet",
    "BTreeSet",
    "BTreeMap",
    "SystemTime",
    "Duration",
    "Arc",
    "Rc",
    "Mutex",
    "RwLock",
    "Box",
    "Result",
    "Option",
    "Vec",
    "HashMap",
];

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
            _ => {
                if let Some(inner) = strip_balanced_generic(s, "Option")? {
                    let parsed = Self::parse(inner)?;
                    if matches!(parsed, Self::Option(_)) {
                        return Err(format!(
                            "nested `Option<Option<...>>` in `{s}` is banned (collapses to null in JSON and fails Kotlin/C# compilation)"
                        ));
                    }
                    return Ok(Self::Option(Box::new(parsed)));
                }
                if let Some(inner) = strip_balanced_generic(s, "Vec")? {
                    let elem = Self::parse(inner)?;
                    return if elem == Self::U8 {
                        Ok(Self::Bytes)
                    } else {
                        Ok(Self::Vec(Box::new(elem)))
                    };
                }
                if let Some(inner) = strip_balanced_generic(s, "HashMap")? {
                    let (key, val) = split_top_level_comma(inner)
                        .ok_or_else(|| format!("invalid HashMap type `{s}`"))?;
                    if key.trim() != "String" {
                        return Err(format!("HashMap key must be String, got `{}`", key.trim()));
                    }
                    return Ok(Self::Map(Box::new(Self::parse(val)?)));
                }
                if BANNED_IDENTS.contains(&s) {
                    return Err(format!("`{s}` is banned by the poly-core Type Lattice"));
                }
                if !is_valid_ident(s) {
                    return Err(format!("unsupported lattice type `{s}`"));
                }
                Ok(Self::Named(s.to_owned()))
            }
        }
    }
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn strip_balanced_generic<'a>(s: &'a str, wrapper: &str) -> Result<Option<&'a str>, String> {
    let Some(rest) = s.strip_prefix(wrapper) else {
        return Ok(None);
    };
    let rest = rest.trim_start();
    let Some(after_open) = rest.strip_prefix('<') else {
        return Ok(None);
    };
    let mut depth = 1usize;
    for (idx, ch) in after_open.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    if after_open[idx + 1..].trim().is_empty() {
                        return Ok(Some(&after_open[..idx]));
                    }
                    return Err(format!("trailing tokens after `{wrapper}<...>` in `{s}`"));
                }
            }
            _ => {}
        }
    }
    Err(format!("unclosed `<` in `{s}`"))
}

fn split_top_level_comma(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => return Some((&s[..idx], &s[idx + 1..])),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_primitives_and_compounds() {
        assert_eq!(LatticeType::parse("i32").unwrap(), LatticeType::I32);
        assert_eq!(LatticeType::parse("Vec<u8>").unwrap(), LatticeType::Bytes);
        assert_eq!(LatticeType::parse("Vec< u8 >").unwrap(), LatticeType::Bytes);
        assert_eq!(
            LatticeType::parse("Option<Vec<String>>").unwrap(),
            LatticeType::Option(Box::new(LatticeType::Vec(Box::new(LatticeType::String))))
        );
        assert_eq!(
            LatticeType::parse("HashMap<String, Option<Vec<i32>>>").unwrap(),
            LatticeType::Map(Box::new(LatticeType::Option(Box::new(LatticeType::Vec(
                Box::new(LatticeType::I32)
            )))))
        );
    }

    #[test]
    fn rejects_banned_and_malformed_types() {
        assert!(LatticeType::parse("u64").is_err());
        assert!(LatticeType::parse("Option<Option<i32>>").is_err());
        assert!(LatticeType::parse("HashMap<i32, String>").is_err());
        assert!(LatticeType::parse("std::string::String").is_err());
        assert!(LatticeType::parse("Vec<i32").is_err());
    }
}
