//! Zero-dependency, AOT-friendly C# (.NET) subprocess shim emitter with full typed port methods.

use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, to_pascal};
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
        writeln!(out, "using System.Text.Json;").unwrap();
        writeln!(out, "using System.Text.Json.Serialization;").unwrap();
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
            writeln!(out, "/// <summary>{}</summary>", ty.doc).unwrap();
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

        writeln!(
            out,
            "public static class PolyCoreClient\n{{\n    public const string Binary = {:?};\n\n    private static string ResolveBin(string? binOverride)\n    {{\n        if (!string.IsNullOrEmpty(binOverride)) return binOverride;\n        var env = Environment.GetEnvironmentVariable({ENV_BIN_VAR:?});\n        if (!string.IsNullOrEmpty(env)) return env;\n        var bundled = Path.Combine(AppContext.BaseDirectory, \"runtimes\", \"linux-x64\", \"native\", Binary);\n        return File.Exists(bundled) ? bundled : Binary;\n    }}\n\n    private static TResp CallPort<TReq, TResp>(string port, TReq req, string? binOverride = null)\n    {{\n        var exe = ResolveBin(binOverride);\n        var psi = new ProcessStartInfo(exe)\n        {{\n            RedirectStandardInput = true,\n            RedirectStandardOutput = true,\n            RedirectStandardError = true,\n            UseShellExecute = false,\n        }};\n        psi.ArgumentList.Add(\"call\");\n        psi.ArgumentList.Add(port);\n        psi.ArgumentList.Add(\"--json\");\n        using var proc = Process.Start(psi) ?? throw new InvalidOperationException($\"failed to start {{Binary}}\");\n        var stderrTask = Task.Run(() => proc.StandardError.ReadToEnd());\n        proc.StandardInput.Write(JsonSerializer.Serialize(req));\n        proc.StandardInput.Close();\n        var stdout = proc.StandardOutput.ReadToEnd().Trim();\n        var stderr = stderrTask.GetAwaiter().GetResult().Trim();\n        proc.WaitForExit();\n        if (string.IsNullOrEmpty(stdout))\n        {{\n            throw new InvalidOperationException(string.IsNullOrEmpty(stderr) ? $\"{{Binary}} exited with {{proc.ExitCode}}\" : stderr);\n        }}\n        var env = JsonSerializer.Deserialize<WireEnvelope<TResp>>(stdout)\n            ?? throw new InvalidOperationException($\"invalid wire envelope from {{Binary}}\");\n        if (env.Status == \"ok\" && env.Value is not null) return env.Value;\n        if (env.Status == \"err\" && env.Error is not null) throw new PolyCoreException(env.Error.Code, env.Error.Message);\n        throw new InvalidOperationException($\"invalid wire envelope status '{{env.Status}}' from {{Binary}}\");\n    }}",
            ir.binary
        )
        .unwrap();

        for port in &ir.ports {
            let method = to_pascal(&port.name);
            writeln!(out).unwrap();
            writeln!(out, "    /// <summary>{}</summary>", port.doc).unwrap();
            writeln!(
                out,
                "    public static {} {}({} req, string? binOverride = null) =>\n        CallPort<{}, {}>({:?}, req, binOverride);",
                port.output, method, port.input, port.input, port.output, port.name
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
        LatticeType::Bytes => "byte[]".to_owned(),
        LatticeType::Option(inner) => format!("{}?", map_csharp_type(inner)),
        LatticeType::Vec(inner) => format!("List<{}>", map_csharp_type(inner)),
        LatticeType::Map(val) => format!("Dictionary<string, {}>", map_csharp_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}
