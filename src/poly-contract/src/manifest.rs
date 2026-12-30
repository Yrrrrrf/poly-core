//! The manifest (`ports.json`): every wire type and port a cargo crate exposes.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::lattice::{LatticeType, is_valid_ident};

/// Top-level manifest serialized to `ports.json`.
///
/// `binary` is the executable every exe-lane target spawns: the cargo crate owns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub package: String,
    pub version: String,
    pub binary: String,
    pub types: Vec<TypeDef>,
    pub ports: Vec<PortDef>,
}

impl Manifest {
    /// Validate IR invariants before codegen runs:
    /// - supported `schema_version` (`1`)
    /// - unique type and port names
    /// - every field type parses cleanly in the Type Lattice
    /// - every `Named(T)` field and port `input`/`output` resolves to a declared type
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != crate::SCHEMA_VERSION {
            return Err(format!(
                "unsupported manifest schema_version {} (expected {})",
                self.schema_version,
                crate::SCHEMA_VERSION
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
                    "dangling type reference `{name}` at `{location}`: not a `#[derive(Wire)]` type listed in `ports!` (type aliases are invisible to the macros; use the underlying type)"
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

#[cfg(test)]
mod tests {
    use crate::fixture::compound;

    #[test]
    fn accepts_the_compound_fixture() {
        compound().validate().unwrap();
    }

    type Breaker = fn(&mut super::Manifest);

    #[test]
    fn rejects_broken_manifests() {
        let cases: [(&str, Breaker); 6] = [
            ("schema", |m| m.schema_version = 99),
            ("binary", |m| m.binary = " ".to_owned()),
            ("dangling field", |m| {
                m.types[1].fields[3].ty = "Nope".to_owned()
            }),
            ("dangling port", |m| m.ports[0].output = "Nope".to_owned()),
            ("duplicate type", |m| {
                let dup = m.types[0].clone();
                m.types.push(dup);
            }),
            ("banned type", |m| {
                m.types[0].fields[0].ty = "u64".to_owned()
            }),
        ];
        for (label, break_it) in cases {
            let mut m = compound();
            break_it(&mut m);
            assert!(m.validate().is_err(), "{label} must be rejected");
        }
    }
}
