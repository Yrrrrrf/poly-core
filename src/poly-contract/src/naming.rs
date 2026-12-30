//! How manifest names become identifiers in each target, and the check that they never clash.
//!
//! A manifest name is always the JSON wire key. A target may *spell* it differently in
//! code (casing, keyword escaping such as `from_`, `` `object` ``, `r#type`), but must keep
//! the wire key, so escaping never changes what crosses the boundary.
//!
//! [`check`] runs before a target emits anything and turns every clash into a clear
//! [`GenError`] instead of generated code that fails to compile, or worse, compiles and
//! silently shadows the runtime.

use std::collections::HashMap;

use crate::manifest::Manifest;
use crate::target::{GenError, Target};

/// A manifest name, with where it lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name<'a> {
    /// A `#[derive(Wire)]` record.
    Type(&'a str),
    /// A field of record `owner`.
    Field { owner: &'a str, field: &'a str },
    /// A `#[port]` function.
    Port(&'a str),
}

impl<'a> Name<'a> {
    /// The manifest (wire) spelling.
    pub fn raw(self) -> &'a str {
        match self {
            Self::Type(name) | Self::Port(name) => name,
            Self::Field { field, .. } => field,
        }
    }
}

/// Top-level names a target's generated runtime already uses.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reserved {
    /// Names a record may not take (after [`Target::ident`]).
    pub types: &'static [&'static str],
    /// Names a port function may not take (after [`Target::ident`]).
    pub ports: &'static [&'static str],
    /// Whether records and port functions share one namespace (Go, Python), so a record
    /// and a port must not render to the same identifier.
    pub shared_namespace: bool,
}

/// Append `_` while `name` is in `words` (Python / Rust-style keyword escaping).
pub fn suffix_escape(name: &str, words: &[&str]) -> String {
    let mut out = name.to_owned();
    while words.contains(&out.as_str()) {
        out.push('_');
    }
    out
}

/// Check every identifier `target` would generate for `manifest`.
pub fn check(target: &dyn Target, manifest: &Manifest) -> Result<(), GenError> {
    let id = target.id();
    let label = target.label();
    let reserved = target.reserved();
    let fail = |message: String| {
        Err(GenError::Config {
            target: id,
            message,
        })
    };

    let mut types: HashMap<String, &str> = HashMap::new();
    for ty in &manifest.types {
        let rendered = target.ident(Name::Type(&ty.name));
        if reserved.types.contains(&rendered.as_str()) {
            return fail(format!(
                "type `{}` becomes `{rendered}` in {label}, a name its generated runtime already uses; rename the type",
                ty.name
            ));
        }
        if let Some(other) = types.insert(rendered.clone(), &ty.name) {
            return fail(format!(
                "types `{other}` and `{}` both become `{rendered}` in {label}",
                ty.name
            ));
        }

        let mut fields: HashMap<String, &str> = HashMap::new();
        for field in &ty.fields {
            let rendered = target.ident(Name::Field {
                owner: &ty.name,
                field: &field.name,
            });
            if let Some(other) = fields.insert(rendered.clone(), &field.name) {
                return fail(format!(
                    "fields `{}.{other}` and `{}.{}` both become `{rendered}` in {label}",
                    ty.name, ty.name, field.name
                ));
            }
        }
    }

    let mut ports: HashMap<String, &str> = HashMap::new();
    for port in &manifest.ports {
        let rendered = target.ident(Name::Port(&port.name));
        if reserved.ports.contains(&rendered.as_str()) {
            return fail(format!(
                "port `{}` becomes `{rendered}` in {label}, a name its generated runtime already uses; rename the port",
                port.name
            ));
        }
        if reserved.shared_namespace
            && let Some(ty) = types.get(&rendered)
        {
            return fail(format!(
                "port `{}` and type `{ty}` both become `{rendered}` in {label}, where they share one namespace",
                port.name
            ));
        }
        if let Some(other) = ports.insert(rendered.clone(), &port.name) {
            return fail(format!(
                "ports `{other}` and `{}` both become `{rendered}` in {label}",
                port.name
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::to_pascal;
    use crate::fixture::compound;
    use crate::{EmitCx, GenFile, LatticeType, Manifest};

    /// A Go-like target: PascalCase everything, one namespace, a reserved runtime name.
    struct Pascal;

    impl Target for Pascal {
        fn id(&self) -> &'static str {
            "pascal"
        }
        fn label(&self) -> &'static str {
            "Pascal"
        }
        fn type_name(&self, _ty: &LatticeType) -> String {
            String::new()
        }
        fn ident(&self, name: Name<'_>) -> String {
            to_pascal(name.raw())
        }
        fn reserved(&self) -> Reserved {
            Reserved {
                types: &["Runtime"],
                ports: &["Runtime"],
                shared_namespace: true,
            }
        }
        fn emit(&self, _: &Manifest, _: &EmitCx) -> Result<Vec<GenFile>, GenError> {
            Ok(Vec::new())
        }
    }

    fn err(manifest: &Manifest) -> String {
        check(&Pascal, manifest).unwrap_err().to_string()
    }

    #[test]
    fn accepts_distinct_names() {
        check(&Pascal, &compound()).unwrap();
    }

    #[test]
    fn rejects_reserved_and_colliding_names() {
        let mut m = compound();
        m.types[0].name = "Runtime".to_owned();
        assert!(err(&m).contains("already uses"), "{}", err(&m));

        let mut m = compound();
        m.types[1].fields[0].name = "meta_".to_owned();
        m.types[1].fields[3].name = "meta".to_owned();
        assert!(err(&m).contains("both become `Meta`"), "{}", err(&m));

        let mut m = compound();
        m.ports[0].name = "meta".to_owned();
        assert!(err(&m).contains("share one namespace"), "{}", err(&m));

        let mut m = compound();
        let mut twin = m.ports[0].clone();
        twin.name = "echo_".to_owned();
        m.ports.push(twin);
        assert!(err(&m).contains("ports `echo` and `echo_`"), "{}", err(&m));
    }

    #[test]
    fn suffix_escape_never_lands_on_a_keyword() {
        assert_eq!(suffix_escape("from", &["from"]), "from_");
        assert_eq!(suffix_escape("x", &["x", "x_"]), "x__");
        assert_eq!(suffix_escape("ok", &["from"]), "ok");
    }
}
