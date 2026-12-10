# dev.just — the human, tight loop. Reads and rebuilds; never rewrites history.

[group('dev')]
build:
    cargo build --workspace --all-features

# Regenerate `ports.json` from `polyglot-core`.
[group('dev')]
ports:
    cargo run --quiet -p poly-cli --bin poly -- ir

# Verify `ports.json` is up to date without rewriting it.
[group('dev')]
ports-check:
    cargo run --quiet -p poly-cli --bin poly -- ir --check

# Regenerate target shims/faces from `ports.json`.
[group('dev')]
gen:
    cargo run --quiet -p poly-cli --bin poly -- gen

# Verify generated shims/faces are up to date without rewriting them.
[group('dev')]
gen-check:
    cargo run --quiet -p poly-cli --bin poly -- gen --check

# Rebuild + retest on every save (bacon drives cargo under the hood).
[group('dev')]
watch:
    bacon

[group('dev')]
doc:
    cargo doc --workspace --no-deps --all-features --open

[group('dev')]
clean:
    cargo clean
