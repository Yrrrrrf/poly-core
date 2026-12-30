# _shared.just — vars, private helpers, and the front door. Shared into every
# layer via `import`; settings and variables live here once.

PROJECT := "poly-core"
VERSION := `git describe --tags --always --dirty`
POLY := "cargo run --quiet -p poly-core-cli --bin poly --"

[default]
[group('meta')]
list:
    @just --list --unsorted

# Interactive autocomplete over every public recipe — type to fuzzy-filter.
[group('meta')]
menu:
    #!/usr/bin/env nu
    let recipes = (just --summary | str trim | split row ' ')
    let choice = ($recipes | str join "\n" | ^gum filter --placeholder "{{PROJECT}} recipe...") | str trim
    if ($choice | is-not-empty) { just $choice }

# Run a cargo verb across the default workspace + every mutually exclusive in-process face.
[private]
_cargo-matrix verb *flags:
    cargo {{verb}} --workspace {{flags}}
    cargo {{verb}} -p poly-example-calc --no-default-features --features wasm {{flags}}

[private]
[group('meta')]
_banner msg:
    #!/usr/bin/env nu
    if (which gum | is-not-empty) {
        ^gum style --foreground 212 --border rounded --padding "0 2" "{{msg}}"
    } else {
        print "{{msg}}"
    }
