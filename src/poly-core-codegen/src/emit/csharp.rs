//! Zero-dependency, NativeAOT-safe C# (.NET) subprocess shim emitter:
//! - Uses `List<byte>` for `Vec<u8>` (matches Rust JSON number arrays `[0, 1, 255]`)
//! - Emits `[JsonSerializable]` `JsonSerializerContext` for `PublishAot=true`
//! - Dynamic RID binary resolution + UTF-8 stdio + concurrent stderr draining

use std::collections::HashSet;
use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{
    ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, sanitize_xml_doc, to_pascal,
};
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct CSharpShimGenerator;

impl Generator for CSharpShimGenerator {
    fn name(&self) -> &'static str {
        "csharp"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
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
                let cs_name = to_pascal(&field.name);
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
            let method = to_pascal(&port.name);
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

        Ok(vec![GeneratedFile {
            path: "dist/dotnet/PolyCore/Generated.g.cs".to_owned(),
            content: out,
        }])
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
