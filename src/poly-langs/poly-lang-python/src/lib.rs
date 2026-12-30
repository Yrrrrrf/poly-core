//! Python target: a zero-dependency exe-lane shim with recursive dataclass decoding,
//! plus a parity harness generated from the manifest.

use std::fmt::Write as _;
use std::sync::LazyLock;

use poly_contract::emit::{
    ENV_BIN_VAR, ENV_VECTORS_DIR, GENERATED_NOTICE, parse_lattice, sanitize_py_doc,
};
use poly_contract::naming::suffix_escape;
use poly_contract::{
    EmitCx, GenError, GenFile, LatticeType, Manifest, Name, Parity, Reserved, Target,
};

/// Python keywords: fields and ports with these names get a `_` suffix (`from` → `from_`).
/// The JSON key stays the wire name: `_from_wire` / `_to_wire` translate.
const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Members every generated dataclass already has.
const RECORD_MEMBERS: &[&str] = &["_from_wire", "_to_wire"];

/// Module-level names the generated module declares or imports, and the builtins it calls.
/// Records and ports share this namespace.
const RESERVED: &[&str] = &[
    "BINARY",
    "PolyCoreError",
    "_resolve_bin",
    "_call_port",
    "annotations",
    "dataclass",
    "json",
    "os",
    "Path",
    "subprocess",
    "Any",
    "str",
    "int",
    "float",
    "bool",
    "list",
    "dict",
    "isinstance",
    "super",
    "RuntimeError",
    "Exception",
    "object",
    "type",
];

/// A record named like a keyword cannot be declared at all.
static RESERVED_TYPES: LazyLock<Vec<&str>> = LazyLock::new(|| [KEYWORDS, RESERVED].concat());

pub struct Python;

impl Target for Python {
    fn id(&self) -> &'static str {
        "python"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["py"]
    }

    fn label(&self) -> &'static str {
        "Python"
    }

    fn type_name(&self, ty: &LatticeType) -> String {
        map_py_type(ty)
    }

    /// Records keep their name; keyword fields and ports get a `_` suffix.
    fn ident(&self, name: Name<'_>) -> String {
        match name {
            Name::Type(ty) => ty.to_owned(),
            Name::Field { field, .. } => suffix_escape(field, &[KEYWORDS, RECORD_MEMBERS].concat()),
            Name::Port(port) => suffix_escape(port, KEYWORDS),
        }
    }

    fn reserved(&self) -> Reserved {
        Reserved {
            types: &RESERVED_TYPES,
            ports: RESERVED,
            shared_namespace: true,
        }
    }

    fn parity(&self) -> Option<Parity> {
        Some(Parity {
            runners: &[
                &["python3", "tests/test_vectors.py"],
                &["python", "tests/test_vectors.py"],
                &[
                    "uv",
                    "run",
                    "--no-project",
                    "--quiet",
                    "python",
                    "tests/test_vectors.py",
                ],
            ],
            env: &[("PYTHONDONTWRITEBYTECODE", "1")],
        })
    }

    fn emit(&self, ir: &Manifest, _cx: &EmitCx) -> Result<Vec<GenFile>, GenError> {
        let mut out = String::new();
        writeln!(out, "# {GENERATED_NOTICE}").unwrap();
        writeln!(out, "from __future__ import annotations\n").unwrap();
        writeln!(out, "from dataclasses import dataclass").unwrap();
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
            exports.push(format!("{:?}", self.ident(Name::Port(&port.name))));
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
            let mut encoded_fields = Vec::new();
            for field in &ty.fields {
                let parsed = parse_lattice("python", &field.ty)?;
                let attr = self.ident(Name::Field {
                    owner: &ty.name,
                    field: &field.name,
                });
                writeln!(out, "    {attr}: {}", map_py_type(&parsed)).unwrap();
                let raw_access = if matches!(parsed, LatticeType::Option(_)) {
                    format!("data.get({:?})", field.name)
                } else {
                    format!("data[{:?}]", field.name)
                };
                let decode_expr = py_decode_expr(&parsed, &raw_access);
                decoded_fields.push(format!("            {attr}={decode_expr},"));
                let encode_expr = py_encode_expr(&parsed, &format!("self.{attr}"));
                encoded_fields.push(format!("            {:?}: {encode_expr},", field.name));
            }
            writeln!(out).unwrap();
            writeln!(
                out,
                "    @classmethod\n    def _from_wire(cls, data: dict[str, Any]) -> {}:\n        return cls(\n{}\n        )\n",
                ty.name,
                decoded_fields.join("\n")
            )
            .unwrap();
            writeln!(
                out,
                "    def _to_wire(self) -> dict[str, Any]:\n        return {{\n{}\n        }}\n",
                encoded_fields.join("\n")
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
                "def {}(req: {}, bin_path: str | None = None) -> {}:\n    \"\"\"{}\"\"\"\n    data = _call_port({:?}, req._to_wire(), bin_path=bin_path)\n    return {}._from_wire(data)\n",
                self.ident(Name::Port(&port.name)),
                port.input,
                port.output,
                sanitize_py_doc(&port.doc),
                port.name,
                port.output
            )
            .unwrap();
        }

        Ok(vec![
            GenFile::new("src/poly_core/_generated.py", out),
            GenFile::new("tests/test_vectors.py", vectors_harness(ir)),
        ])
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

/// The JSON-ready form of `expr`: nested records become dicts keyed by wire name.
fn py_encode_expr(ty: &LatticeType, expr: &str) -> String {
    match ty {
        LatticeType::Named(_) => format!("{expr}._to_wire()"),
        LatticeType::Option(inner) if needs_recursive_decode(inner) => {
            format!(
                "({} if {expr} is not None else None)",
                py_encode_expr(inner, expr)
            )
        }
        LatticeType::Vec(inner) if needs_recursive_decode(inner) => {
            format!("[{} for _v in {expr}]", py_encode_expr(inner, "_v"))
        }
        LatticeType::Map(val) if needs_recursive_decode(val) => {
            format!(
                "{{_k: {} for _k, _v in {expr}.items()}}",
                py_encode_expr(val, "_v")
            )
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

/// `tests/test_vectors.py`: replays every vector through the generated shim. The port
/// table comes from the manifest, so no port name is written by hand.
fn vectors_harness(ir: &Manifest) -> String {
    let mut out = String::new();
    writeln!(out, "# {GENERATED_NOTICE}").unwrap();
    writeln!(
        out,
        "\"\"\"Replay every parity vector through the generated Python shim.\"\"\"\n"
    )
    .unwrap();
    writeln!(out, "from __future__ import annotations\n").unwrap();
    writeln!(out, "import json").unwrap();
    writeln!(out, "import os").unwrap();
    writeln!(out, "from pathlib import Path").unwrap();
    writeln!(out, "import sys\n").unwrap();
    writeln!(
        out,
        "sys.path.insert(0, str(Path(__file__).resolve().parent.parent / \"src\" / \"poly_core\"))\n"
    )
    .unwrap();
    writeln!(out, "import _generated as shim  # noqa: E402\n").unwrap();
    writeln!(out, "PORTS = {{").unwrap();
    for port in &ir.ports {
        writeln!(
            out,
            "    {:?}: (shim.{}, shim.{}),",
            port.name,
            port.input,
            Python.ident(Name::Port(&port.name))
        )
        .unwrap();
    }
    writeln!(out, "}}\n").unwrap();
    writeln!(
        out,
        r#"
def main() -> int:
    bin_path = os.environ.get({ENV_BIN_VAR:?})
    vectors = os.environ.get({ENV_VECTORS_DIR:?})
    if not bin_path or not vectors:
        print("{ENV_BIN_VAR} and {ENV_VECTORS_DIR} must be set (run `poly parity`)", file=sys.stderr)
        return 1
    root = Path(vectors)
    files = sorted((root / "input").glob("*.json"))
    if not files:
        print(f"no parity vectors found in {{root / 'input'}}", file=sys.stderr)
        return 1
    for path in files:
        vec = json.loads(path.read_text(encoding="utf-8"))
        expected = json.loads((root / "expected" / path.name).read_text(encoding="utf-8"))
        entry = PORTS.get(vec["port"])
        if entry is None:
            print(f"  ✗ python {{path.name}} — unknown port {{vec['port']!r}}", file=sys.stderr)
            return 1
        req_type, call = entry
        try:
            actual = {{"status": "ok", "value": call(req_type._from_wire(vec["input"]), bin_path=bin_path)._to_wire()}}
        except shim.PolyCoreError as err:
            actual = {{"status": "err", "error": {{"code": err.code, "message": str(err)}}}}
        if actual != expected:
            print(f"  ✗ python {{path.name}}", file=sys.stderr)
            print(f"    expected: {{json.dumps(expected)}}", file=sys.stderr)
            print(f"    actual:   {{json.dumps(actual)}}", file=sys.stderr)
            return 1
        print(f"  ✓ python {{path.name}}")
    return 0


if __name__ == "__main__":
    sys.exit(main())"#
    )
    .unwrap();
    out
}

#[cfg(test)]
mod tests {
    use poly_contract::{EmitCx, Target, fixture};

    use super::*;

    #[test]
    fn emits_compound_types_and_harness() {
        let files = Python
            .emit(&fixture::compound(), &EmitCx::default())
            .unwrap();
        let file = |path: &str| {
            files
                .iter()
                .find(|f| f.path == path)
                .unwrap_or_else(|| panic!("missing {path}"))
                .content
                .as_str()
        };
        assert!(file("src/poly_core/_generated.py").contains("Meta._from_wire("));
        assert!(file("src/poly_core/_generated.py").contains("note=data.get(\"note\"),"));
        assert!(file("tests/test_vectors.py").contains("\"echo\": (shim.EchoRequest, shim.echo)"));
    }

    #[test]
    fn escapes_keywords_but_keeps_wire_keys() {
        let manifest = fixture::keywords();
        poly_contract::naming::check(&Python, &manifest).unwrap();
        let files = Python.emit(&manifest, &EmitCx::default()).unwrap();
        let py = &files
            .iter()
            .find(|f| f.path.ends_with("_generated.py"))
            .unwrap()
            .content;
        assert!(py.contains("    from_: str\n"), "{py}");
        assert!(py.contains("from_=data[\"from\"],"), "{py}");
        assert!(
            py.contains(
                "object=(Inner._from_wire(data.get(\"object\")) if data.get(\"object\") is not None else None),"
            ),
            "{py}"
        );
        assert!(py.contains("\"from\": self.from_,"), "{py}");
        assert!(
            py.contains(
                "\"object\": (self.object._to_wire() if self.object is not None else None),"
            ),
            "{py}"
        );
        assert!(
            py.contains("\"in\": {_k: _v._to_wire() for _k, _v in self.in_.items()},"),
            "{py}"
        );
        assert!(py.contains("def return_(req: Query"), "{py}");
        assert!(py.contains("_call_port(\"return\""), "{py}");
        let harness = &files
            .iter()
            .find(|f| f.path.ends_with("test_vectors.py"))
            .unwrap()
            .content;
        assert!(
            harness.contains("\"return\": (shim.Query, shim.return_),"),
            "{harness}"
        );
    }
}
