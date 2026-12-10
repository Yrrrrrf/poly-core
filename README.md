<h1 align="center">
  <div align="center">polyglot-core</div>
</h1>

<div align="center">

[![GitHub: Repo](https://img.shields.io/badge/github-Yrrrrrf%2Fpoly--core-58A6FF?&logo=github)](https://github.com/Yrrrrrf/poly-core)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow)](./LICENSE)

</div>

> One logic. A thousand faces.

`polyglot-core` writes the hard logic once, in Rust, and gives every language a thin face over it. There is exactly one place logic lives — the core. Everything else is a mechanical wrapper: take input, hand it to the core, hand the answer back. A wrapper that contains a decision is a bug, not a feature.

## 🚦 Getting Started

### Build & verify the workspace

```bash
just ci
```

### Use it as a Rust library

```rust
use poly_core::prelude::*;
```

## Workspace Architecture (`v0.0.2`)

| Crate | Responsibility | Consumes |
|---|---|---|
| [`src/poly-core-ir`](./src/poly-core-ir) | Shared IR manifest (`ports.json`) and recursive `LatticeType` AST. | Nothing in this repo (`serde` only). |
| [`src/core`](./src/core) (`polyglot-core`) | The engine — pure, stateless domain logic, `#[derive(Wire)]` contract, concrete `CoreError`, `declare_ports!`. | `poly-core-ir`, `poly-core-macros` |
| [`src/poly-core-macros`](./src/poly-core-macros) | Proc-macros — compile-time Type Lattice validation (`#[port]`, `#[derive(Wire)]`), never domain logic. | Nothing in this repo. |
| [`src/poly-core-codegen`](./src/poly-core-codegen) | Pure, unit-testable generator — validates `ports.json`, emits 5 shims, WASM face, and parity dispatchers. | `poly-core-ir` |
| [`src/poly-core`](./src/poly-core) | The faces — Rust-native `prelude` + mutually exclusive cfg-gated in-process faces (`wasm`, future `python`/`uniffi`). | `polyglot-core` |
| [`src/poly-cli`](./src/poly-cli) | `polyc` (universal subprocess runtime, the only crate with `miette/fancy`) and `poly` (`ir`/`gen` dev tool). | `polyglot-core`, `poly-core-codegen` |

## Directory Structure

```text
poly-core/
├── Cargo.toml                 # workspace manifest (axion-style centralized deps & profiles)
├── justfile                   # command runner front door (`just ci`)
├── ports.json                 # committed IR exported by `just ports`
├── vectors/                   # parity vectors (input/ + expected/) replayed against every face
├── dist/                      # generated shims & harnesses (typescript, python, go, kotlin, dotnet)
├── docs/
│   ├── MANIFEST.md            # the why
│   ├── architecture.html      # the target architecture
│   └── polyglot-lang-map.html
├── scripts/                   # modular justfiles + parity.nu + native.nu + pack.nu
└── src/
    ├── poly-core-ir/          # pkg poly-core-ir (shared IR + LatticeType AST)
    ├── core/                  # pkg polyglot-core
    ├── poly-core-macros/      # pkg poly-core-macros (+ 8 trybuild UI tests)
    ├── poly-core-codegen/     # pkg poly-core-codegen
    ├── poly-core/             # pkg poly-core (prelude + generated face/wasm.rs)
    └── poly-cli/              # pkg poly-cli (bins: polyc, poly)
```

## Features

### Current (`v0.0.2`)
- [x] Workspace aligned with `axion` (`[workspace.package]`, `[workspace.dependencies]`, `[profile.dist]`)
- [x] Shared `poly-core-ir` + `#[derive(Wire)]` + `declare_ports!` single-table registration
- [x] Compile-time Type Lattice validation in `#[port]` & `#[derive(Wire)]` with `trybuild` UI tests
- [x] `poly-core-codegen` emitting **5 subprocess shims** (TypeScript, Python, Go, Kotlin, NativeAOT C#), **generated `wasm` face**, and **Go/C# parity dispatchers**
- [x] `poly-cli` (`polyc` universal subprocess floor + `poly ir/gen --check` drift gate)
- [x] Containerized portable build (`scripts/native.nu`) & 5-ecosystem packager (`scripts/pack.nu`)
- [x] Live parity vectors (`vectors/`, including compound lattice types) replayed against **raw Rust, `polyc`, TypeScript (`bun`), Go (`go test`), and C# (`dotnet run`)**

### Planned
- [ ] In-process `pyo3` and `uniffi` faces (Python, Go, Kotlin, Swift)
- [ ] `wasm32-unknown-unknown` parity replay in `scripts/parity.nu`
- [ ] Port glyph's real lex → parse → analyze → encode pipeline into `core`

See [`docs/MANIFEST.md`](./docs/MANIFEST.md) for the why, and [`docs/architecture.html`](./docs/architecture.html) for the target architecture.

## 📄 License

This project is licensed under the [**MIT License**](./LICENSE).
