# dev.just — the human, tight loop. Reads and rebuilds; never rewrites history.

[group('dev')]
build:
    just _cargo-matrix build

# Regenerate `ports.json` from `polyglot-core`.
[group('dev')]
ports:
    {{POLY}} ir

# Verify `ports.json` is up to date without rewriting it.
[group('dev')]
ports-check:
    {{POLY}} ir --check

# Regenerate target shims, WASM face, and parity dispatchers from `ports.json`.
[group('dev')]
gen:
    {{POLY}} gen

# Verify generated artifacts are up to date without rewriting them.
[group('dev')]
gen-check:
    {{POLY}} gen --check

# Build portable Linux x64 `polyc` in a container and package target shims.
[group('dev')]
pack target="all":
    nu scripts/pack.nu {{target}}

# Rebuild + retest on every save (bacon drives cargo under the hood).
[group('dev')]
watch:
    bacon

[group('dev')]
doc:
    cargo doc --workspace --no-deps --open

[group('dev')]
clean:
    cargo clean
