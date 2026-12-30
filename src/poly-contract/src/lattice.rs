//! The Type Lattice: the one definition of which types may cross a poly-core boundary.
//!
//! Both sides read it: `#[derive(Wire)]` / `#[port]` check Rust types at compile time
//! (lowering each `syn::Type` to the canonical string and calling [`LatticeType::parse`]),
//! and `Manifest::validate` checks `ports.json`. Rules and messages live only here.

/// Parsed Type Lattice AST, shared by every target so compound types are parsed once.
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

/// Scalar types allowed as-is.
pub const PRIMITIVES: &[&str] = &[
    "bool", "i8", "i16", "i32", "u8", "u16", "u32", "f32", "f64", "String",
];

/// Generic containers the lattice understands.
pub const CONTAINERS: &[&str] = &["Option", "Vec", "HashMap"];

/// Banned type names, each with why it cannot cross every boundary and what to use instead.
const BANNED: &[(&[&str], &str)] = &[
    (
        &["u64", "i64", "u128", "i128"],
        "is banned by the poly-core Type Lattice: JS numbers are f64 and silently lose precision past 2^53 on JSON round-trip; use `i32`/`u32` or `String`",
    ),
    (
        &["usize", "isize"],
        "is banned by the poly-core Type Lattice: pointer-width integers differ between 32-bit WASM and 64-bit native targets; use `u32`/`i32`",
    ),
    (
        &["char"],
        "is banned by the poly-core Type Lattice (UTF-8 vs UTF-16 divergence across JS/C#/Kotlin); use `String`",
    ),
    (
        &["PathBuf", "OsString"],
        "is banned by the poly-core Type Lattice (OS-specific non-UTF-8 paths cannot cross JSON/WASM); use `String`",
    ),
    (
        &["HashSet", "BTreeSet"],
        "is banned by the poly-core Type Lattice (no portable UDL/JSON set spelling); use `Vec<T>`",
    ),
    (
        &["BTreeMap"],
        "is banned by the poly-core Type Lattice; use `HashMap<String, V>`",
    ),
    (
        &["SystemTime", "Duration"],
        "is banned by the poly-core Type Lattice (unsupported in wasm-bindgen/JSON); use an ISO-8601 `String` or `i32` duration",
    ),
    (
        &["Arc", "Rc", "Mutex", "RwLock", "Box"],
        "is banned by the poly-core Type Lattice: handles and smart pointers break statelessness and subprocess lane equivalence",
    ),
];

/// Why `name` may never appear in a wire type, if it is banned.
pub fn banned_reason(name: &str) -> Option<String> {
    if name == "Result" {
        return Some(
            "`Result<T, E>` is only allowed as a `#[port]` return type, not inside a `#[derive(Wire)]` record field"
                .to_owned(),
        );
    }
    BANNED
        .iter()
        .find(|(names, _)| names.contains(&name))
        .map(|(_, reason)| format!("`{name}` {reason}"))
}

impl LatticeType {
    /// Parse a canonical type string (`i32`, `Vec<u8>`, `Option<Vec<String>>`,
    /// `HashMap<String, i32>`, `MyRecord`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        let s = raw.trim();
        let (name, args) = split_generic(s)?;

        if let Some(reason) = banned_reason(name) {
            return Err(reason);
        }

        match (name, args.as_deref()) {
            ("bool", None) => Ok(Self::Bool),
            ("i8", None) => Ok(Self::I8),
            ("i16", None) => Ok(Self::I16),
            ("i32", None) => Ok(Self::I32),
            ("u8", None) => Ok(Self::U8),
            ("u16", None) => Ok(Self::U16),
            ("u32", None) => Ok(Self::U32),
            ("f32", None) => Ok(Self::F32),
            ("f64", None) => Ok(Self::F64),
            ("String", None) => Ok(Self::String),
            (prim, Some(_)) if PRIMITIVES.contains(&prim) => {
                Err(format!("primitive `{prim}` cannot take generic arguments"))
            }
            ("Option", Some([inner])) => {
                let parsed = Self::parse(inner)?;
                if matches!(parsed, Self::Option(_)) {
                    return Err(
                        "nested `Option<Option<T>>` is banned by the poly-core Type Lattice (collapses to `null` in JSON and fails Kotlin/C# compilation)"
                            .to_owned(),
                    );
                }
                Ok(Self::Option(Box::new(parsed)))
            }
            ("Vec", Some([inner])) => match Self::parse(inner)? {
                Self::U8 => Ok(Self::Bytes),
                elem => Ok(Self::Vec(Box::new(elem))),
            },
            ("HashMap", Some([key, value])) => {
                if key.trim() != "String" {
                    return Err(
                        "`HashMap` keys in the poly-core Type Lattice must be `String` (JSON object keys are strings)"
                            .to_owned(),
                    );
                }
                Ok(Self::Map(Box::new(Self::parse(value)?)))
            }
            ("Option" | "Vec", _) => Err(format!("`{name}` requires exactly one type argument")),
            ("HashMap", _) => Err("`HashMap` requires `<String, V>` type arguments".to_owned()),
            (_, Some(_)) => Err(format!(
                "generic type `{name}<...>` is outside the poly-core Type Lattice; use a concrete named record"
            )),
            (_, None) if is_valid_ident(name) => Ok(Self::Named(name.to_owned())),
            (_, None) => Err(format!("unsupported lattice type `{s}`")),
        }
    }
}

pub(crate) fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Split `Name<A, B<C>>` into `("Name", Some(["A", "B<C>"]))`, or `Name` into `("Name", None)`.
fn split_generic(s: &str) -> Result<(&str, Option<Vec<&str>>), String> {
    let Some(open) = s.find('<') else {
        if s.contains('>') {
            return Err(format!("unbalanced `>` in `{s}`"));
        }
        return Ok((s, None));
    };
    let name = s[..open].trim();
    let body = &s[open + 1..];
    let mut depth = 1usize;
    let mut args = Vec::new();
    let mut start = 0;
    for (idx, ch) in body.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    if !body[idx + 1..].trim().is_empty() {
                        return Err(format!("trailing tokens after `{name}<...>` in `{s}`"));
                    }
                    args.push(body[start..idx].trim());
                    if args.iter().any(|arg| arg.is_empty()) {
                        return Err(format!("empty type argument in `{s}`"));
                    }
                    return Ok((name, Some(args)));
                }
            }
            ',' if depth == 1 => {
                args.push(body[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    Err(format!("unclosed `<` in `{s}`"))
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
        assert_eq!(
            LatticeType::parse("Vec<HashMap<String, Meta>>").unwrap(),
            LatticeType::Vec(Box::new(LatticeType::Map(Box::new(LatticeType::Named(
                "Meta".to_owned()
            )))))
        );
    }

    #[test]
    fn rejects_banned_and_malformed_types() {
        for bad in [
            "u64",
            "Option<Option<i32>>",
            "HashMap<i32, String>",
            "std::string::String",
            "Vec<i32",
            "Vec<i32>>",
            "Vec",
            "Vec<i32, i32>",
            "HashMap<String>",
            "i32<u8>",
            "Foo<i32>",
            "Box<i32>",
            "Result<i32, String>",
            "Vec<>",
        ] {
            assert!(LatticeType::parse(bad).is_err(), "`{bad}` must be rejected");
        }
    }

    #[test]
    fn explains_why() {
        let err = LatticeType::parse("Vec<u64>").unwrap_err();
        assert!(err.starts_with("`u64` is banned"), "{err}");
        let err = LatticeType::parse("Option<Option<i32>>").unwrap_err();
        assert!(err.contains("nested `Option<Option<T>>`"), "{err}");
        assert!(banned_reason("Result").unwrap().contains("#[port]"));
        assert!(banned_reason("Meta").is_none());
    }
}
