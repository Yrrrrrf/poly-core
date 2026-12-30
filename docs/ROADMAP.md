# poly-core — Engineering Roadmap & Technical Specification

> **One logic. A thousand faces.**
> Prove the machine before loading the cargo. Reach first; speed where it pays.
> A wrapper that contains a decision is a bug, not a feature.

Companion docs: [MANIFEST.md](./MANIFEST.md) (philosophy) · [architecture.html](./architecture.html) (target diagram) · [polyglot-lang-map.html](./polyglot-lang-map.html) (bridge tradeoffs).

---

## 0. Non-Negotiable Invariants & Pins

### The Three Laws
1. **Direction (`targets → contract → ∅`):** `poly-contract` depends on nothing in the repo. Every target crate (`poly-lang-*`, `poly-face-*`) depends on `poly-contract` only: never on the runtime, never on another target. `poly-codegen` names no language; `poly-core-cli/src/targets.rs` is the only place targets are listed. A cargo crate's library depends only on `poly-core` (zero I/O, zero FFI, zero CLI names, zero globals, no `unwrap()` in library paths, no `miette/fancy`).
2. **Statelessness:** Every `#[port]` is a pure, synchronous, monomorphic function `fn name(req: Request) -> Result<Response, CoreError>`. No `self`, no `Arc`/`Mutex`/handles, no `async`. Statelessness is what guarantees the **subprocess floor** and **in-process arms** stay 100% interchangeable.
3. **Type Lattice:** Every `#[derive(Wire)]` field and `#[port]` signature is validated at compile time against the intersection of **UniFFI, PyO3, `wasm-bindgen`, and RFC 8259 JSON**:
   - **Allowed:** `bool`, `i8`/`i16`/`i32`, `u8`/`u16`/`u32`, `f32`/`f64` *(finite only)*, `String`, `Vec<u8>` *(canonical `LatticeType::Bytes`)*, `Option<T>` *(non-nested)*, `Vec<T>`, `HashMap<String, V>`, named non-empty `struct`s, *(planned v0.0.3: tagged `enum`s with named fields)*.
   - **Banned (compile error):** `i64`/`u64`/`i128`/`u128` *(JS `Number` is `f64`, silent precision loss > $2^{53}$)*, `usize`/`isize` *(32-bit WASM vs 64-bit native)*, `char` *(UTF-8 vs UTF-16)*, `PathBuf`/`OsString`, `HashSet`/`BTreeSet`/`BTreeMap`, `SystemTime`/`Duration`, `Arc`/`Rc`/`Box`/`Mutex`/`RwLock`, references (`&T`/`&mut T`), slices (`[T]`), tuples / tuple structs, 0-field structs *(illegal Kotlin `data class`)*, `Option<Option<T>>` *(JSON `null` collapse + Kotlin/C# `??`)*, `Result<T, E>` or `()` inside record fields.

### Wire & Subprocess Contract
- **Envelope:** `{"status":"ok","value":...}` or `{"status":"err","error":{"code":"<miette_code>","message":"..."}}` on stdout; `#[serde(deny_unknown_fields)]` on all wire structs.
- **`Vec<u8>` (`Bytes`) encoding:** JSON number array (`[0, 1, 127, 255]`) everywhere — Go uses custom `ByteArray` (`[]uint16` bounds-checked `<= 255`), C# uses `List<byte>`, Kotlin uses `List<UByte>`, TS uses `number[]`, Python uses `list[int]`. *(Never Go `[]byte` / C# `byte[]` base64.)*
- **Floats:** Finite only (`allow_nan=False` in Python; `isFinite()` guard in Kotlin).
- **Encoding & I/O:** BOM-free UTF-8 stdin/stdout/stderr everywhere (`new UTF8Encoding(false)` in .NET, `encoding="utf-8"` in Python, `StandardCharsets.UTF_8` in Kotlin); concurrent stderr draining in JVM/.NET to prevent 64 KiB pipe deadlocks; 64 MiB `maxBuffer` in Node/Bun.
- **Binary resolution order:** `explicit override → $POLY_CORE_BIN → bundled binary (relative to package / cache-extracted Go embed) → PATH`.
- **Go embedded binary cache:** `os.UserCacheDir()/poly-core/<sha256[0..8]>/polyc` with `sync.Once` + atomic temp-file `os.Rename` (zero `/tmp` leaks).

### Toolchain & Cargo Pins
- **Workspace:** Edition `2024`, `resolver = "3"`, centralized `[workspace.package]` + `[workspace.dependencies]` (modeled on `axion`), committed `Cargo.lock` *(required for `:ro` container builds)*.
- **Profiles:** `[profile.release]` uses `lto = "thin"`; `[profile.dist]` inherits `release` with `lto = "fat"` + `strip = true` and **must NOT set `codegen-units = 1`** *(breaks `trybuild`; pass `CARGO_PROFILE_DIST_CODEGEN_UNITS=1` in CI)*.
- **`miette`:** Library crates depend on `miette` *without* `fancy` and ports return a concrete error enum (never `miette::Report`); only binaries enable `fancy` (the cargo crate's executable via `poly-core/fancy`).
- **`poly.toml`:** `poly` reads the cargo crate (`[cargo] package`/`bin`), targets, paths and `[target.<id>]` settings from it. No path or crate name is hardcoded in the tool.
- **Proc-macros:** `syn = "3"` (`sig.safety: syn::Safety`). **Never** perform file I/O inside a proc-macro; emit static `const` metadata and export `ports.json` deterministically via `poly ir`.
- **Mutually exclusive faces:** `poly-core` features `wasm`, `python`, `uniffi` are guarded with `compile_error!` when combined. Never run `--all-features`; use `just _cargo-matrix`.
- **External locksteps (v0.0.3 / v0.2.0):** `wasm-bindgen-cli` must match `wasm-bindgen` crate version exactly; `uniffi` must pin to `uniffi-bindgen-go`'s exact ceiling.

---

## 1. `v0.0.2` — Foundation, Lattice & 5-Face Subprocess Floor *(Done — `fce5be0`)*

| Crate / Area | Delivered | Verification |
|---|---|---|
| `src/poly-core-ir` | `IrManifest`, `TypeDef`, `FieldDef`, `PortDef`, `IrManifest::validate()`, balanced recursive `LatticeType::parse` | Unit tests (primitives, compounds, banned/malformed rejection) |
| `src/poly-core-macros` | `#[port]` + `#[derive(Wire)]` enforcing Laws 2 & 3, emitting `__POLY_PORT_*` + `wire_spec()` | 8 `trybuild` UI tests (`pass_valid_port`, `fail_u64`, `fail_async`, `fail_arc`, `fail_wire_{u64,tuple,result,i128}`) |
| `src/core` (`polyglot-core`) | `AddRequest`/`AddResponse`, `EchoMeta`/`EchoRequest`/`EchoResponse`, `CoreError` (`miette::Diagnostic::code` single source of truth), `declare_ports!` generating both `dispatch_json` and `export_ir(binary)` | Unit tests + `tests/vectors.rs` (raw-Rust face) |
| `src/poly-core-codegen` | `Generator` trait + 8 emitters: TS, Python (recursive `_from_wire`), Go (`ByteArray` + cache-dir embed), Go vector dispatcher, Kotlin (zero-dep recursive `JsonVal` + RFC 8259 escapes), C# (NativeAOT `[JsonSerializable]` `PolyCoreJsonContext` + dynamic RID), C# vector dispatcher, WASM (`Serializer::json_compatible()`) | Compound-IR codegen test + dangling-ref rejection test |
| `src/poly-core` | Rust `prelude` + generated `face/wasm.rs` + mutually exclusive feature `compile_error!` | `just _cargo-matrix` (`clippy -D warnings`, `check`, `test`) |
| `src/poly-cli` | `polyc call <port> [--input] [--json]` (BOM-free JSON envelope even on stdin errors) + `poly ir [--check]` / `poly gen [--check]` | `just ports-check`, `just gen-check` |
| `vectors/` + `scripts/` | 4 vectors (`add_ok`, `add_overflow`, `echo_compound`, `echo_null_option`), `scripts/parity.nu [--strict]`, `scripts/native.nu` (`rust:1-bookworm`), `scripts/pack.nu`, modular `scripts/*.just` | `just ci` + `just parity --strict` green across **Rust, `polyc`, TS (`bun`), Go (`go test`), C# (`dotnet run`)** |

### 1.1 Plugin Architecture — exe lane first *(Done)*

Languages became plugins and the executable moved to the cargo crate, so the CLI track can grow (services, axion) without touching the core.

| Before | After |
|---|---|
| `poly-core-ir` | `poly-contract`: `Manifest`, `LatticeType`, **`Target` plugin trait** (`id`, `aliases`, `lane`, `type_name`, `ident`, `reserved`, `emit`, `parity`), the one Type Lattice (also used by the macros), naming checks, shared emit helpers, test fixtures |
| `poly-core-codegen` (8 emitters in one crate) | `poly-codegen` (registry, layout, path-clash checks; names no language) + `poly-langs/poly-lang-{typescript,python,go,kotlin,csharp}` + `poly-faces/poly-face-wasm` |
| `src/core` (`polyglot-core`: add/echo + `declare_ports!`) | `poly-runtime` (`Registry`, `WireEnvelope`, `RuntimeError`, `call`/`ir` CLI, standalone or embeddable) + `examples/calc` (`poly-example-calc`, add/echo) |
| `polyc` in `poly-cli` | `polyc` is `examples/calc`'s own binary (`poly_core::runtime::cli::run`) |
| `declare_ports!` (`add => (AddRequest, __POLY_PORT_ADD)`) | `ports! { types: [...], ports: [add, echo] }` proc-macro → `registry()` |
| hardcoded paths in `poly` | `poly.toml` + upward discovery / `--root`; `poly targets` |
| `scripts/parity.nu` (per-language blocks) | `poly parity`: each target declares its runner(s); harnesses read `POLY_CORE_BIN` + `POLY_VECTORS_DIR` |
| hand-written `dist/` harnesses & projects | language-crate `templates/`, emitted by `poly gen`, so every file under `dist/` is drift-checked |

Verified: `just ci` green; `just parity --strict` green across **`polyc`, TypeScript, Python (new), Go, C#** plus in-process Rust; the 4 generated shims are byte-identical to v0.0.2 (Go only renames the temp file after the binary); gates proven to fail on a wrong vector, a hand-edited file, a stale manifest, and a missing toolchain under `--strict`; `just pack go` built in `rust:1-bookworm` and the packed module ran its embedded binary without `POLY_CORE_BIN`.

### 1.2 Next on the exe lane: long-running services *(proposed — the axion gate)*
> **Superseded by the draft [Protocol v1](PROTOCOL.md):** one session model over stdio replaces a separate service lane; the items below are kept until that draft is reviewed.
- [ ] `#[service]` next to `#[port]`: a config type, a ready event, and a shutdown contract in the manifest (`services: [...]`).
- [ ] `poly-runtime`: `serve <service>` (config from file/env → JSON ready line on stdout → run until stdin closes / signal).
- [ ] Each `poly-lang-*`: a typed launcher (spawn → wait for ready with timeout/cancel → handle with address + `close()`; stderr tail in errors), replacing axion's hand-written `bindings/*`.
- [ ] Manifest constants (argument names, presets) so launcher contracts like `axion/bindings/_shared/launcher.json` come from the cargo crate.
- [ ] Exe-lane lattice profile: allow `u64`/`usize` config values in the exe lane (range-checked in JS), keeping the strict lattice for in-process faces.

---

## 2. `v0.0.3` — Live WASM Parity, Tagged Enums & Macro Hardening

**Exit Gate:** `just ci` + `just parity --strict` green across **6 live faces** (Rust, `polyc`, WASM, TS, Go, C#) with struct + tagged-enum vectors.

### 2.1 Live `wasm32-unknown-unknown` Parity
- [ ] Add `wasm32-unknown-unknown` build recipe (`just wasm-build`) invoking `cargo build -p poly-example-calc --features wasm --target wasm32-unknown-unknown --release` + `wasm-bindgen --target nodejs --out-dir dist/wasm/pkg`.
- [ ] Pin `wasm-bindgen` crate version in `Cargo.toml` to match installed `wasm-bindgen-cli` (add version-check step in `poly doctor`).
- [ ] Give `poly-face-wasm` a `parity()` runner + `vectors.test.ts` template replaying every `vectors/input/*.json` through both `call_port_json` and typed `wasm` exports (`add`, `echo`, etc.) via `bun`/`node`, asserting `deepStrictEqual` against `vectors/expected/*.json` (verifying `HashMap` → plain object and `Option::None` → `null`).
- [ ] Run it from `poly parity` (skipped cleanly if `wasm-bindgen` CLI or `wasm32` target absent; fails under `--strict`).

### 2.2 Tagged `enum` Support in the Type Lattice
- [ ] **Contract (`src/poly-contract`):** Add `EnumDef { name, doc, tag_field, variants: Vec<VariantDef> }` and `VariantDef { name, tag, doc, fields: Vec<FieldDef> }` to `Manifest` (bump `schema_version` or extend backwards-compatibly); validate variant names, field types, and non-duplicate tags in `Manifest::validate()`.
- [ ] **Macros (`src/poly-macros`):** Extend `#[derive(Wire)]` to accept `enum`s where every variant is either unit or named-field struct (reject tuple variants per UniFFI Law 3); enforce `#[serde(tag = "kind", rename_all = "snake_case")]` (or reject unsupported `#[serde(...)]` attrs like `flatten`/`skip` that cause silent wire drift); unwrap `syn::Type::Group`/`Paren` for `macro_rules!` compatibility.
- [ ] **Targets (`src/poly-langs/*`):** Emit discriminated unions in every language crate:
  - **TS:** `export type Foo = { kind: "a"; ... } | { kind: "b"; ... };`
  - **Python:** `@dataclass(frozen=True)` per variant + `Foo = VariantA | VariantB` + `_from_wire` dispatching on `data["kind"]`
  - **Go:** tagged struct or interface + `UnmarshalJSON` switching on `kind`
  - **Kotlin:** `sealed interface Foo` + `data class`/`data object` variants + `fromJsonVal` switching on `kind`
  - **C#:** `[JsonPolymorphic(TypeDiscriminatorPropertyName = "kind")]` + `[JsonDerivedType(...)]` + `[JsonSerializable]` on `PolyCoreJsonContext`
- [ ] **Vectors:** Add a tagged-enum port/vector exercising unit + named-field variants across all 6 live faces.

### 2.3 Codegen & CLI Polish
- [x] **Target keyword escaping:** `Target::ident` + `Target::reserved` with per-language tables (`from_`, `delete_ as delete`, `` `object` ``, `Inner_`, `r#return`); wire keys unchanged. `poly_contract::naming::check` turns clashes into `poly gen` errors. `#[derive(Wire)]` unraws `r#type` → `type` and rejects shape-changing `#[serde(...)]` attributes. Proven end to end by a keyword-named crate passing strict parity on TS, Python, Go and C#.
- [x] **Runtime `poly` workspace discovery:** `--root` or walk up from `current_dir()` to `poly.toml` (done in 1.1).
- [ ] **TS type-checking in parity:** Add `tsc --noEmit` as a second TypeScript parity runner step when `tsc` is installed.
- [ ] **Snapshot tests (`insta`):** Add `insta` snapshot tests in each `poly-lang-*` crate so emitter regressions show crisp diffs.

---

## 3. `v0.0.4` — Installable Ecosystem Packaging & Multi-OS Matrix

**Exit Gate:** `just pack` builds the cargo crate's portable executable inside `rust:1-bookworm` (with `POLY_CONTAINER_ENGINE` supporting both `podman` and `docker`) and produces real, consumer-installable packages verified in clean container smoke tests (mirroring `axion/docs/packaging.md` stages 4–6).

| Ecosystem | Artifact | Required Work | Smoke Test Gate |
|---|---|---|---|
| **TypeScript / npm** | `.tgz` (`npm pack`) | Add `tsconfig.json` + build step emitting `dist/*.js` + `*.d.ts` (Node + Bun + ESM compatible), `package.json` with `os`/`cpu` constraints and `bin/polyc` | Install `.tgz` in stock `node:22-slim`, run vectors |
| **Python / PyPI** | `.whl` (`uv build --wheel`) | Add `dist/python/pyproject.toml`, `py.typed`, `__init__.py`, (`tests/test_vectors.py` and parity already exist since 1.1) | `uv pip install *.whl` in stock `python:3.12-slim`, run `pytest` |
| **.NET / NuGet** | `.nupkg` (`dotnet pack`) | Multi-target or LTS TFM (`net8.0`/`net10.0`), NuGet metadata + `buildTransitive` targets for `runtimes/<rid>/native/polyc` | `dotnet publish -p:PublishAot=true` consumer app with 0 trim/AOT warnings |
| **Kotlin / Maven** | Maven repo (`gradle publish`) | Add `build.gradle.kts` + `settings.gradle.kts`, bundle `polyc` as classpath resource extracted to content-addressed cache dir (matching Go's pattern), add `vectors` JUnit test | Consume from local Maven repo in stock `eclipse-temurin:21`, run vectors |
| **Go** | Go module (`.tar.gz` / git tag) | Finalize `module` path, add `bundled_<os>_<arch>.go` build tags for `linux/amd64`, `darwin/arm64`, `windows/amd64` | `go test ./...` in stock `golang:1.23` without `POLY_CORE_BIN` (proving `//go:embed` extraction) |
| **Cross-compilation** | 5 platform targets | `cargo-zigbuild` or `cross` matrix (`linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`, `windows-x64`) pinned to old glibc (`bookworm` / musl) | Each binary runs `--version` + `call add --json` on target platform |

---

## 4. `v0.1.0` — First Real Cargo (`glyph`)

**Exit Gate:** `glyph`'s full pipeline runs identically through **Rust, `polyc`, WASM (browser), TS, Python, Go, Kotlin, and .NET** with 100% vector parity (including diagnostic spans and codes).

- [ ] Port `glyph`'s `lex → parse → analyze → encode` stages into glyph's own cargo crate on `poly-core` (zero I/O, zero `unwrap()`, concrete `CoreError` with `miette::SourceSpan` labels).
- [ ] Expose `glyph` ports via `#[port]` + `#[derive(Wire)]` + `ports!`, keeping its `lib.rs` thin, with its own `poly.toml`.
- [ ] Extend `WireError` / `poly_runtime::wire_error()` with structured `labels: Vec<DiagnosticSpan>` (`offset`, `len`, `message`) + `help: Option<String>` so rich `miette` spans cross JSON/WASM identically.
- [ ] Populate `vectors/` with real `glyph` corpus (valid programs + lex/parse/type/encode errors with exact spans).
- [ ] Replace `glyph`'s bespoke WASM wrapper with `poly-core`'s published npm/WASM package.
- [x] **Naming cleanup:** every crate is `poly-*`; `polyglot-core` is gone (done in 1.1).

---

## 5. `v0.2.0` — In-Process Arms (Speed Where It Pays) & `axion` Reuse

**Exit Gate:** In-process `pyo3` and `uniffi` faces pass the **exact same `vectors/`** as the subprocess floor, with identical public APIs (upgrading a language from floor → arm is invisible to callers).

### 5.1 In-Process Python (`pyo3` + `maturin`)
- [ ] Add a `poly-faces/poly-face-pyo3` target emitting `<crate>/src/face/python.rs` (`#[pyfunction]` + `#[pymodule]`, feature-gated behind `feature = "python"`).
- [ ] Package native wheel via `maturin` with the exact same `poly_core` Python module surface (`AddRequest`, `PolyCoreError`, `add(...)`).
- [ ] Replay `dist/python/tests/test_vectors.py` against both subprocess wheel and PyO3 wheel; benchmark latency delta (ms → ns).

### 5.2 In-Process Native (`uniffi` → Go, Kotlin, Swift)
- [ ] Pin `uniffi = "=0.31"` (or exact ceiling supported by `uniffi-bindgen-go`) in root `Cargo.toml`.
- [ ] Add a `poly-faces/poly-face-uniffi` target emitting `<crate>/src/face/uniffi.rs` (`setup_scaffolding!()`, `#[uniffi::export]`, no UDL, no `build.rs`, feature-gated behind `feature = "uniffi"`).
- [ ] Generate Go, Kotlin, and Swift bindings from the single `uniffi` surface and replay `vectors/` against them.
- [ ] Keep the exe lane available as the cross-compilation escape hatch (e.g., Go `CGO_ENABLED=0`).

### 5.3 Shared Extraction for `axion` (Optional)
- [ ] Extract `poly-core`'s generic **IR-codegen (`--check`)**, **container build (`native.nu`)**, and **5-ecosystem packager (`pack.nu`)** so `axion` (daemon/HTTP launcher model) can drop ~2,000+ LOC of duplicated binding/packaging boilerplate without forcing `axion` into `poly-core`'s stateless `#[port]` engine.
