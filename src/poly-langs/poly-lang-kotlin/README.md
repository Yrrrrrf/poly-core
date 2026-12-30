# poly-lang-kotlin

The Kotlin target of [poly-core](https://github.com/Yrrrrrf/poly-core): implements `poly_contract::Target` for the exe lane.

Zero-dependency JVM shim with its own RFC 8259 encoder/parser. No parity harness yet.

Hand-written support files live in `templates/` and are emitted verbatim, so everything under `dist/` is generated and checked by `poly gen --check`.
