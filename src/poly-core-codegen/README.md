# poly-core-codegen

Pure, synchronous face and subprocess shim generator for [poly-core](https://github.com/Yrrrrrf/poly-core).

Reads `ports.json` (exported by `poly ir`) and emits target language bindings via the `Generator` trait. Plain library crate — unit-testable without invoking `rustc` or proc-macros.
