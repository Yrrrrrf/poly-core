//! C# (.NET) target: a zero-dependency, NativeAOT-safe exe-lane shim, its projects, and
//! the parity harness.
//!
//! - Uses `List<byte>` for `Vec<u8>` (matches Rust JSON number arrays `[0, 1, 255]`)
//! - Emits `[JsonSerializable]` `JsonSerializerContext` for `PublishAot=true`
//! - Dynamic RID binary resolution + UTF-8 stdio + concurrent stderr draining

use std::collections::HashSet;
use std::fmt::Write as _;

mod vectors;

use poly_contract::emit::{
    ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, sanitize_xml_doc, to_pascal,
};
use poly_contract::naming::suffix_escape;
use poly_contract::{
    EmitCx, GenError, GenFile, LatticeType, Manifest, Name, Parity, Reserved, Target,
};

/// Type names already used inside `namespace PolyCore`: the generated runtime, the test
/// project, `JsonSerializerContext` members (one property per type), BCL types the
/// generated code names unqualified (a record would shadow them), and keywords.
const RESERVED_TYPES: &[&str] = &[
    "PolyCoreException",
    "WireErrorPayload",
    "WireEnvelope",
    "PolyCoreJsonContext",
    "PolyCoreClient",
    "VectorsDispatch",
    "Program",
    "Default",
    "Options",
    "GeneratedSerializerOptions",
    "GetTypeInfo",
    "AppContext",
    "Console",
    "Dictionary",
    "Directory",
    "Encoding",
    "Environment",
    "Exception",
    "File",
    "InvalidOperationException",
    "JsonDocument",
    "JsonException",
    "JsonNode",
    "JsonObject",
    "JsonPropertyName",
    "JsonSerializable",
    "JsonSerializer",
    "JsonSerializerContext",
    "JsonTypeInfo",
    "List",
    "OperatingSystem",
    "Path",
    "Process",
    "ProcessStartInfo",
    "RuntimeInformation",
    "String",
    "StringComparer",
    "Task",
    "UTF8Encoding",
    "Object",
    "System",
    "abstract",
    "as",
    "base",
    "bool",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "checked",
    "class",
    "const",
    "continue",
    "decimal",
    "default",
    "delegate",
    "do",
    "double",
    "dynamic",
    "else",
    "enum",
    "event",
    "explicit",
    "extern",
    "false",
    "finally",
    "fixed",
    "float",
    "for",
    "foreach",
    "goto",
    "if",
    "implicit",
    "in",
    "int",
    "interface",
    "internal",
    "is",
    "lock",
    "long",
    "namespace",
    "new",
    "null",
    "object",
    "operator",
    "out",
    "override",
    "params",
    "private",
    "protected",
    "public",
    "readonly",
    "record",
    "ref",
    "return",
    "sbyte",
    "sealed",
    "short",
    "sizeof",
    "stackalloc",
    "static",
    "string",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "uint",
    "ulong",
    "unchecked",
    "unsafe",
    "ushort",
    "using",
    "var",
    "virtual",
    "void",
    "volatile",
    "while",
];

/// Members of `static class PolyCoreClient` besides the port methods, and `object`'s.
const RESERVED_PORTS: &[&str] = &[
    "Binary",
    "ExeName",
    "ResolveBin",
    "CallPort",
    "PolyCoreClient",
    "Equals",
    "GetHashCode",
    "ToString",
    "GetType",
    "ReferenceEquals",
    "MemberwiseClone",
    "Finalize",
];

/// Members every `record` already has; a property with one of these names gets a `_`.
const RECORD_MEMBERS: &[&str] = &[
    "EqualityContract",
    "Equals",
    "GetHashCode",
    "ToString",
    "GetType",
    "Deconstruct",
    "PrintMembers",
    "MemberwiseClone",
    "Finalize",
];

const PROJECT: &str = include_str!("../templates/PolyCore.csproj");
const TESTS_PROJECT: &str = include_str!("../templates/PolyCore.Tests.csproj");
const TESTS_PROGRAM: &str = include_str!("../templates/Program.cs");

pub struct CSharp;

impl Target for CSharp {
    fn id(&self) -> &'static str {
        "csharp"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["cs", "dotnet", "c#"]
    }

    fn label(&self) -> &'static str {
        "C# (.NET)"
    }

    fn default_dir(&self) -> &'static str {
        "dotnet"
    }

    fn type_name(&self, ty: &LatticeType) -> String {
        map_csharp_type(ty)
    }

    /// Records keep their name; properties and methods become PascalCase. A property
    /// named like its record (CS0542) or a built-in record member gets a `_` suffix;
    /// `JsonPropertyName` keeps the wire key.
    fn ident(&self, name: Name<'_>) -> String {
        match name {
            Name::Type(ty) => ty.to_owned(),
            Name::Field { owner, field } => {
                let mut taken = RECORD_MEMBERS.to_vec();
                taken.push(owner);
                suffix_escape(&to_pascal(field), &taken)
            }
            Name::Port(port) => to_pascal(port),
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
            runners: &[&[
                "dotnet",
                "run",
                "--project",
                "PolyCore.Tests/PolyCore.Tests.csproj",
                "--verbosity",
                "quiet",
            ]],
            env: &[("DOTNET_NOLOGO", "1"), ("DOTNET_CLI_TELEMETRY_OPTOUT", "1")],
        })
    }

    fn emit(&self, ir: &Manifest, _cx: &EmitCx) -> Result<Vec<GenFile>, GenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(out, "#nullable enable\n").unwrap();
        writeln!(out, "using System;").unwrap();
        writeln!(out, "using System.Collections.Generic;").unwrap();
        writeln!(out, "using System.Diagnostics;").unwrap();
        writeln!(out, "using System.IO;").unwrap();
        writeln!(out, "using System.Runtime.InteropServices;").unwrap();
        writeln!(out, "using System.Text;").unwrap();
        writeln!(out, "using System.Text.Json;").unwrap();
        writeln!(out, "using System.Text.Json.Serialization;").unwrap();
        writeln!(out, "using System.Text.Json.Serialization.Metadata;").unwrap();
        writeln!(out, "using System.Threading.Tasks;\n").unwrap();
        writeln!(out, "namespace PolyCore;\n").unwrap();
        writeln!(
            out,
            "public sealed class PolyCoreException(string code, string message) : Exception(message)\n{{\n    public string Code {{ get; }} = code;\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "internal sealed record WireErrorPayload(\n    [property: JsonPropertyName(\"code\")] string Code,\n    [property: JsonPropertyName(\"message\")] string Message\n);\n"
        )
        .unwrap();
        writeln!(
            out,
            "internal sealed record WireEnvelope<T>(\n    [property: JsonPropertyName(\"status\")] string Status,\n    [property: JsonPropertyName(\"value\")] T? Value,\n    [property: JsonPropertyName(\"error\")] WireErrorPayload? Error\n);\n"
        )
        .unwrap();

        for ty in &ir.types {
            writeln!(out, "/// <summary>{}</summary>", sanitize_xml_doc(&ty.doc)).unwrap();
            writeln!(out, "public sealed record {}(", ty.name).unwrap();
            for (idx, field) in ty.fields.iter().enumerate() {
                let parsed = parse_lattice("csharp", &field.ty)?;
                let cs_name = self.ident(Name::Field {
                    owner: &ty.name,
                    field: &field.name,
                });
                let comma = if idx + 1 < ty.fields.len() { "," } else { "" };
                writeln!(
                    out,
                    "    [property: JsonPropertyName(\"{}\")] {} {}{comma}",
                    field.name,
                    map_csharp_type(&parsed),
                    cs_name
                )
                .unwrap();
            }
            writeln!(out, ");\n").unwrap();
        }

        // Source-generated JSON context for NativeAOT / PublishAot compatibility.
        for ty in &ir.types {
            writeln!(out, "[JsonSerializable(typeof({}))]", ty.name).unwrap();
        }
        let mut seen_outputs = HashSet::new();
        for port in &ir.ports {
            if seen_outputs.insert(port.output.as_str()) {
                writeln!(
                    out,
                    "[JsonSerializable(typeof(WireEnvelope<{}>))]",
                    port.output
                )
                .unwrap();
            }
        }
        writeln!(
            out,
            "internal partial class PolyCoreJsonContext : JsonSerializerContext;\n"
        )
        .unwrap();

        writeln!(
            out,
            "public static class PolyCoreClient\n{{\n    public const string Binary = {:?};\n\n    private static string ExeName() =>\n        OperatingSystem.IsWindows() ? $\"{{Binary}}.exe\" : Binary;\n\n    private static string ResolveBin(string? binOverride)\n    {{\n        if (!string.IsNullOrEmpty(binOverride)) return binOverride;\n        var env = Environment.GetEnvironmentVariable({ENV_BIN_VAR:?});\n        if (!string.IsNullOrEmpty(env)) return env;\n        var exe = ExeName();\n        var bundled = Path.Combine(AppContext.BaseDirectory, \"runtimes\", RuntimeInformation.RuntimeIdentifier, \"native\", exe);\n        return File.Exists(bundled) ? bundled : exe;\n    }}\n\n    private static TResp CallPort<TReq, TResp>(\n        string port,\n        TReq req,\n        JsonTypeInfo<TReq> reqTypeInfo,\n        JsonTypeInfo<WireEnvelope<TResp>> envTypeInfo,\n        string? binOverride = null)\n    {{\n        var exe = ResolveBin(binOverride);\n        var psi = new ProcessStartInfo(exe)\n        {{\n            RedirectStandardInput = true,\n            RedirectStandardOutput = true,\n            RedirectStandardError = true,\n            StandardInputEncoding = new UTF8Encoding(false),\n            StandardOutputEncoding = Encoding.UTF8,\n            StandardErrorEncoding = Encoding.UTF8,\n            UseShellExecute = false,\n        }};\n        psi.ArgumentList.Add(\"call\");\n        psi.ArgumentList.Add(port);\n        psi.ArgumentList.Add(\"--json\");\n        using var proc = Process.Start(psi) ?? throw new InvalidOperationException($\"failed to start {{Binary}}\");\n        var stderrTask = Task.Run(() => proc.StandardError.ReadToEnd());\n        proc.StandardInput.Write(JsonSerializer.Serialize(req, reqTypeInfo));\n        proc.StandardInput.Close();\n        var stdout = proc.StandardOutput.ReadToEnd().Trim();\n        var stderr = stderrTask.GetAwaiter().GetResult().Trim();\n        proc.WaitForExit();\n        if (string.IsNullOrEmpty(stdout))\n        {{\n            throw new InvalidOperationException(string.IsNullOrEmpty(stderr) ? $\"{{Binary}} exited with {{proc.ExitCode}}\" : stderr);\n        }}\n        WireEnvelope<TResp>? env;\n        try\n        {{\n            env = JsonSerializer.Deserialize(stdout, envTypeInfo);\n        }}\n        catch (JsonException ex)\n        {{\n            throw new InvalidOperationException($\"{{Binary}} emitted non-JSON output (exit {{proc.ExitCode}}): {{(string.IsNullOrEmpty(stderr) ? ex.Message : stderr)}}\", ex);\n        }}\n        if (env is null) throw new InvalidOperationException($\"invalid wire envelope from {{Binary}}\");\n        if (env.Status == \"ok\" && env.Value is not null) return env.Value;\n        if (env.Status == \"err\" && env.Error is not null) throw new PolyCoreException(env.Error.Code, env.Error.Message);\n        throw new InvalidOperationException($\"invalid wire envelope status '{{env.Status}}' from {{Binary}}\");\n    }}",
            ir.binary
        )
        .unwrap();

        for port in &ir.ports {
            let method = self.ident(Name::Port(&port.name));
            writeln!(out).unwrap();
            writeln!(
                out,
                "    /// <summary>{}</summary>",
                sanitize_xml_doc(&port.doc)
            )
            .unwrap();
            writeln!(
                out,
                "    public static {} {}({} req, string? binOverride = null) =>\n        CallPort({:?}, req, PolyCoreJsonContext.Default.{}, PolyCoreJsonContext.Default.WireEnvelope{}, binOverride);",
                port.output, method, port.input, port.name, port.input, port.output
            )
            .unwrap();
        }
        writeln!(out, "}}").unwrap();

        Ok(vec![
            GenFile::new("PolyCore/Generated.g.cs", out),
            GenFile::new("PolyCore/PolyCore.csproj", PROJECT),
            GenFile::new(
                "PolyCore.Tests/VectorsDispatch.g.cs",
                vectors::dispatcher(ir),
            ),
            GenFile::new("PolyCore.Tests/Program.cs", TESTS_PROGRAM),
            GenFile::new("PolyCore.Tests/PolyCore.Tests.csproj", TESTS_PROJECT),
        ])
    }
}

fn map_csharp_type(ty: &LatticeType) -> String {
    match ty {
        LatticeType::Bool => "bool".to_owned(),
        LatticeType::I8 => "sbyte".to_owned(),
        LatticeType::I16 => "short".to_owned(),
        LatticeType::I32 => "int".to_owned(),
        LatticeType::U8 => "byte".to_owned(),
        LatticeType::U16 => "ushort".to_owned(),
        LatticeType::U32 => "uint".to_owned(),
        LatticeType::F32 => "float".to_owned(),
        LatticeType::F64 => "double".to_owned(),
        LatticeType::String => "string".to_owned(),
        LatticeType::Bytes => "List<byte>".to_owned(),
        LatticeType::Option(inner) => format!("{}?", map_csharp_type(inner)),
        LatticeType::Vec(inner) => format!("List<{}>", map_csharp_type(inner)),
        LatticeType::Map(val) => format!("Dictionary<string, {}>", map_csharp_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use poly_contract::{EmitCx, Target, fixture};

    use super::*;

    #[test]
    fn emits_compound_types_and_harness() {
        let files = CSharp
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
        assert!(file("PolyCore/Generated.g.cs").contains("PolyCoreJsonContext"));
        assert!(file("PolyCore/Generated.g.cs").contains("List<byte>"));
        assert!(file("PolyCore.Tests/VectorsDispatch.g.cs").contains("\"echo\" =>"));
        assert!(file("PolyCore.Tests/Program.cs").contains("POLY_VECTORS_DIR"));
    }

    #[test]
    fn escapes_keywords_but_keeps_wire_keys() {
        let manifest = fixture::keywords();
        poly_contract::naming::check(&CSharp, &manifest).unwrap();
        let files = CSharp.emit(&manifest, &EmitCx::default()).unwrap();
        let cs: String = files.iter().map(|f| f.content.as_str()).collect();
        // CS0542: a member cannot share its record name.
        assert!(
            cs.contains("[property: JsonPropertyName(\"inner\")] int Inner_"),
            "{cs}"
        );
        assert!(
            cs.contains("[property: JsonPropertyName(\"type\")] int Type"),
            "{cs}"
        );
        assert!(cs.contains(" Return("), "{cs}");
    }
}
