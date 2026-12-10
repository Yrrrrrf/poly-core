# test.just — prove it. Reads only, never rewrites the tree.

[group('test')]
test:
    just _cargo-matrix test

# Run a single test by name substring, e.g. `just test-name my_test`.
[group('test')]
test-name name:
    cargo test --workspace {{name}}

[group('test')]
test-doc:
    cargo test --workspace --doc

# Replay every parity vector (`vectors/`) against built faces.
[group('test')]
parity *args:
    nu scripts/parity.nu {{args}}
