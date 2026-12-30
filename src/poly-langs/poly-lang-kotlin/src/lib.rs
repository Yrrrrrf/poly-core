//! Kotlin/JVM target: a zero-dependency exe-lane shim with a self-contained recursive
//! JSON encoder/parser supporting the full Type Lattice. (No parity harness yet.)

use std::fmt::Write as _;

use poly_contract::emit::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, sanitize_block_doc};
use poly_contract::{EmitCx, GenError, GenFile, LatticeType, Manifest, Name, Reserved, Target};

/// Kotlin hard keywords: properties and functions with these names are written in
/// backticks (`` `object` ``); the JSON key stays the wire name.
const KEYWORDS: &[&str] = &[
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

/// Classes the generated file declares, imports, or names unqualified (a record would
/// shadow them), and keywords (a class cannot be named one without backticks everywhere).
const RESERVED_TYPES: &[&str] = &[
    "PolyCoreException",
    "JsonVal",
    "JsonParser",
    "File",
    "StandardCharsets",
    "CompletableFuture",
    "String",
    "Boolean",
    "Byte",
    "Short",
    "Int",
    "Long",
    "UByte",
    "UShort",
    "UInt",
    "Float",
    "Double",
    "List",
    "Map",
    "Any",
    "Unit",
    "Nothing",
    "RuntimeException",
    "Exception",
    "System",
    "ProcessBuilder",
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

/// Top-level functions and values the generated file declares.
const RESERVED_PORTS: &[&str] = &[
    "BINARY",
    "exeName",
    "resolveBin",
    "callPortRaw",
    "parseEnvelopeValue",
];

pub struct Kotlin;

impl Target for Kotlin {
    fn id(&self) -> &'static str {
        "kotlin"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["kt"]
    }

    fn label(&self) -> &'static str {
        "Kotlin"
    }

    fn type_name(&self, ty: &LatticeType) -> String {
        map_kotlin_type(ty)
    }

    /// Names stay as written; keyword properties and functions are backtick-quoted.
    fn ident(&self, name: Name<'_>) -> String {
        match name {
            Name::Type(ty) => ty.to_owned(),
            other if KEYWORDS.contains(&other.raw()) => format!("`{}`", other.raw()),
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

    fn emit(&self, ir: &Manifest, _cx: &EmitCx) -> Result<Vec<GenFile>, GenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(out, "package io.github.yrrrrrf.polycore\n").unwrap();
        writeln!(out, "import java.io.File").unwrap();
        writeln!(out, "import java.nio.charset.StandardCharsets").unwrap();
        writeln!(out, "import java.util.concurrent.CompletableFuture\n").unwrap();
        writeln!(out, "const val BINARY: String = {:?}\n", ir.binary).unwrap();
        writeln!(
            out,
            "class PolyCoreException(val code: String, message: String) : RuntimeException(message)\n"
        )
        .unwrap();

        // Minimal, zero-dependency recursive JSON encoder & parser for the Type Lattice.
        writeln!(out, "{KOTLIN_JSON_RUNTIME}").unwrap();

        for ty in &ir.types {
            writeln!(out, "/** {} */", sanitize_block_doc(&ty.doc)).unwrap();
            writeln!(out, "data class {}(", ty.name).unwrap();
            let mut enc_parts = Vec::new();
            let mut dec_parts = Vec::new();
            for (idx, field) in ty.fields.iter().enumerate() {
                let parsed = parse_lattice("kotlin", &field.ty)?;
                let comma = if idx + 1 < ty.fields.len() { "," } else { "" };
                let prop = self.ident(Name::Field {
                    owner: &ty.name,
                    field: &field.name,
                });
                writeln!(out, "    val {prop}: {}{comma}", map_kotlin_type(&parsed)).unwrap();
                // `this.` keeps a field named like a lambda parameter (`it`, `v`) unambiguous.
                // Parenthesized: infix `to` binds tighter than the `?:` an `Option` encodes to.
                enc_parts.push(format!(
                    "{:?} to ({})",
                    field.name,
                    kt_encode_expr(&parsed, &format!("this.{prop}"))
                ));
                let raw_access = if matches!(parsed, LatticeType::Option(_)) {
                    format!("obj.opt({:?})", field.name)
                } else {
                    format!("obj.req({:?})", field.name)
                };
                dec_parts.push(format!(
                    "            {prop} = {}",
                    kt_decode_expr(&parsed, &raw_access)
                ));
            }
            writeln!(out, ") {{").unwrap();
            writeln!(
                out,
                "    internal fun toJsonVal(): JsonVal = JsonVal.Obj(linkedMapOf({}))",
                enc_parts.join(", ")
            )
            .unwrap();
            writeln!(
                out,
                "    companion object {{\n        internal fun fromJsonVal(v: JsonVal): {} {{\n            val obj = v.asObj()\n            return {}(\n{}\n            )\n        }}\n    }}\n}}\n",
                ty.name,
                ty.name,
                dec_parts.join(",\n")
            )
            .unwrap();
        }

        writeln!(
            out,
            "private fun exeName(): String =\n    if (System.getProperty(\"os.name\").lowercase().contains(\"win\")) \"$BINARY.exe\" else BINARY\n\nprivate fun resolveBin(binOverride: String?): String {{\n    if (!binOverride.isNullOrEmpty()) return binOverride\n    val env = System.getenv({ENV_BIN_VAR:?})\n    if (!env.isNullOrEmpty()) return env\n    val exe = exeName()\n    val codeDir = runCatching {{ File(PolyCoreException::class.java.protectionDomain.codeSource.location.toURI()).parentFile }}.getOrNull()\n    val bundled = codeDir?.let {{ File(File(it, \"bin\"), exe) }}\n    return if (bundled != null && bundled.exists()) bundled.path else exe\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "fun callPortRaw(port: String, payloadJson: String, binOverride: String? = null): String {{\n    val exe = resolveBin(binOverride)\n    val proc = ProcessBuilder(exe, \"call\", port, \"--json\").start()\n    val stderrFuture = CompletableFuture.supplyAsync {{ proc.errorStream.bufferedReader(StandardCharsets.UTF_8).readText().trim() }}\n    proc.outputStream.bufferedWriter(StandardCharsets.UTF_8).use {{ it.write(payloadJson) }}\n    val stdout = proc.inputStream.bufferedReader(StandardCharsets.UTF_8).readText().trim()\n    val stderr = stderrFuture.get()\n    proc.waitFor()\n    if (stdout.isEmpty()) {{\n        throw RuntimeException(stderr.ifEmpty {{ \"$BINARY exited with ${{proc.exitValue()}}\" }})\n    }}\n    return stdout\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "private fun parseEnvelopeValue(raw: String): JsonVal {{\n    val env = try {{\n        JsonParser(raw).parse().asObj()\n    }} catch (ex: Exception) {{\n        throw RuntimeException(\"$BINARY emitted invalid JSON output: ${{ex.message ?: ex}}\", ex)\n    }}\n    return when (val status = env.req(\"status\").asStr()) {{\n        \"ok\" -> env.req(\"value\")\n        \"err\" -> {{\n            val err = env.req(\"error\").asObj()\n            throw PolyCoreException(err.req(\"code\").asStr(), err.req(\"message\").asStr())\n        }}\n        else -> throw RuntimeException(\"invalid wire envelope status '$status' from $BINARY\")\n    }}\n}}\n"
        )
        .unwrap();

        for port in &ir.ports {
            writeln!(out, "/** {} */", sanitize_block_doc(&port.doc)).unwrap();
            writeln!(
                out,
                "fun {}(req: {}, binOverride: String? = null): {} {{\n    val raw = callPortRaw({:?}, req.toJsonVal().stringify(), binOverride)\n    return {}.fromJsonVal(parseEnvelopeValue(raw))\n}}\n",
                self.ident(Name::Port(&port.name)),
                port.input,
                port.output,
                port.name,
                port.output
            )
            .unwrap();
        }

        Ok(vec![GenFile::new(
            "src/main/kotlin/io/github/yrrrrrf/polycore/Generated.kt",
            out,
        )])
    }
}

fn kt_encode_expr(ty: &LatticeType, expr: &str) -> String {
    match ty {
        LatticeType::Bool => format!("JsonVal.Bool({expr})"),
        LatticeType::I8
        | LatticeType::I16
        | LatticeType::I32
        | LatticeType::U8
        | LatticeType::U16
        | LatticeType::U32 => {
            format!("JsonVal.Num({expr}.toDouble())")
        }
        LatticeType::F32 | LatticeType::F64 => format!("JsonVal.Num({expr}.toDouble())"),
        LatticeType::String => format!("JsonVal.Str({expr})"),
        LatticeType::Bytes => format!("JsonVal.Arr({expr}.map {{ JsonVal.Num(it.toDouble()) }})"),
        LatticeType::Option(inner) => {
            let inner_enc = kt_encode_expr(inner, "it");
            format!("{expr}?.let {{ {inner_enc} }} ?: JsonVal.Null")
        }
        LatticeType::Vec(inner) => {
            let inner_enc = kt_encode_expr(inner, "it");
            format!("JsonVal.Arr({expr}.map {{ {inner_enc} }})")
        }
        LatticeType::Map(val) => {
            let val_enc = kt_encode_expr(val, "v");
            format!("JsonVal.Obj({expr}.mapValues {{ (_, v) -> {val_enc} }})")
        }
        LatticeType::Named(_) => format!("{expr}.toJsonVal()"),
    }
}

fn kt_decode_expr(ty: &LatticeType, expr: &str) -> String {
    match ty {
        LatticeType::Bool => format!("{expr}.asBool()"),
        LatticeType::I8 => format!("{expr}.asNum().toInt().toByte()"),
        LatticeType::I16 => format!("{expr}.asNum().toInt().toShort()"),
        LatticeType::I32 => format!("{expr}.asNum().toInt()"),
        LatticeType::U8 => format!("{expr}.asNum().toInt().toUByte()"),
        LatticeType::U16 => format!("{expr}.asNum().toInt().toUShort()"),
        LatticeType::U32 => format!("{expr}.asNum().toLong().toUInt()"),
        LatticeType::F32 => format!("{expr}.asNum().toFloat()"),
        LatticeType::F64 => format!("{expr}.asNum()"),
        LatticeType::String => format!("{expr}.asStr()"),
        LatticeType::Bytes => format!("{expr}.asArr().map {{ it.asNum().toInt().toUByte() }}"),
        LatticeType::Option(inner) => {
            let inner_dec = kt_decode_expr(inner, "it");
            format!("{expr}.let {{ if (it is JsonVal.Null) null else {inner_dec} }}")
        }
        LatticeType::Vec(inner) => {
            let inner_dec = kt_decode_expr(inner, "it");
            format!("{expr}.asArr().map {{ {inner_dec} }}")
        }
        LatticeType::Map(val) => {
            let val_dec = kt_decode_expr(val, "v");
            format!("{expr}.asObj().entries.mapValues {{ (_, v) -> {val_dec} }}")
        }
        LatticeType::Named(name) => format!("{name}.fromJsonVal({expr})"),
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
        LatticeType::Bytes => "List<UByte>".to_owned(),
        LatticeType::Option(inner) => format!("{}?", map_kotlin_type(inner)),
        LatticeType::Vec(inner) => format!("List<{}>", map_kotlin_type(inner)),
        LatticeType::Map(val) => format!("Map<String, {}>", map_kotlin_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}

const KOTLIN_JSON_RUNTIME: &str = r#"internal sealed class JsonVal {
    data object Null : JsonVal()
    data class Bool(val v: Boolean) : JsonVal()
    data class Num(val v: Double) : JsonVal()
    data class Str(val v: String) : JsonVal()
    data class Arr(val items: List<JsonVal>) : JsonVal()
    data class Obj(val entries: Map<String, JsonVal>) : JsonVal() {
        fun req(key: String): JsonVal = entries[key] ?: throw RuntimeException("missing JSON key '$key'")
        fun opt(key: String): JsonVal = entries[key] ?: Null
    }
    fun asBool(): Boolean = (this as Bool).v
    fun asNum(): Double = (this as Num).v
    fun asStr(): String = (this as Str).v
    fun asArr(): List<JsonVal> = (this as Arr).items
    fun asObj(): Obj = this as Obj
    fun stringify(): String = when (this) {
        Null -> "null"
        is Bool -> v.toString()
        is Num -> {
            if (!v.isFinite()) throw IllegalArgumentException("non-finite float $v is outside the poly-core JSON lattice")
            if (v >= Long.MIN_VALUE.toDouble() && v < 9223372036854775808.0 && v % 1.0 == 0.0) v.toLong().toString() else v.toString()
        }
        is Str -> buildString {
            append('"')
            for (ch in v) when {
                ch == '"' -> append("\\\"")
                ch == '\\' -> append("\\\\")
                ch == '\b' -> append("\\b")
                ch == '\u000C' -> append("\\f")
                ch == '\n' -> append("\\n")
                ch == '\r' -> append("\\r")
                ch == '\t' -> append("\\t")
                ch.code < 0x20 -> append(String.format("\\u%04x", ch.code))
                else -> append(ch)
            }
            append('"')
        }
        is Arr -> items.joinToString(",", "[", "]") { it.stringify() }
        is Obj -> entries.entries.joinToString(",", "{", "}") { (k, v) -> "${Str(k).stringify()}:${v.stringify()}" }
    }
}

internal class JsonParser(private val src: String) {
    private var i = 0
    private fun ws() { while (i < src.length && src[i].isWhitespace()) i++ }
    fun parse(): JsonVal {
        ws()
        return when (src[i]) {
            '{' -> parseObj()
            '[' -> parseArr()
            '"' -> JsonVal.Str(parseStr())
            't' -> { i += 4; JsonVal.Bool(true) }
            'f' -> { i += 5; JsonVal.Bool(false) }
            'n' -> { i += 4; JsonVal.Null }
            else -> parseNum()
        }
    }
    private fun parseObj(): JsonVal.Obj {
        i++
        val map = linkedMapOf<String, JsonVal>()
        ws()
        if (src[i] == '}') { i++; return JsonVal.Obj(map) }
        while (true) {
            ws(); val k = parseStr(); ws(); i++; map[k] = parse(); ws()
            if (src[i] == '}') { i++; return JsonVal.Obj(map) }
            i++
        }
    }
    private fun parseArr(): JsonVal.Arr {
        i++
        val list = mutableListOf<JsonVal>()
        ws()
        if (src[i] == ']') { i++; return JsonVal.Arr(list) }
        while (true) {
            list.add(parse()); ws()
            if (src[i] == ']') { i++; return JsonVal.Arr(list) }
            i++
        }
    }
    private fun parseStr(): String {
        i++
        val sb = StringBuilder()
        while (src[i] != '"') {
            if (src[i] == '\\') {
                i++
                when (src[i]) {
                    '"', '\\', '/' -> sb.append(src[i])
                    'b' -> sb.append('\b')
                    'f' -> sb.append('\u000C')
                    'n' -> sb.append('\n')
                    'r' -> sb.append('\r')
                    't' -> sb.append('\t')
                    'u' -> { sb.append(src.substring(i + 1, i + 5).toInt(16).toChar()); i += 4 }
                    else -> throw IllegalArgumentException("invalid JSON escape \\${src[i]}")
                }
            } else sb.append(src[i])
            i++
        }
        i++
        return sb.toString()
    }
    private fun parseNum(): JsonVal.Num {
        val start = i
        while (i < src.length && src[i] in "-0123456789.eE+") i++
        return JsonVal.Num(src.substring(start, i).toDouble())
    }
}
"#;

#[cfg(test)]
mod tests {
    use poly_contract::{EmitCx, Target, fixture};

    use super::*;

    #[test]
    fn emits_compound_types_and_harness() {
        let files = Kotlin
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
        let kt = file("src/main/kotlin/io/github/yrrrrrf/polycore/Generated.kt");
        assert!(kt.contains("Meta.fromJsonVal("));
        assert!(kt.contains("obj.opt(\"note\")"));
    }

    #[test]
    fn escapes_keywords_but_keeps_wire_keys() {
        let manifest = fixture::keywords();
        poly_contract::naming::check(&Kotlin, &manifest).unwrap();
        let files = Kotlin.emit(&manifest, &EmitCx::default()).unwrap();
        let kt = &files[0].content;
        assert!(kt.contains("    val `is`: Boolean,"), "{kt}");
        assert!(kt.contains("\"is\" to (JsonVal.Bool(this.`is`))"), "{kt}");
        assert!(kt.contains("`is` = obj.req(\"is\").asBool()"), "{kt}");
        assert!(
            kt.contains("\"object\" to (this.`object`?.let { it.toJsonVal() } ?: JsonVal.Null)"),
            "{kt}"
        );
        assert!(
            kt.contains("`object` = obj.opt(\"object\").let { if (it is JsonVal.Null) null else Inner.fromJsonVal(it) }"),
            "{kt}"
        );
        assert!(kt.contains("fun `return`(req: Query"), "{kt}");
    }
}
