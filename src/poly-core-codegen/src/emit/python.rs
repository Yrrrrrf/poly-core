//! Zero-dependency Python subprocess shim emitter.

use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice};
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
        writeln!(
            out,
            "class PolyCoreError(RuntimeError):\n    def __init__(self, code: str, message: str) -> None:\n        super().__init__(message)\n        self.code = code\n"
        )
        .unwrap();

        for ty in &ir.types {
            writeln!(out, "@dataclass(frozen=True)").unwrap();
            writeln!(out, "class {}:", ty.name).unwrap();
            writeln!(out, "    \"\"\"{}\"\"\"", ty.doc).unwrap();
            for field in &ty.fields {
                let parsed = parse_lattice("python", &field.ty)?;
                writeln!(out, "    {}: {}", field.name, map_py_type(&parsed)).unwrap();
            }
            writeln!(out).unwrap();
        }

        writeln!(
            out,
            "def _resolve_bin(bin_path: str | None = None) -> str:\n    if bin_path:\n        return bin_path\n    env = os.environ.get({ENV_BIN_VAR:?})\n    if env:\n        return env\n    bundled = Path(__file__).parent / \"bin\" / BINARY\n    return str(bundled) if bundled.exists() else BINARY\n"
        )
        .unwrap();
        writeln!(
            out,
            "def _call_port(port: str, payload: dict[str, Any], bin_path: str | None = None) -> dict[str, Any]:\n    exe = _resolve_bin(bin_path)\n    proc = subprocess.run(\n        [exe, \"call\", port, \"--json\"],\n        input=json.dumps(payload),\n        text=True,\n        capture_output=True,\n        check=False,\n    )\n    if not proc.stdout.strip():\n        raise RuntimeError(proc.stderr.strip() or f\"{{BINARY}} exited with {{proc.returncode}}\")\n    envelope = json.loads(proc.stdout)\n    status = envelope.get(\"status\")\n    if status == \"ok\":\n        return envelope[\"value\"]\n    if status == \"err\" and isinstance(envelope.get(\"error\"), dict):\n        err = envelope[\"error\"]\n        raise PolyCoreError(err[\"code\"], err[\"message\"])\n    raise RuntimeError(f\"invalid wire envelope from {{BINARY}}\")\n"
        )
        .unwrap();

        for port in &ir.ports {
            writeln!(
                out,
                "def {}(req: {}, bin_path: str | None = None) -> {}:\n    \"\"\"{}\"\"\"\n    data = _call_port({:?}, asdict(req), bin_path=bin_path)\n    return {}(**data)",
                port.name, port.input, port.output, port.doc, port.name, port.output
            )
            .unwrap();
        }

        Ok(vec![GeneratedFile {
            path: "dist/python/src/poly_core/_generated.py".to_owned(),
            content: out,
        }])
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
