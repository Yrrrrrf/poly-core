//! `poly-core-codegen` — plain, unit-testable code generator over `ports.json`.

pub mod emit;
pub mod generator;
pub mod ir;

pub use generator::{CodegenError, GeneratedFile, Generator};
pub use ir::{FieldDef, IrManifest, PortDef, TypeDef};

use emit::{python::PythonShimGenerator, ts::TsShimGenerator};

/// Returns all registered target generators.
pub fn all_generators() -> Vec<Box<dyn Generator>> {
    vec![Box::new(TsShimGenerator), Box::new(PythonShimGenerator)]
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
    fn generates_ts_and_python_shims() {
        let files = generate_all(&sample_ir()).unwrap();
        assert_eq!(files.len(), 2);
        assert!(files[0].path.ends_with("generated.ts"));
        assert!(files[0].content.contains("export function add("));
        assert!(files[1].path.ends_with("_generated.py"));
        assert!(files[1].content.contains("def add(req: AddRequest"));
    }
}
