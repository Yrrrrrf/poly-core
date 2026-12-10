# poly-core-ir

Shared, minimal IR schema (`IrManifest`, `TypeDef`, `FieldDef`, `PortDef`) and parsed `LatticeType` AST for [poly-core](https://github.com/Yrrrrrf/poly-core).

Depends only on `serde` so both `polyglot-core` (IR export) and `poly-core-codegen` (target emitters) share a single compile-time contract for `ports.json`.
