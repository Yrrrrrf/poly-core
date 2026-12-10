# check.just — make it right, in place. This family REWRITES the working
# tree (fmt, --fix). Verify-only twins (`*-check`) exist so `ci.just` never
# rewrites history on a CI checkout.

[group('check')]
fmt:
    cargo fmt --all

[group('check')]
fmt-check:
    cargo fmt --all -- --check

[group('check')]
lint:
    just _cargo-matrix clippy "--all-targets --fix --allow-dirty --allow-staged -- -D warnings"

[group('check')]
lint-check:
    just _cargo-matrix clippy "--all-targets -- -D warnings"

[group('check')]
types:
    just _cargo-matrix check "--all-targets"

[group('check')]
check: fmt lint types  # composition, not a fourth verb

# Slower, network-bound — stays out of the default `check`.
[group('check')]
audit:
    cargo audit
