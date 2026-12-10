#!/usr/bin/env nu
# Replay every parity vector (`vectors/input/*.json`) through every built face:
#   1. `polyc` (universal subprocess floor)
#   2. TypeScript shim (`dist/typescript/test/vectors.test.ts` via `bun`)
#   3. Go shim (`dist/go/vectors_test.go` + generated dispatcher via `go test`)
#   4. C# / .NET shim (`dist/dotnet/PolyCore.Tests` + generated dispatcher via `dotnet run`)
# Pass `--strict` to fail if any target runtime is missing.

def main [--strict] {
    cargo build --quiet -p poly-cli --bin polyc
    let bin = ([$env.PWD "target" "debug" "polyc"] | path join)
    let inputs = (ls vectors/input/*.json | get name | sort)

    if ($inputs | is-empty) {
        error make {msg: "no parity vectors found in vectors/input/"}
    }

    mut failures = 0
    mut ran = ["polyc"]
    mut skipped = []

    # 1. polyc CLI floor
    for input_path in $inputs {
        let name = ($input_path | path basename)
        let expected_path = (["vectors" "expected" $name] | path join)
        let spec = (open $input_path)
        let expected = (open $expected_path)
        let payload = ($spec.input | to json --raw)

        let res = ($payload | ^$bin call $spec.port --json | complete)
        let raw = ($res.stdout | str trim)
        if ($raw | is-empty) {
            print -e $"  ✗ polyc ($name) — empty stdout \(exit ($res.exit_code)\): ($res.stderr | str trim)"
            $failures = $failures + 1
            continue
        }
        let parsed = (try { { ok: true, value: ($raw | from json) } } catch { { ok: false, value: null } })
        if not $parsed.ok {
            print -e $"  ✗ polyc ($name) — invalid JSON \(exit ($res.exit_code)\): ($res.stderr | str trim)"
            $failures = $failures + 1
            continue
        }
        let actual = $parsed.value

        if $actual == $expected {
            print $"  ✓ polyc ($name)"
        } else {
            print -e $"  ✗ polyc ($name)"
            print -e $"    expected: ($expected | to json --raw)"
            print -e $"    actual:   ($actual | to json --raw)"
            $failures = $failures + 1
        }
    }

    # 2. TypeScript generated shim (live via bun)
    if (which bun | is-not-empty) {
        $ran = ($ran | append "ts")
        let ts_res = (with-env { POLY_CORE_BIN: $bin } {
            ^bun run dist/typescript/test/vectors.test.ts | complete
        })
        if $ts_res.exit_code == 0 {
            print -n $ts_res.stdout
        } else {
            print -e $ts_res.stdout
            print -e $ts_res.stderr
            $failures = $failures + 1
        }
    } else {
        $skipped = ($skipped | append "ts (bun missing)")
        print "  ⊘ ts parity skipped (bun not installed)"
    }

    # 3. Go generated shim (live via go test)
    if (which go | is-not-empty) {
        $ran = ($ran | append "go")
        let go_res = (with-env { POLY_CORE_BIN: $bin } {
            cd dist/go
            ^go test -count=1 ./... | complete
        })
        if $go_res.exit_code == 0 {
            let count = ($inputs | length)
            print $"  ✓ go — ($count) vectors"
        } else {
            print -e $go_res.stdout
            print -e $go_res.stderr
            $failures = $failures + 1
        }
    } else {
        $skipped = ($skipped | append "go (go missing)")
        print "  ⊘ go parity skipped (go not installed)"
    }

    # 4. C# / .NET generated shim (live via dotnet run)
    if (which dotnet | is-not-empty) {
        $ran = ($ran | append "dotnet")
        let cs_res = (with-env { POLY_CORE_BIN: $bin, DOTNET_NOLOGO: "1" } {
            ^dotnet run --project dist/dotnet/PolyCore.Tests/PolyCore.Tests.csproj --verbosity quiet | complete
        })
        if $cs_res.exit_code == 0 {
            print -n $cs_res.stdout
        } else {
            print -e $cs_res.stdout
            print -e $cs_res.stderr
            $failures = $failures + 1
        }
    } else {
        $skipped = ($skipped | append "dotnet (dotnet missing)")
        print "  ⊘ dotnet parity skipped (dotnet not installed)"
    }

    if $strict and ($skipped | is-not-empty) {
        error make {msg: $"strict parity failed: skipped ($skipped | str join ', ')"}
    }
    if $failures > 0 {
        error make {msg: $"parity failed: ($failures) face/vector failure\(s\)"}
    }
    let summary = ($ran | str join ", ")
    let skip_note = if ($skipped | is-empty) { "" } else { $" [skipped: ($skipped | str join ', ')]" }
    print $"✓ parity green — ($inputs | length) vectors across ($summary)($skip_note)"
}
