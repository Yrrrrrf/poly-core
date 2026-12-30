//! TypeScript target: a zero-dependency exe-lane shim (Node / Bun) plus its parity harness.

use std::fmt::Write as _;

use poly_contract::emit::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, sanitize_block_doc};
use poly_contract::naming::suffix_escape;
use poly_contract::{
    EmitCx, GenError, GenFile, LatticeType, Manifest, Name, Parity, Reserved, Target,
};

/// JavaScript reserved words: a port with one of these names is declared as `name_` and
/// exported under its real name (`export { delete_ as delete }`).
const KEYWORDS: &[&str] = &[
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "arguments",
    "eval",
];

/// Type names the generated module declares or relies on, and TypeScript's own type keywords.
const RESERVED_TYPES: &[&str] = &[
    "WireError",
    "PolyCoreError",
    "Error",
    "Record",
    "Array",
    "Uint8Array",
    "string",
    "number",
    "boolean",
    "any",
    "unknown",
    "never",
    "object",
    "symbol",
    "bigint",
    "undefined",
    "null",
    "void",
];

/// Values the generated module declares, imports, or uses as globals.
const RESERVED_PORTS: &[&str] = &[
    "BINARY",
    "PolyCoreError",
    "resolveBin",
    "callPort",
    "spawnSync",
    "existsSync",
    "dirname",
    "resolve",
    "fileURLToPath",
    "process",
    "JSON",
    "Error",
    "String",
];

const VECTORS_TEST: &str = include_str!("../templates/vectors.test.ts");

pub struct TypeScript;

impl Target for TypeScript {
    fn id(&self) -> &'static str {
        "typescript"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["ts"]
    }

    fn label(&self) -> &'static str {
        "TypeScript"
    }

    fn type_name(&self, ty: &LatticeType) -> String {
        map_ts_type(ty)
    }

    /// Names stay as written: interface keys may be keywords, and a keyword port is
    /// declared with a `_` suffix but exported under its wire name.
    fn ident(&self, name: Name<'_>) -> String {
        match name {
            Name::Port(port) => suffix_escape(port, KEYWORDS),
            other => other.raw().to_owned(),
        }
    }

    fn reserved(&self) -> Reserved {
        Reserved {
            types: RESERVED_TYPES,
            ports: RESERVED_PORTS,
            shared_namespace: false,
        }
    }

    fn parity(&self) -> Option<Parity> {
        Some(Parity {
            runners: &[
                &["bun", "run", "test/vectors.test.ts"],
                &["node", "test/vectors.test.ts"],
            ],
            env: &[],
        })
    }

    fn emit(&self, ir: &Manifest, _cx: &EmitCx) -> Result<Vec<GenFile>, GenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(out, "import {{ spawnSync }} from \"node:child_process\";").unwrap();
        writeln!(out, "import {{ existsSync }} from \"node:fs\";").unwrap();
        writeln!(out, "import {{ dirname, resolve }} from \"node:path\";").unwrap();
        writeln!(out, "import {{ fileURLToPath }} from \"node:url\";").unwrap();
        writeln!(out).unwrap();
        writeln!(out, "export const BINARY = {:?};", ir.binary).unwrap();
        writeln!(out).unwrap();
        writeln!(
            out,
            "export interface WireError {{\n  code: string;\n  message: string;\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "export class PolyCoreError extends Error {{\n  readonly code: string;\n  constructor(err: WireError) {{\n    super(err.message);\n    this.name = \"PolyCoreError\";\n    this.code = err.code;\n  }}\n}}\n"
        )
        .unwrap();

        for ty in &ir.types {
            writeln!(out, "/** {} */", sanitize_block_doc(&ty.doc)).unwrap();
            writeln!(out, "export interface {} {{", ty.name).unwrap();
            for field in &ty.fields {
                let parsed = parse_lattice("typescript", &field.ty)?;
                writeln!(out, "  {}: {};", field.name, map_ts_type(&parsed)).unwrap();
            }
            writeln!(out, "}}\n").unwrap();
        }

        writeln!(
            out,
            "function resolveBin(bin?: string): string {{\n  if (bin) return bin;\n  const env = process.env.{ENV_BIN_VAR};\n  if (env) return env;\n  const exeName = process.platform === \"win32\" ? `${{BINARY}}.exe` : BINARY;\n  const bundled = resolve(dirname(fileURLToPath(import.meta.url)), \"..\", \"bin\", exeName);\n  return existsSync(bundled) ? bundled : exeName;\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "function callPort<Req, Resp>(port: string, req: Req, bin?: string): Resp {{\n  const exe = resolveBin(bin);\n  const res = spawnSync(exe, [\"call\", port, \"--json\"], {{\n    input: JSON.stringify(req),\n    encoding: \"utf8\",\n    maxBuffer: 64 * 1024 * 1024,\n  }});\n  if (res.error) throw res.error;\n  const raw = (res.stdout ?? \"\").trim();\n  if (!raw) throw new Error((res.stderr ?? \"\").trim() || `${{BINARY}} exited with ${{res.status}}`);\n  let env: {{ status: \"ok\"; value: Resp }} | {{ status: \"err\"; error: WireError }};\n  try {{\n    env = JSON.parse(raw);\n  }} catch (err) {{\n    throw new Error(`${{BINARY}} emitted non-JSON output (exit ${{res.status}}): ${{res.stderr?.trim() || String(err)}}`);\n  }}\n  if (env.status === \"ok\") return env.value;\n  if (env.status === \"err\" && env.error) throw new PolyCoreError(env.error);\n  throw new Error(`invalid wire envelope from ${{BINARY}}`);\n}}\n"
        )
        .unwrap();

        for port in &ir.ports {
            writeln!(out, "/** {} */", sanitize_block_doc(&port.doc)).unwrap();
            let ident = self.ident(Name::Port(&port.name));
            let export = if ident == port.name { "export " } else { "" };
            writeln!(
                out,
                "{export}function {ident}(req: {input}, bin?: string): {output} {{\n  return callPort<{input}, {output}>({wire:?}, req, bin);\n}}",
                input = port.input,
                output = port.output,
                wire = port.name,
            )
            .unwrap();
            if ident != port.name {
                writeln!(out, "export {{ {ident} as {} }};", port.name).unwrap();
            }
        }

        Ok(vec![
            GenFile::new("src/generated.ts", out),
            GenFile::new("test/vectors.test.ts", VECTORS_TEST),
        ])
    }
}

fn map_ts_type(ty: &LatticeType) -> String {
    match ty {
        LatticeType::Bool => "boolean".to_owned(),
        LatticeType::I8
        | LatticeType::I16
        | LatticeType::I32
        | LatticeType::U8
        | LatticeType::U16
        | LatticeType::U32
        | LatticeType::F32
        | LatticeType::F64 => "number".to_owned(),
        LatticeType::String => "string".to_owned(),
        LatticeType::Bytes => "number[]".to_owned(),
        LatticeType::Option(inner) => format!("{} | null", map_ts_type(inner)),
        LatticeType::Vec(inner) => format!("Array<{}>", map_ts_type(inner)),
        LatticeType::Map(val) => format!("Record<string, {}>", map_ts_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use poly_contract::{EmitCx, Target, fixture};

    use super::*;

    #[test]
    fn emits_compound_types_and_harness() {
        let files = TypeScript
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
        assert!(file("src/generated.ts").contains("export function echo("));
        assert!(file("src/generated.ts").contains("note: string | null"));
        assert!(file("test/vectors.test.ts").contains("POLY_VECTORS_DIR"));
    }

    #[test]
    fn escapes_keywords_but_keeps_wire_keys() {
        let manifest = fixture::keywords();
        poly_contract::naming::check(&TypeScript, &manifest).unwrap();
        let files = TypeScript.emit(&manifest, &EmitCx::default()).unwrap();
        let ts = &files
            .iter()
            .find(|f| f.path == "src/generated.ts")
            .unwrap()
            .content;
        assert!(ts.contains("\n  type: number;"), "{ts}");
        assert!(ts.contains("\nfunction delete_(req: Query"), "{ts}");
        assert!(ts.contains("callPort<Query, Query>(\"delete\""), "{ts}");
        assert!(ts.contains("export { delete_ as delete };"), "{ts}");
    }
}
