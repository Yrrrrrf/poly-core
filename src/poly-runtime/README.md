# poly-runtime

The executable protocol of [poly-core](https://github.com/Yrrrrrf/poly-core), linked into the cargo crate's **own** binary. The executable belongs to the cargo crate (`polyc` for the example, `axion` for axion); this crate gives it what every exe-lane target speaks:

* `Registry` — the port table `ports!` builds: dispatch (`call`, `call_envelope`) and manifest export (`manifest`).
* `WireEnvelope` / `WireError` — the one JSON reply on stdout.
* `cli` (feature `cli`, default) — `call <port> [--input JSON] [--json]` and `ir`, as a whole `main` (`cli::run`) or as `PolyCommand` to embed in an existing clap CLI (`cli::execute`).

Feature `fancy` turns on rich `miette` diagnostics for `call` without `--json`; only binaries should enable it.
