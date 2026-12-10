//! Generates `src/poly-core/src/face/wasm.rs` directly from `ports.json`.
//!
//! Eliminates per-port hand-written WASM wrappers and guarantees Law 1 parity:
//! deserialization errors return the exact `CoreError::InvalidInput::to_wire()` shape.

use std::fmt::Write as _;

use poly_core_ir::IrManifest;

use crate::emit::common::GENERATED_NOTICE;
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct WasmFaceGenerator;

impl Generator for WasmFaceGenerator {
    fn name(&self) -> &'static str {
        "wasm"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(
            out,
            "//! In-process WASM face (`wasm-bindgen` + `serde-wasm-bindgen`).\n"
        )
        .unwrap();
        writeln!(out, "use polyglot_core::{{CoreError, dispatch_envelope}};").unwrap();
        writeln!(out, "use wasm_bindgen::prelude::*;\n").unwrap();
        writeln!(
            out,
            "fn wire_err_to_js(err: CoreError) -> JsValue {{\n    let wire = err.to_wire();\n    serde_wasm_bindgen::to_value(&wire).unwrap_or_else(|_| JsValue::from_str(&wire.message))\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "/// Call any `polyglot-core` port with a JSON string and return the canonical\n/// JSON `WireEnvelope` string (parity-identical to `polyc call <port> --json`).\n#[wasm_bindgen]\npub fn call_port_json(port: &str, input_json: &str) -> String {{\n    let envelope = dispatch_envelope(port, input_json);\n    serde_json::to_string(&envelope).expect(\"envelope serializes to JSON\")\n}}"
        )
        .unwrap();

        for port in &ir.ports {
            writeln!(out).unwrap();
            writeln!(out, "/// {}", port.doc).unwrap();
            writeln!(
                out,
                "#[wasm_bindgen]\npub fn {}(req: JsValue) -> Result<JsValue, JsValue> {{\n    let req: polyglot_core::{} = serde_wasm_bindgen::from_value(req).map_err(|err| {{\n        wire_err_to_js(CoreError::InvalidInput {{\n            message: err.to_string(),\n        }})\n    }})?;\n    match polyglot_core::{}(req) {{\n        Ok(resp) => serde_wasm_bindgen::to_value(&resp).map_err(|err| {{\n            wire_err_to_js(CoreError::InvalidInput {{\n                message: err.to_string(),\n            }})\n        }}),\n        Err(err) => Err(wire_err_to_js(err)),\n    }}\n}}",
                port.name, port.input, port.name
            )
            .unwrap();
        }

        Ok(vec![GeneratedFile {
            path: "src/poly-core/src/face/wasm.rs".to_owned(),
            content: out,
        }])
    }
}
