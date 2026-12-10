//! `poly-core-codegen` — plain, unit-testable code generator over `ports.json`.

pub mod emit;
pub mod generator;

pub use generator::{CodegenError, GeneratedFile, Generator};
pub use poly_core_ir::{FieldDef, IrManifest, LatticeType, PortDef, TypeDef};

use emit::{
    csharp::CSharpShimGenerator, csharp_vectors::CSharpVectorsGenerator, go::GoShimGenerator,
    go_vectors::GoVectorsGenerator, kotlin::KotlinShimGenerator, python::PythonShimGenerator,
    ts::TsShimGenerator, wasm::WasmFaceGenerator,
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
        Box::new(CSharpVectorsGenerator),
        Box::new(WasmFaceGenerator),
    ]
}

/// Validate `ir` and run every registered generator over it.
pub fn generate_all(ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
    ir.validate().map_err(CodegenError::InvalidIr)?;
    let mut files = Vec::new();
    for generator in all_generators() {
        files.extend(generator.generate(ir)?);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound_ir() -> IrManifest {
        IrManifest {
            schema_version: 1,
            package: "polyglot-core".to_owned(),
            version: "0.0.2".to_owned(),
            binary: "polyc".to_owned(),
            types: vec![
                TypeDef {
                    name: "Meta".to_owned(),
                    doc: "Nested meta <tag> & */ \"\"\"".to_owned(),
                    fields: vec![
                        FieldDef {
                            name: "label".to_owned(),
                            ty: "String".to_owned(),
                        },
                        FieldDef {
                            name: "enabled".to_owned(),
                            ty: "bool".to_owned(),
                        },
                    ],
                },
                TypeDef {
                    name: "EchoRequest".to_owned(),
                    doc: "Compound request".to_owned(),
                    fields: vec![
                        FieldDef {
                            name: "note".to_owned(),
                            ty: "Option<String>".to_owned(),
                        },
                        FieldDef {
                            name: "bytes".to_owned(),
                            ty: "Vec<u8>".to_owned(),
                        },
                        FieldDef {
                            name: "scores".to_owned(),
                            ty: "HashMap<String, i32>".to_owned(),
                        },
                        FieldDef {
                            name: "meta".to_owned(),
                            ty: "Meta".to_owned(),
                        },
                    ],
                },
            ],
            ports: vec![PortDef {
                name: "echo".to_owned(),
                doc: "Echo compound payload.".to_owned(),
                input: "EchoRequest".to_owned(),
                output: "EchoRequest".to_owned(),
                error: "CoreError".to_owned(),
            }],
        }
    }

    #[test]
    fn generates_compound_types_for_every_target() {
        let files = generate_all(&compound_ir()).unwrap();
        let by_suffix = |suffix: &str| {
            files
                .iter()
                .find(|f| f.path.ends_with(suffix))
                .unwrap_or_else(|| panic!("missing generated file ending with {suffix}"))
        };

        assert!(
            by_suffix("generated.ts")
                .content
                .contains("export function echo(")
        );
        assert!(
            by_suffix("_generated.py")
                .content
                .contains("Meta._from_wire(")
        );
        assert!(by_suffix("generated.go").content.contains("ByteArray"));
        assert!(
            by_suffix("vectors_dispatch_gen_test.go")
                .content
                .contains("case \"echo\":")
        );
        assert!(
            by_suffix("Generated.kt")
                .content
                .contains("Meta.fromJsonVal(")
        );
        assert!(
            by_suffix("Generated.g.cs")
                .content
                .contains("PolyCoreJsonContext")
        );
        assert!(by_suffix("Generated.g.cs").content.contains("List<byte>"));
        assert!(
            by_suffix("VectorsDispatch.g.cs")
                .content
                .contains("\"echo\" =>")
        );
        assert!(
            by_suffix("face/wasm.rs")
                .content
                .contains("json_compatible()")
        );
    }

    #[test]
    fn rejects_dangling_type_reference() {
        let mut ir = compound_ir();
        ir.ports[0].output = "DoesNotExist".to_owned();
        assert!(generate_all(&ir).is_err());
    }
}
