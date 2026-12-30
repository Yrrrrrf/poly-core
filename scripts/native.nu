#!/usr/bin/env nu
# Portable native executable build helper (extracted from `axion/bindings/_shared/native.nu`).
# Compiles inside Debian bookworm so shipped Linux x64 binaries never link `/nix/store`.

# Read the workspace package version from `<repo>/Cargo.toml`.
export def poly-workspace-version [repo: path]: nothing -> string {
    let cargo = (open ($repo | path join "Cargo.toml"))
    let version = ($cargo | get -o workspace.package.version)
    if ($version | is-empty) {
        error make {msg: "no poly-core workspace version found"}
    }
    $version
}

# The cargo crate whose executable is shipped: `[cargo]` in `<repo>/poly.toml`.
export def poly-exe [repo: path]: nothing -> record<package: string, bin: string> {
    let cargo = (open ($repo | path join "poly.toml") | get cargo)
    {package: $cargo.package, bin: $cargo.bin}
}

# Build the portable Linux x64 executable inside Debian bookworm and copy it to `output`.
export def poly-build-native [
    repo: path
    output: path
] {
    let exe = (poly-exe $repo)
    mkdir $output
    let image = ($env.POLY_RUST_IMAGE? | default "docker.io/library/rust:1-bookworm")
    ^podman run --rm --platform linux/amd64 ...[
        -v $"($repo):/src:ro"
        -v $"($output):/out"
        -v "poly-cargo-registry:/usr/local/cargo/registry"
        -v "poly-target-bookworm:/target"
        -w /src
        -e "CARGO_TARGET_DIR=/target"
        $image
        flock /target/.poly-package.lock bash -euc '
          cargo build --profile dist -p "$1" --bin "$2"
          install -m 755 "/target/dist/$2" "/out/$2"
        ' bash $exe.package $exe.bin
    ]
}
