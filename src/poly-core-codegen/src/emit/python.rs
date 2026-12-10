//! Zero-dependency Python subprocess shim emitter with recursive dataclass decoding.

use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, sanitize_py_doc};
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct PythonShimGenerator;

impl Generator for PythonShimGenerator {
    fn name(&self) -> &'static str {
        "python"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
        let mut out = String::new();
        writeln!(out, "# {GENERATED_NOTICE}").unwrap();
        writeln!(out, "from __future__ import annotations\n").unwrap();
        writeln!(out, "from dataclasses import asdict, dataclass").unwrap();
        writeln!(out, "import json").unwrap();
        writeln!(out, "import os").unwrap();
        writeln!(out, "from pathlib import Path").unwrap();
        writeln!(out, "import subprocess").unwrap();
        writeln!(out, "from typing import Any\n").unwrap();
        writeln!(out, "BINARY = {:?}\n", ir.binary).unwrap();

        let mut exports = vec!["\"BINARY\"".to_owned(), "\"PolyCoreError\"".to_owned()];
        for ty in &ir.types {
            exports.push(format!("{:?}", ty.name));
        }
        for port in &ir.ports {
            exports.push(format!("{:?}", port.name));
        }
        writeln!(out, "__all__ = [{}]\n", exports.join(", ")).unwrap();

        writeln!(
            out,
            "class PolyCoreError(RuntimeError):\n    def __init__(self, code: str, message: str) -> None:\n        super().__init__(message)\n        self.code = code\n"
        )
        .unwrap();

        for ty in &ir.types {
            writeln!(out, "@dataclass(frozen=True)").unwrap();
            writeln!(out, "class {}:", ty.name).unwrap();
            writeln!(out, "    \"\"\"{}\"\"\"", sanitize_py_doc(&ty.doc)).unwrap();
            let mut decoded_fields = Vec::new();
            for field in &ty.fields {
                let parsed = parse_lattice("python", &field.ty)?;
                writeln!(out, "    {}: {}", field.name, map_py_type(&parsed)).unwrap();
                let decode_expr = py_decode_expr(&parsed, &format!("data[{:?}]", field.name));
                decoded_fields.push(format!("            {}={},", field.name, decode_expr));
            }
            writeln!(out).unwrap();
            writeln!(
                out,
                "    @classmethod\n    def _from_wire(cls, data: dict[str, Any]) -> {}:\n        return cls(\n{}\n        )\n",
                ty.name,
                decoded_fields.join("\n")
            )
            .unwrap();
        }

        writeln!(
            out,
            "def _resolve_bin(bin_path: str | None = None) -> str:\n    if bin_path:\n        return bin_path\n    env = os.environ.get({ENV_BIN_VAR:?})\n    if env:\n        return env\n    exe_name = f\"{{BINARY}}.exe\" if os.name == \"nt\" else BINARY\n    bundled = Path(__file__).parent / \"bin\" / exe_name\n    return str(bundled) if bundled.exists() else exe_name\n"
        )
        .unwrap();
        writeln!(
            out,
            "def _call_port(port: str, payload: dict[str, Any], bin_path: str | None = None) -> dict[str, Any]:\n    exe = _resolve_bin(bin_path)\n    proc = subprocess.run(\n        [exe, \"call\", port, \"--json\"],\n        input=json.dumps(payload, allow_nan=False),\n        text=True,\n        encoding=\"utf-8\",\n        capture_output=True,\n        check=False,\n    )\n    if not proc.stdout.strip():\n        raise RuntimeError(proc.stderr.strip() or f\"{{BINARY}} exited with {{proc.returncode}}\")\n    try:\n        envelope = json.loads(proc.stdout)\n    except json.JSONDecodeError as err:\n        raise RuntimeError(f\"{{BINARY}} emitted non-JSON output (exit {{proc.returncode}}): {{proc.stderr.strip() or err}}\") from err\n    status = envelope.get(\"status\")\n    if status == \"ok\":\n        return envelope[\"value\"]\n    if status == \"err\" and isinstance(envelope.get(\"error\"), dict):\n        err = envelope[\"error\"]\n        raise PolyCoreError(err[\"code\"], err[\"message\"])\n    raise RuntimeError(f\"invalid wire envelope from {{BINARY}}\")\n"
        )
        .unwrap();

        for port in &ir.ports {
            writeln!(
                out,
                "def {}(req: {}, bin_path: str | None = None) -> {}:\n    \"\"\"{}\"\"\"\n    data = _call_port({:?}, asdict(req), bin_path=bin_path)\n    return {}._from_wire(data)\n",
                port.name,
                port.input,
                port.output,
                sanitize_py_doc(&port.doc),
                port.name,
                port.output
            )
            .unwrap();
        }

        Ok(vec![GeneratedFile {
            path: "dist/python/src/poly_core/_generated.py".to_owned(),
            content: out,
        }])
    }
}

fn py_decode_expr(ty: &LatticeType, expr: &str) -> String {
    match ty {
        LatticeType::Named(name) => format!("{name}._from_wire({expr})"),
        LatticeType::Option(inner) => {
            if needs_recursive_decode(inner) {
                let inner_expr = py_decode_expr(inner, expr);
                format!("({inner_expr} if {expr} is not None else None)")
            } else {
                expr.to_owned()
            }
        }
        LatticeType::Vec(inner) => {
            if needs_recursive_decode(inner) {
                let item_expr = py_decode_expr(inner, "_v");
                format!("[{item_expr} for _v in {expr}]")
            } else {
                expr.to_owned()
            }
        }
        LatticeType::Map(val) => {
            if needs_recursive_decode(val) {
                let val_expr = py_decode_expr(val, "_v");
                format!("{{_k: {val_expr} for _k, _v in {expr}.items()}}")
            } else {
                expr.to_owned()
            }
        }
        _ => expr.to_owned(),
    }
}

fn needs_recursive_decode(ty: &LatticeType) -> bool {
    match ty {
        LatticeType::Named(_) => true,
        LatticeType::Option(inner) | LatticeType::Vec(inner) | LatticeType::Map(inner) => {
            needs_recursive_decode(inner)
        }
        _ => false,
    }
}

fn map_py_type(ty: &LatticeType) -> String {
    match ty {
        LatticeType::Bool => "bool".to_owned(),
        LatticeType::I8
        | LatticeType::I16
        | LatticeType::I32
        | LatticeType::U8
        | LatticeType::U16
        | LatticeType::U32 => "int".to_owned(),
        LatticeType::F32 | LatticeType::F64 => "float".to_owned(),
        LatticeType::String => "str".to_owned(),
        LatticeType::Bytes => "list[int]".to_owned(),
        LatticeType::Option(inner) => format!("{} | None", map_py_type(inner)),
        LatticeType::Vec(inner) => format!("list[{}]", map_py_type(inner)),
        LatticeType::Map(val) => format!("dict[str, {}]", map_py_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}
