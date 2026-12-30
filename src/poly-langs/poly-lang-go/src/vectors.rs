//! `vectors_dispatch_gen_test.go`: routes each vector to its typed port function, generated
//! from the manifest so no port name is written by hand.

use std::fmt::Write as _;

use poly_contract::emit::GENERATED_NOTICE;
use poly_contract::{Manifest, Name, Target};

use crate::Go;

pub(crate) fn dispatcher(ir: &Manifest) -> String {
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
        let fn_name = Go.ident(Name::Port(&port.name));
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

    out
}
