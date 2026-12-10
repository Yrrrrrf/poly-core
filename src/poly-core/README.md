# poly-core

The per-language faces of the [polyglot-core](https://github.com/Yrrrrrf/poly-core) framework.

[![GitHub: poly-core](https://img.shields.io/badge/GitHub-poly--core-181717?logo=github)](https://github.com/Yrrrrrf/poly-core/tree/main/src/poly-core)

Where [`core`](../core) is the single, language-agnostic engine, `poly-core` exposes the Rust-native `prelude` and mutually exclusive cfg-gated in-process faces (`wasm` generated from `ports.json`; `python` and `uniffi` planned).

## Usage

```rust
use poly_core::prelude::*;
```

In-process faces are mutually exclusive (`compile_error!` if combined) — enable at most one per build:

```bash
cargo check -p poly-core --features wasm
```
