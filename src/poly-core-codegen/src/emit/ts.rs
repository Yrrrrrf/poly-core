//! Zero-dependency TypeScript subprocess shim emitter.

use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, sanitize_block_doc};
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct TsShimGenerator;

impl Generator for TsShimGenerator {
    fn name(&self) -> &'static str {
        "typescript"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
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
            writeln!(
                out,
                "export function {}(req: {}, bin?: string): {} {{\n  return callPort<{}, {}>({:?}, req, bin);\n}}",
                port.name, port.input, port.output, port.input, port.output, port.name
            )
            .unwrap();
        }

        Ok(vec![GeneratedFile {
            path: "dist/typescript/src/generated.ts".to_owned(),
            content: out,
        }])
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
