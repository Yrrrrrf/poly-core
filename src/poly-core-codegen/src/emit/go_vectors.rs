//! Generates `dist/go/vectors_dispatch_gen_test.go` from `ports.json` so Go parity
//! dispatches every port automatically with zero hardcoded `"add"` checks.

use std::fmt::Write as _;

use poly_core_ir::IrManifest;

use crate::emit::common::{GENERATED_NOTICE, to_pascal};
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct GoVectorsGenerator;

impl Generator for GoVectorsGenerator {
    fn name(&self) -> &'static str {
        "go-vectors"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(out, "package polycore\n").unwrap();
        writeln!(out, "import (\n\t\"encoding/json\"\n\t\"fmt\"\n)\n").unwrap();
        writeln!(
            out,
            "func dispatchVectorPort(port string, rawInput json.RawMessage, bin string) (json.RawMessage, error) {{\n\tswitch port {{"
        )
        .unwrap();

        for port in &ir.ports {
            let fn_name = to_pascal(&port.name);
            writeln!(
                out,
                "\tcase {:?}:\n\t\tvar req {}\n\t\tif err := json.Unmarshal(rawInput, &req); err != nil {{\n\t\t\treturn nil, err\n\t\t}}\n\t\tresp, err := {fn_name}(req, bin)\n\t\tif err != nil {{\n\t\t\treturn nil, err\n\t\t}}\n\t\treturn json.Marshal(resp)",
                port.name, port.input
            )
            .unwrap();
        }

        writeln!(
            out,
            "\tdefault:\n\t\treturn nil, fmt.Errorf(\"unknown port in vector: %s\", port)\n\t}}\n}}"
        )
        .unwrap();

        Ok(vec![GeneratedFile {
            path: "dist/go/vectors_dispatch_gen_test.go".to_owned(),
            content: out,
        }])
    }
}
