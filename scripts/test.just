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

# Replay every parity vector (`vectors/`) through the executable and every target harness.
# `just parity --strict` fails if a toolchain is missing; `-t ts` picks targets.
[group('test')]
parity *args:
    {{POLY}} parity {{args}}
