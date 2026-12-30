//! In-process WASM face: generates `wasm-bindgen` glue *inside the cargo crate*.
//!
//! Uses `serde_wasm_bindgen::Serializer::json_compatible()` so `HashMap` serializes as a
//! plain JS object and `Option::None` as `null`, matching the exe lane value for value.
//!
//! `poly.toml`:
//!
//! ```toml
//! [target.wasm]
//! out = "examples/calc/src/face"   # required: a folder inside the cargo crate
//! crate = "crate"                  # path to the crate root from the face module (default)
//! ```
//!
//! The cargo crate gates the module behind its own `wasm` feature and depends on
//! `wasm-bindgen`, `serde-wasm-bindgen`, `serde` and `serde_json`.

use std::fmt::Write as _;

use poly_contract::emit::{GENERATED_NOTICE, sanitize_line_doc};
use poly_contract::{
    EmitCx, GenError, GenFile, Lane, LatticeType, Manifest, Name, Reserved, Target,
};

/// Rust keywords that are legal as raw identifiers (`r#type`). `#[port]` and
/// `#[derive(Wire)]` record those as `type`, so the glue writes the `r#` back.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "false",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while",
    "abstract", "become", "box", "do", "final", "gen", "macro", "override", "priv", "try",
    "typeof", "unsized", "virtual", "yield",
];

/// Functions the generated glue declares or imports next to the ports.
const RESERVED_PORTS: &[&str] = &[
    "wire_to_js",
    "invalid_input",
    "decode",
    "to_json_js",
    "call_port_json",
    "wire_error",
];

pub struct Wasm;

impl Target for Wasm {
    fn id(&self) -> &'static str {
        "wasm"
    }

    fn label(&self) -> &'static str {
        "WASM (in-process)"
    }

    /// Rust spells the manifest name back as the original identifier.
    fn ident(&self, name: Name<'_>) -> String {
        if KEYWORDS.contains(&name.raw()) {
            format!("r#{}", name.raw())
        } else {
            name.raw().to_owned()
        }
    }

    fn reserved(&self) -> Reserved {
        Reserved {
            types: &[
                "JsValue",
                "RuntimeError",
                "WireError",
                "Serialize",
                "DeserializeOwned",
            ],
            ports: RESERVED_PORTS,
            shared_namespace: false,
        }
    }

    fn lane(&self) -> Lane {
        Lane::InProcess
    }

    fn type_name(&self, ty: &LatticeType) -> String {
        rust_type(ty)
    }

    fn emit(&self, ir: &Manifest, cx: &EmitCx) -> Result<Vec<GenFile>, GenError> {
        let root = cx.option("crate").unwrap_or("crate");
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(
            out,
            "//! In-process WASM face (`wasm-bindgen` + `serde-wasm-bindgen`).\n"
        )
        .unwrap();
        writeln!(
            out,
            "use poly_core::runtime::{{RuntimeError, WireError, wire_error}};"
        )
        .unwrap();
        writeln!(out, "use serde::Serialize;").unwrap();
        writeln!(out, "use serde::de::DeserializeOwned;").unwrap();
        writeln!(out, "use wasm_bindgen::prelude::*;\n").unwrap();
        writeln!(
            out,
            "fn wire_to_js(wire: WireError) -> JsValue {{\n    let ser = serde_wasm_bindgen::Serializer::json_compatible();\n    wire.serialize(&ser)\n        .unwrap_or_else(|_| JsValue::from_str(&wire.message))\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "fn invalid_input(message: String) -> JsValue {{\n    wire_to_js(RuntimeError::InvalidInput {{ message }}.to_wire())\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "fn decode<T: DeserializeOwned>(value: JsValue) -> Result<T, JsValue> {{\n    serde_wasm_bindgen::from_value(value).map_err(|err| invalid_input(err.to_string()))\n}}\n\nfn to_json_js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {{\n    let ser = serde_wasm_bindgen::Serializer::json_compatible();\n    value\n        .serialize(&ser)\n        .map_err(|err| invalid_input(err.to_string()))\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "/// Call any port with a JSON string and return the canonical JSON `WireEnvelope`\n/// string (identical to the executable's `call <port> --json`).\n#[wasm_bindgen]\npub fn call_port_json(port: &str, input_json: &str) -> String {{\n    let envelope = {root}::registry().call_envelope(port, input_json);\n    // A `serde_json::Value` envelope always serializes.\n    serde_json::to_string(&envelope).expect(\"envelope serializes to JSON\")\n}}"
        )
        .unwrap();

        for port in &ir.ports {
            writeln!(out).unwrap();
            writeln!(out, "/// {}", sanitize_line_doc(&port.doc)).unwrap();
            writeln!(
                out,
                "#[wasm_bindgen]\npub fn {name}(req: JsValue) -> Result<JsValue, JsValue> {{\n    let req = decode::<{root}::{input}>(req)?;\n    match {root}::{name}(req) {{\n        Ok(resp) => to_json_js(&resp),\n        Err(err) => Err(wire_to_js(wire_error(&err))),\n    }}\n}}",
                name = self.ident(Name::Port(&port.name)),
                input = port.input,
            )
            .unwrap();
        }

        Ok(vec![GenFile::new("wasm.rs", out)])
    }
}

fn rust_type(ty: &LatticeType) -> String {
    match ty {
        LatticeType::Bool => "bool".to_owned(),
        LatticeType::I8 => "i8".to_owned(),
        LatticeType::I16 => "i16".to_owned(),
        LatticeType::I32 => "i32".to_owned(),
        LatticeType::U8 => "u8".to_owned(),
        LatticeType::U16 => "u16".to_owned(),
        LatticeType::U32 => "u32".to_owned(),
        LatticeType::F32 => "f32".to_owned(),
        LatticeType::F64 => "f64".to_owned(),
        LatticeType::String => "String".to_owned(),
        LatticeType::Bytes => "Vec<u8>".to_owned(),
        LatticeType::Option(inner) => format!("Option<{}>", rust_type(inner)),
        LatticeType::Vec(inner) => format!("Vec<{}>", rust_type(inner)),
        LatticeType::Map(val) => format!("std::collections::HashMap<String, {}>", rust_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use poly_contract::{EmitCx, Target, fixture};

    use super::*;

    #[test]
    fn emits_glue_against_the_configured_crate_path() {
        let cx = EmitCx {
            options: BTreeMap::from([("crate".to_owned(), "my_crate".to_owned())]),
        };
        let files = Wasm.emit(&fixture::compound(), &cx).unwrap();
        assert_eq!(files.len(), 1);
        let face = &files[0].content;
        assert!(face.contains("json_compatible()"));
        assert!(face.contains("my_crate::registry().call_envelope(port, input_json)"));
        assert!(face.contains("let req = decode::<my_crate::EchoRequest>(req)?;"));
        assert!(face.contains("match my_crate::echo(req)"));
    }

    #[test]
    fn writes_raw_identifiers_back() {
        let manifest = fixture::keywords();
        poly_contract::naming::check(&Wasm, &manifest).unwrap();
        let files = Wasm.emit(&manifest, &EmitCx::default()).unwrap();
        let rs = &files[0].content;
        assert!(rs.contains("pub fn r#return(req: JsValue)"), "{rs}");
        assert!(rs.contains("match crate::r#return(req)"), "{rs}");
        assert!(rs.contains("pub fn delete(req: JsValue)"), "{rs}");
    }
}
