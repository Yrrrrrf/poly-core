//! `PolyCore.Tests/VectorsDispatch.g.cs`: routes each vector to its typed port method,
//! generated from the manifest so no port name is written by hand.

use std::fmt::Write as _;

use poly_contract::emit::GENERATED_NOTICE;
use poly_contract::{Manifest, Name, Target};

use crate::CSharp;

pub(crate) fn dispatcher(ir: &Manifest) -> String {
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
        let method = CSharp.ident(Name::Port(&port.name));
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

    out
}
