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
| [`src/core`](./src/core) (`polyglot-core`) | The engine — pure, stateless domain logic, frozen wire contract, concrete `CoreError`, static IR export. | `poly-core-macros` |
| [`src/poly-core-macros`](./src/poly-core-macros) | Proc-macros — compile-time Type Lattice validation (`#[port]`), never domain logic. | Nothing in this repo. |
| [`src/poly-core-codegen`](./src/poly-core-codegen) | Pure, unit-testable generator — reads `ports.json`, emits target shims & faces. | Nothing in this repo. |
| [`src/poly-core`](./src/poly-core) | The faces — Rust-native `prelude` + future cfg-gated in-process faces (`wasm`, `python`, `uniffi`). | `polyglot-core` |
| [`src/poly-cli`](./src/poly-cli) | `polyc` (universal subprocess runtime, the only crate with `miette/fancy`) and `poly` (`ir`/`gen` dev tool). | `polyglot-core`, `poly-core-codegen` |

## Directory Structure

```text
poly-core/
├── Cargo.toml                 # workspace manifest (axion-style centralized deps & profiles)
├── justfile                   # command runner front door (`just ci`)
├── ports.json                 # committed IR exported by `just ports`
├── vectors/                   # parity vectors (input/ + expected/) replayed against every face
├── dist/                      # generated zero-dep subprocess shims (typescript, python, ...)
├── docs/
│   ├── MANIFEST.md            # the why
│   ├── architecture.html      # the target architecture
│   └── polyglot-lang-map.html
├── scripts/                   # modular justfiles + parity.nu
└── src/
    ├── core/                  # pkg polyglot-core
    ├── poly-core-macros/      # pkg poly-core-macros (+ trybuild UI tests)
    ├── poly-core-codegen/     # pkg poly-core-codegen
    ├── poly-core/             # pkg poly-core (prelude + in-process faces)
    └── poly-cli/              # pkg poly-cli (bins: polyc, poly)
```

## Features

### Current (`v0.0.2`)
- [x] Workspace scaffold aligned with `axion` (`[workspace.package]`, `[workspace.dependencies]`, `[profile.dist]`)
- [x] Pure, stateless wire contract (`AddRequest`/`AddResponse`) + concrete `CoreError` (`miette` without `fancy`)
- [x] Compile-time Type Lattice validation in `#[port]` with `trybuild` UI tests
- [x] Static IR export (`ports.json`) + `poly-core-codegen` (`typescript` & `python` subprocess shims)
- [x] `poly-cli` (`polyc` universal subprocess floor + `poly ir/gen --check` drift gate)
- [x] Parity vectors (`vectors/`) replayed against both raw Rust and `polyc` (`just parity`)

### Planned
- [ ] `poly-core` WASM face (`wasm-bindgen`)
- [ ] Portable container builds (`scripts/native.nu`) & 5-ecosystem packagers (`scripts/pack.nu`)
- [ ] In-process `pyo3` and `uniffi` faces (Go, Kotlin, Swift)
- [ ] Port glyph's real lex → parse → analyze → encode pipeline into `core`

See [`docs/MANIFEST.md`](./docs/MANIFEST.md) for the why, and [`docs/architecture.html`](./docs/architecture.html) for the target architecture.

## 📄 License

This project is licensed under the [**MIT License**](./LICENSE).
