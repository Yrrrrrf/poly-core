# poly-core

The facade of [poly-core](https://github.com/Yrrrrrf/poly-core): the one dependency a cargo crate needs to be served to every language.

```toml
[dependencies]
poly-core = { version = "0.0.2", default-features = false }

[features]
default = ["cli"]
cli = ["poly-core/cli", "poly-core/fancy"]
```

```rust
use poly_core::prelude::*;   // Wire, port, ports!, Registry, WireEnvelope, ...
```

* `#[derive(Wire)]` / `#[port]` validate the Type Lattice and Law 2 at compile time.
* `ports! { types: [...], ports: [...] }` builds `registry()`.
* `poly_core::runtime::cli::run(&registry(), env!("CARGO_BIN_NAME"))` is the crate's executable (`call`, `ir`).

## Features

| Feature | Effect |
|---|---|
| `cli` (default) | The standalone `call` / `ir` command line (`runtime::cli`). |
| `fancy` | Rich `miette` diagnostics in that binary. |
| `wasm`, `python`, `uniffi` | Marks the in-process face a build targets; mutually exclusive (`compile_error!`). |
