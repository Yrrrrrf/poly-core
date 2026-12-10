//! Zero-dependency Kotlin/JVM subprocess shim emitter with typed port functions
//! and deadlock-free stderr draining.

use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice};
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct KotlinShimGenerator;

impl Generator for KotlinShimGenerator {
    fn name(&self) -> &'static str {
        "kotlin"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(out, "package io.github.yrrrrrf.polycore\n").unwrap();
        writeln!(out, "import java.io.File").unwrap();
        writeln!(out, "import java.util.concurrent.CompletableFuture\n").unwrap();
        writeln!(out, "const val BINARY: String = {:?}\n", ir.binary).unwrap();
        writeln!(
            out,
            "class PolyCoreException(val code: String, message: String) : RuntimeException(message)\n"
        )
        .unwrap();

        for ty in &ir.types {
            writeln!(out, "/** {} */", ty.doc).unwrap();
            writeln!(out, "data class {}(", ty.name).unwrap();
            for (idx, field) in ty.fields.iter().enumerate() {
                let parsed = parse_lattice("kotlin", &field.ty)?;
                let comma = if idx + 1 < ty.fields.len() { "," } else { "" };
                writeln!(
                    out,
                    "    val {}: {}{comma}",
                    field.name,
                    map_kotlin_type(&parsed)
                )
                .unwrap();
            }
            writeln!(out, ")\n").unwrap();
        }

        writeln!(
            out,
            "private fun resolveBin(binOverride: String?): String {{\n    if (!binOverride.isNullOrEmpty()) return binOverride\n    val env = System.getenv({ENV_BIN_VAR:?})\n    if (!env.isNullOrEmpty()) return env\n    val bundled = File(\"bin\", BINARY)\n    return if (bundled.exists()) bundled.path else BINARY\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "fun callPortRaw(port: String, payloadJson: String, binOverride: String? = null): String {{\n    val exe = resolveBin(binOverride)\n    val proc = ProcessBuilder(exe, \"call\", port, \"--json\").start()\n    val stderrFuture = CompletableFuture.supplyAsync {{ proc.errorStream.bufferedReader().readText().trim() }}\n    proc.outputStream.bufferedWriter().use {{ it.write(payloadJson) }}\n    val stdout = proc.inputStream.bufferedReader().readText().trim()\n    val stderr = stderrFuture.get()\n    proc.waitFor()\n    if (stdout.isEmpty()) {{\n        throw RuntimeException(stderr.ifEmpty {{ \"$BINARY exited with ${{proc.exitValue()}}\" }})\n    }}\n    return stdout\n}}\n"
        )
        .unwrap();

        // Emit typed port entry points delegating through zero-dep JSON serialization.
        writeln!(
            out,
            "private fun extractJsonString(json: String, key: String): String? =\n    Regex(\"\\\"$key\\\"\\\\s*:\\\\s*\\\"((?:[^\\\\\\\"\\\\\\\\]|\\\\\\\\.)*)\\\"\").find(json)?.groupValues?.get(1)\n\nprivate fun extractJsonInt(json: String, key: String): Int =\n    Regex(\"\\\"$key\\\"\\\\s*:\\\\s*(-?\\\\d+)\").find(json)?.groupValues?.get(1)?.toInt()\n        ?: throw RuntimeException(\"missing integer field '$key' in $BINARY response\")\n\nprivate fun checkEnvelopeError(raw: String) {{\n    val status = extractJsonString(raw, \"status\")\n    if (status == \"err\") {{\n        val code = extractJsonString(raw, \"code\") ?: \"poly_core::internal\"\n        val message = extractJsonString(raw, \"message\") ?: raw\n        throw PolyCoreException(code, message)\n    }}\n    if (status != \"ok\") {{\n        throw RuntimeException(\"invalid wire envelope status '$status' from $BINARY\")\n    }}\n}}\n"
        )
        .unwrap();

        for port in &ir.ports {
            let in_def = ir.types.iter().find(|t| t.name == port.input);
            let out_def = ir.types.iter().find(|t| t.name == port.output);
            if let (Some(in_ty), Some(out_ty)) = (in_def, out_def) {
                let fields_json: Vec<String> = in_ty
                    .fields
                    .iter()
                    .map(|f| format!("\\\"{}\\\":${{req.{}}}", f.name, f.name))
                    .collect();
                let out_ctor: Vec<String> = out_ty
                    .fields
                    .iter()
                    .map(|f| format!("{} = extractJsonInt(raw, {:?})", f.name, f.name))
                    .collect();
                writeln!(out, "/** {} */", port.doc).unwrap();
                writeln!(
                    out,
                    "fun {}(req: {}, binOverride: String? = null): {} {{\n    val raw = callPortRaw({:?}, \"{{{}}}\", binOverride)\n    checkEnvelopeError(raw)\n    return {}({})\n}}",
                    port.name,
                    port.input,
                    port.output,
                    port.name,
                    fields_json.join(","),
                    port.output,
                    out_ctor.join(", ")
                )
                .unwrap();
            }
        }

        Ok(vec![GeneratedFile {
            path: "dist/kotlin/src/main/kotlin/io/github/yrrrrrf/polycore/Generated.kt".to_owned(),
            content: out,
        }])
    }
}

fn map_kotlin_type(ty: &LatticeType) -> String {
    match ty {
        LatticeType::Bool => "Boolean".to_owned(),
        LatticeType::I8 => "Byte".to_owned(),
        LatticeType::I16 => "Short".to_owned(),
        LatticeType::I32 => "Int".to_owned(),
        LatticeType::U8 => "UByte".to_owned(),
        LatticeType::U16 => "UShort".to_owned(),
        LatticeType::U32 => "UInt".to_owned(),
        LatticeType::F32 => "Float".to_owned(),
        LatticeType::F64 => "Double".to_owned(),
        LatticeType::String => "String".to_owned(),
        LatticeType::Bytes => "ByteArray".to_owned(),
        LatticeType::Option(inner) => format!("{}?", map_kotlin_type(inner)),
        LatticeType::Vec(inner) => format!("List<{}>", map_kotlin_type(inner)),
        LatticeType::Map(val) => format!("Map<String, {}>", map_kotlin_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}
