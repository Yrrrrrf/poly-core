# poly-codegen

The orchestrator of [poly-core](https://github.com/Yrrrrrf/poly-core): runs registered targets over a manifest and lays out their output. It **names no language**. Targets arrive as `Box<dyn Target>` from whatever tool links them (`poly-cli`), and every path comes from the target or `poly.toml`.

* `Targets` — the registry (`register`, `find` by id or alias).
* `select` — pick targets with their `[target.<id>]` settings and resolve each output directory (`<dist>/<default_dir>` for the exe lane; an explicit `out` for in-process faces).
* `generate` — validate the manifest, run every target, and refuse two targets writing the same path.

Pure and synchronous: no file I/O, so the caller decides whether to write or `--check`.
