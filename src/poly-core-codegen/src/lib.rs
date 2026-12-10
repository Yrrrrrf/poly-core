//! `poly-core-codegen` — plain, unit-testable code generator over `ports.json`.

pub mod emit;
pub mod generator;

pub use generator::{CodegenError, GeneratedFile, Generator};
pub use poly_core_ir::{FieldDef, IrManifest, LatticeType, PortDef, TypeDef};

use emit::{
    csharp::CSharpShimGenerator, go::GoShimGenerator, go_vectors::GoVectorsGenerator,
    kotlin::KotlinShimGenerator, python::PythonShimGenerator, ts::TsShimGenerator,
    wasm::WasmFaceGenerator,
};

/// Returns all registered target generators.
pub fn all_generators() -> Vec<Box<dyn Generator>> {
    vec![
        Box::new(TsShimGenerator),
        Box::new(PythonShimGenerator),
        Box::new(GoShimGenerator),
        Box::new(GoVectorsGenerator),
        Box::new(KotlinShimGenerator),
        Box::new(CSharpShimGenerator),
        Box::new(WasmFaceGenerator),
    ]
}

/// Run every registered generator over `ir`.
pub fn generate_all(ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
    let mut files = Vec::new();
    for generator in all_generators() {
        files.extend(generator.generate(ir)?);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ir() -> IrManifest {
        IrManifest {
            schema_version: 1,
            package: "polyglot-core".to_owned(),
            version: "0.0.2".to_owned(),
            binary: "polyc".to_owned(),
            types: vec![
                TypeDef {
                    name: "AddRequest".to_owned(),
                    doc: "Input".to_owned(),
                    fields: vec![
                        FieldDef {
                            name: "left".to_owned(),
                            ty: "i32".to_owned(),
                        },
                        FieldDef {
                            name: "right".to_owned(),
                            ty: "i32".to_owned(),
                        },
                    ],
                },
                TypeDef {
                    name: "AddResponse".to_owned(),
                    doc: "Output".to_owned(),
                    fields: vec![FieldDef {
                        name: "sum".to_owned(),
                        ty: "i32".to_owned(),
                    }],
                },
            ],
            ports: vec![PortDef {
                name: "add".to_owned(),
                doc: "Add two numbers.".to_owned(),
                input: "AddRequest".to_owned(),
                output: "AddResponse".to_owned(),
                error: "CoreError".to_owned(),
            }],
        }
    }

    #[test]
    fn generates_typed_ports_for_every_target() {
        let files = generate_all(&sample_ir()).unwrap();
        let by_suffix = |suffix: &str| {
            files
                .iter()
                .find(|f| f.path.ends_with(suffix))
                .unwrap_or_else(|| panic!("missing generated file ending with {suffix}"))
        };

        assert!(
            by_suffix("generated.ts")
                .content
                .contains("export function add(")
        );
        assert!(
            by_suffix("_generated.py")
                .content
                .contains("def add(req: AddRequest")
        );
        assert!(
            by_suffix("generated.go")
                .content
                .contains("func Add(req AddRequest")
        );
        assert!(
            by_suffix("vectors_dispatch_gen_test.go")
                .content
                .contains("case \"add\":")
        );
        assert!(
            by_suffix("Generated.kt")
                .content
                .contains("fun add(req: AddRequest")
        );
        assert!(
            by_suffix("Generated.g.cs")
                .content
                .contains("public static AddResponse Add(")
        );
        assert!(
            by_suffix("face/wasm.rs")
                .content
                .contains("pub fn add(req: JsValue)")
        );
    }
}
