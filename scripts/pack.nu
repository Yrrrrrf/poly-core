#!/usr/bin/env nu
# Build the portable `polyc` executable once and package it for TypeScript, Python, Go, Kotlin, and .NET.
# Uses a single declarative target table + shared staging helper to avoid per-language script duplication.

use native.nu [poly-workspace-version poly-build-native]

const here = (path self | path dirname)

def main [target: string = "all"] {
    let valid = ["all" "ts" "python" "go" "kotlin" "dotnet"]
    if $target not-in $valid {
        print -e $"usage: pack.nu [($valid | str join '|')]"
        exit 2
    }
    let repo = ($here | path dirname)
    let version = (poly-workspace-version $repo)
    let out_dir = ($repo | path join "dist" "out")
    let work = (mktemp -d)
    try {
        let native = ($work | path join "native")
        mkdir $out_dir $native
        poly-build-native $repo $native polyc
        let bin = ($native | path join "polyc")

        let targets = if $target == "all" { ["ts" "python" "go" "kotlin" "dotnet"] } else { [$target] }
        for t in $targets {
            stage-target $t $repo $work $bin $version $out_dir
        }
    } finally {
        rm -r -f $work
    }
}

def stage-target [t: string, repo: path, work: path, bin: path, version: string, out_dir: path] {
    let name = $"poly-core-($t)-($version)"
    let stage = ($work | path join $name)
    mkdir $stage
    cp ($repo | path join "LICENSE") $stage

    match $t {
        "ts" => {
            mkdir ($stage | path join "bin") ($stage | path join "src")
            cp ($repo | path join "dist" "typescript" "src" "generated.ts") ($stage | path join "src")
            ^install -m 755 $bin ($stage | path join "bin" "polyc")
            {
                name: "@yrrrrrf/poly-core"
                version: $version
                license: "MIT"
                type: "module"
                main: "src/generated.ts"
                files: ["src" "bin" "LICENSE"]
            } | to json --indent 2 | save -f ($stage | path join "package.json")
        }
        "python" => {
            let pkg = ($stage | path join "src" "poly_core")
            mkdir ($pkg | path join "bin")
            cp ($repo | path join "dist" "python" "src" "poly_core" "_generated.py") $pkg
            "from ._generated import *\n" | save -f ($pkg | path join "__init__.py")
            ^install -m 755 $bin ($pkg | path join "bin" "polyc")
        }
        "go" => {
            cp ($repo | path join "dist" "go" "generated.go") $stage
            cp ($repo | path join "dist" "go" "go.mod") $stage
            ^install -m 644 $bin ($stage | path join "polyc-linux-amd64")
            r#'package polycore

import _ "embed"

//go:embed polyc-linux-amd64
var nativeBinary []byte

func init() { bundledExecutable = nativeBinary }
'# | save -f ($stage | path join "bundled_linux_amd64.go")
        }
        "kotlin" => {
            mkdir ($stage | path join "bin")
            cp -r ($repo | path join "dist" "kotlin" "src") $stage
            ^install -m 755 $bin ($stage | path join "bin" "polyc")
        }
        "dotnet" => {
            let proj = ($stage | path join "PolyCore")
            mkdir ($proj | path join "runtimes" "linux-x64" "native")
            cp ($repo | path join "dist" "dotnet" "PolyCore" "PolyCore.csproj") $proj
            cp ($repo | path join "dist" "dotnet" "PolyCore" "Generated.g.cs") $proj
            ^install -m 755 $bin ($proj | path join "runtimes" "linux-x64" "native" "polyc")
        }
    }

    let archive = ($out_dir | path join $"($name).tar.gz")
    ^tar -C $work -czf $archive $name
    print $"✓ packed ($t) -> ($archive)"
}
