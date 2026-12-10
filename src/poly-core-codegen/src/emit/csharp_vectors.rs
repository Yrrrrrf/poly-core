//! Generates `dist/dotnet/PolyCore.Tests/VectorsDispatch.g.cs` from `ports.json`
//! so C# parity dispatches every port automatically with zero hardcoded port names.

use std::fmt::Write as _;

use poly_core_ir::IrManifest;

use crate::emit::common::{GENERATED_NOTICE, to_pascal};
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct CSharpVectorsGenerator;

impl Generator for CSharpVectorsGenerator {
    fn name(&self) -> &'static str {
        "csharp-vectors"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(out, "#nullable enable\n").unwrap();
        writeln!(out, "using System;").unwrap();
        writeln!(out, "using System.Text.Json;\n").unwrap();
        writeln!(out, "namespace PolyCore.Tests;\n").unwrap();
        writeln!(
            out,
            "internal static class VectorsDispatch\n{{\n    public static string Dispatch(string port, string inputJson, string bin)\n    {{\n        return port switch\n        {{"
        )
        .unwrap();

        for port in &ir.ports {
            let method = to_pascal(&port.name);
            writeln!(
                out,
                "            {:?} => JsonSerializer.Serialize(PolyCoreClient.{method}(JsonSerializer.Deserialize(inputJson, PolyCoreJsonContext.Default.{})!, bin), PolyCoreJsonContext.Default.{}),",
                port.name, port.input, port.output
            )
            .unwrap();
        }

        writeln!(
            out,
            "            _ => throw new InvalidOperationException($\"unknown port in vector: {{port}}\"),\n        }};\n    }}\n}}"
        )
        .unwrap();

        Ok(vec![GeneratedFile {
            path: "dist/dotnet/PolyCore.Tests/VectorsDispatch.g.cs".to_owned(),
            content: out,
        }])
    }
}
