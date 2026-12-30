# poly-contract

The contract between a [poly-core](https://github.com/Yrrrrrf/poly-core) cargo crate and every target. Depends on nothing but `serde` and `thiserror`.

* `Manifest` (`ports.json`) — the wire types and ports a cargo crate exposes, with `validate()`.
* `LatticeType` — the parsed Type Lattice every target maps from.
* `Target` — the plugin trait each language or face crate implements (`id`, `aliases`, `lane`, `type_name`, `ident`, `reserved`, `emit`, `parity`).
* `lattice` — the single Type Lattice: `LatticeType::parse` and the banned-type reasons. `poly-macros` lowers each Rust type to a lattice string and asks it, so compile-time errors and `Manifest::validate` cannot drift apart.
* `naming` — `check(target, manifest)`: every identifier a target would write (after its keyword escaping) is unique and clear of its runtime's reserved names. `poly gen` runs it before every emit.
* `emit` — helpers targets share (casing, doc sanitizers, `POLY_CORE_BIN` / `POLY_VECTORS_DIR`).

A target depends on this crate only, never on the runtime or on another target.
