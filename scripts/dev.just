# dev.just — the human, tight loop. Reads and rebuilds; never rewrites history.

[group('dev')]
build:
    just _cargo-matrix build

# Regenerate `ports.json` from the cargo crate's executable (`poly.toml` [cargo]).
[group('dev')]
ports:
    {{POLY}} ir

# Verify `ports.json` is up to date without rewriting it.
[group('dev')]
ports-check:
    {{POLY}} ir --check

# Regenerate every target in `poly.toml` from `ports.json`.
[group('dev')]
gen:
    {{POLY}} gen

# Verify generated artifacts are up to date without rewriting them.
[group('dev')]
gen-check:
    {{POLY}} gen --check

# List the targets `poly` links in, where they write, and which toolchain runs parity.
[group('dev')]
targets:
    {{POLY}} targets

# Build the portable Linux x64 executable in a container and package target shims.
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
