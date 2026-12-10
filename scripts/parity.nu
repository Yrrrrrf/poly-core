#!/usr/bin/env nu
# Replay every parity vector (`vectors/input/*.json`) through `polyc` and compare
# against `vectors/expected/*.json`. Any mismatch fails the gate.

def main [] {
    cargo build --quiet -p poly-cli --bin polyc
    let bin = ([$env.PWD "target" "debug" "polyc"] | path join)
    let inputs = (ls vectors/input/*.json | get name | sort)

    if ($inputs | is-empty) {
        error make {msg: "no parity vectors found in vectors/input/"}
    }

    mut failures = 0
    for input_path in $inputs {
        let name = ($input_path | path basename)
        let expected_path = (["vectors" "expected" $name] | path join)
        let spec = (open $input_path)
        let expected = (open $expected_path)
        let payload = ($spec.input | to json --raw)

        let res = ($payload | ^$bin call $spec.port --json | complete)
        let actual = ($res.stdout | str trim | from json)

        if $actual == $expected {
            print $"  ✓ polyc ($name)"
        } else {
            print -e $"  ✗ polyc ($name)"
            print -e $"    expected: ($expected | to json --raw)"
            print -e $"    actual:   ($actual | to json --raw)"
            $failures = $failures + 1
        }
    }

    if $failures > 0 {
        error make {msg: $"parity failed: ($failures) vector mismatch\(es\)"}
    }
    print $"✓ parity green — ($inputs | length) vectors across polyc"
}
