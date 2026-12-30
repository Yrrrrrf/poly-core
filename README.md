<h1 align="center">
  <div align="center">poly-core</div>
</h1>

<div align="center">

[![GitHub: Repo](https://img.shields.io/badge/github-Yrrrrrf%2Fpoly--core-58A6FF?&logo=github)](https://github.com/Yrrrrrf/poly-core)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow)](./LICENSE)

</div>

> One logic. A thousand faces.

`poly-core` writes the hard logic once, in Rust, and gives every language a thin face over it. There is exactly one place logic lives — your cargo crate. Everything else is a mechanical wrapper: take input, hand it to the core, hand the answer back. A wrapper that contains a decision is a bug, not a feature.

## 🚦 Getting Started

### Build & verify the workspace

```bash
just ci
```

### Serve a cargo crate to every language

```rust
use poly_core::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Wire)]
pub struct AddRequest { pub left: i32, pub right: i32 }
// ... AddResponse, MyError (miette::Diagnostic)

#[port]
pub fn add(req: AddRequest) -> Result<AddResponse, MyError> { /* pure logic */ }

ports! { types: [AddRequest, AddResponse], ports: [add] }
```

```rust
// src/bin/<exe>.rs — the executable every exe-lane target spawns
fn main() -> std::process::ExitCode {
    poly_core::runtime::cli::run(&my_crate::registry(), env!("CARGO_BIN_NAME"))
}
```

Then point `poly.toml` at it and run `just ports gen parity` (see [`examples/calc`](./examples/calc)).

## Workspace Architecture

Two lanes, one contract. The **exe lane** (every target spawns the cargo crate's own executable and speaks JSON over stdio) is the floor and works today. The **in-process lane** (WASM now, PyO3 / UniFFI later) links the same logic directly. Languages are plugins: each one is a crate implementing `poly_contract::Target`, so nothing else in the workspace names a language.

| Crate | Responsibility | Depends on |
|---|---|---|
| [`src/poly-contract`](./src/poly-contract) | The contract: `Manifest` (`ports.json`), `LatticeType`, and the `Target` plugin trait. | Nothing in this repo |
| [`src/poly-macros`](./src/poly-macros) | `#[port]`, `#[derive(Wire)]` (compile-time Type Lattice), `ports!` (the one registration table). | Nothing in this repo |
| [`src/poly-runtime`](./src/poly-runtime) | The executable protocol linked into the cargo crate's binary: `Registry`, `WireEnvelope`, `call` / `ir` (standalone or embeddable). | `poly-contract` |
| [`src/poly-core`](./src/poly-core) | Facade for cargo authors: one dependency, `prelude`, features (`cli`, `fancy`, exclusive faces). | contract, macros, runtime |
| [`src/poly-codegen`](./src/poly-codegen) | Orchestrator: target registry, output layout, path-clash checks. Names no language. | `poly-contract` |
| [`src/poly-langs/*`](./src/poly-langs) | One crate per exe-lane language (TypeScript, Python, Go, Kotlin, C#): types, shim, harness, parity runner. | `poly-contract` only |
| [`src/poly-faces/*`](./src/poly-faces) | In-process faces (`poly-face-wasm`): Rust glue generated into the cargo crate. | `poly-contract` only |
| [`src/poly-core-cli`](./src/poly-core-cli) | `poly` (`ir`, `gen`, `parity`, `targets`) driven by `poly.toml`. The only place targets are named (features). | codegen + every target |
| [`examples/calc`](./examples/calc) | A cargo crate on `poly-core`: two ports and its `polyc` executable. | `poly-core` |

```text
everything ──▶ poly-contract ──▶ ∅
poly-lang-* / poly-face-* ──▶ poly-contract            (never each other, never the runtime)
cargo crate ──▶ poly-core ──▶ { poly-macros, poly-runtime }
poly ir  : cargo exe `ir`        ──▶ ports.json
poly gen : ports.json ──▶ poly-codegen ──▶ [Target registry] ──▶ dist/<lang>/ , <crate>/src/face/
```

## Directory Structure

```text
poly-core/
├── Cargo.toml                 # workspace manifest (centralized deps & profiles)
├── poly.toml                  # what `poly` drives: cargo crate, targets, paths, per-target settings
├── justfile                   # command runner front door (`just ci`)
├── ports.json                 # committed manifest exported by `just ports`
├── vectors/                   # parity vectors (input/ + expected/) replayed against every target
├── dist/                      # generated (every file): shims, projects & harnesses per language
├── docs/                      # MANIFEST.md (why), ROADMAP.md (plan), architecture.html, lang map
├── scripts/                   # modular justfiles + native.nu + pack.nu
├── examples/
│   └── calc/                  # pkg poly-example-calc (bin: polyc; generated src/face/wasm.rs)
└── src/
    ├── poly-contract/         # manifest, lattice, Target trait
    ├── poly-macros/           # #[port], #[derive(Wire)], ports! (+ 8 trybuild UI tests)
    ├── poly-runtime/          # Registry, WireEnvelope, call/ir CLI
    ├── poly-core/             # facade
    ├── poly-codegen/          # orchestrator
    ├── poly-langs/            # poly-lang-{typescript,python,go,kotlin,csharp} (+ templates/)
    ├── poly-faces/            # poly-face-wasm
    └── poly-core-cli/         # bin: poly
```

### Adding a language

1. `src/poly-langs/poly-lang-<id>/`: implement `Target` (`id`, `type_name`, `emit`; optional `ident` for casing and keyword escaping, `reserved` for names your runtime declares, `parity`). Use `self.ident(..)` for every identifier you write; JSON keys always stay the manifest names.
2. One feature + one line in `src/poly-core-cli/src/targets.rs`.
3. Add `<id>` to `targets` in `poly.toml`, then `just gen parity`.

## Features

### Current (`v0.0.2`)
- [x] Plugin architecture: languages are `Target` crates; `poly-codegen` and the CLI core name none of them
- [x] `poly.toml`-driven `poly` (`ir`, `gen`, `parity`, `targets`) with workspace discovery and `--check` drift gates
- [x] The executable belongs to the cargo crate (`poly-runtime`: standalone `run()` or embeddable `PolyCommand`)
- [x] Compile-time Type Lattice validation in `#[port]` & `#[derive(Wire)]` with `trybuild` UI tests; `ports!` single-table registration
- [x] 5 exe-lane targets (TypeScript, Python, Go, Kotlin, NativeAOT C#) + generated in-process `wasm` face; every file under `dist/` generated
- [x] Live parity (`just parity --strict`) through the executable, **TypeScript, Python, Go and C#**, plus in-process Rust
- [x] Containerized portable build (`scripts/native.nu`) & 5-ecosystem packager (`scripts/pack.nu`)

### Planned
- [ ] Long-running service mode in the exe lane (`serve`: ready event → handle → shutdown), the step that lets `axion` run on poly-core
- [ ] Kotlin parity harness; packaging as per-target `Packager`s
- [ ] `wasm32-unknown-unknown` parity replay
- [ ] In-process `pyo3` and `uniffi` faces (Python, Go, Kotlin, Swift)

See [`docs/MANIFEST.md`](./docs/MANIFEST.md) for the why, [`docs/architecture.html`](./docs/architecture.html) for the target architecture, and [`docs/ROADMAP.md`](./docs/ROADMAP.md) for the phased plan.

## 📄 License

This project is licensed under the [**MIT License**](./LICENSE).
