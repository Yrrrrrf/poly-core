# Case Study: Why Not Replace `gwa-cli`'s PyO3 Binding with `poly-core` (`v0.0.2`)?

> Companion docs: [MANIFEST.md](./MANIFEST.md) (philosophy) · [ROADMAP.md](./ROADMAP.md) (plan) · [PROTOCOL.md](./PROTOCOL.md) (session spec draft).

This note records why **`gwa-cli`** (currently a Python `Typer` CLI calling a Rust `gwa._core` PyO3 extension built with `maturin`) should **not** be migrated onto `poly-core v0.0.2`'s subprocess shim—even though its data types fit the Type Lattice—and what to do instead.

---

## 1. What Fits on Paper

At the signature boundary, `gwa._core` looks simple enough for `poly-core v0.0.2`:

- **Current functions:** `get_crate_version() -> String` and `run_engine(config) -> Result<bool, EngineError>` (plus the planned `new_app(name, project_dir, description, port, local)`).
- **Types:** Every field (`String`, `Option<String>`, `Option<u16>`, `bool`) sits cleanly inside the `v0.0.2` Type Lattice.
- **Errors:** `EngineError` already derives `thiserror::Error`; adding `miette::Diagnostic` codes would map cleanly to `PolyCoreError.code` in Python.
- **Payoff on paper:** Replacing `gwa._core` would delete the untyped `PyDict` extraction macro (`extract_config!`), the hand-maintained `_core.pyi` stub, and the platform-specific `_core.abi3.so` artifact checked into git.

If signature compatibility were the whole story, `v0.0.2` could replace it today. The reasons **not** to do it are operational and architectural.

---

## 2. Three Concrete Operational Blockers in `v0.0.2`

### 2.1 `stdout` Ownership & Buffered Progress
- **`poly-core`'s contract:** In the exe lane (`<bin> call <port> --json`), `stdout` belongs exclusively to the JSON `WireEnvelope`. Any stray text written to `stdout` corrupts `json.loads(proc.stdout)` in `_generated.py`.
- **`gwa-cli`'s behavior:** `gwa`'s engine is an interactive scaffolder that prints step-by-step progress via `println!` (`🚀 Engine starting...`, `📝 Building transformation plan...`, `🚚 Copying project files...`) during multi-second `git2` fetches, file copies, and `deno` / `just` runs.
- **Even after switching `println!` → `eprintln!`:** `poly-lang-python`'s `_call_port` uses `subprocess.run(..., capture_output=True)`, which buffers `stderr` in memory until the child exits. Users would stare at a blank terminal for several seconds instead of seeing live progress.

### 2.2 CPython `subprocess.run` Sends `SIGKILL` on `Ctrl+C`
- **`gwa-cli`'s rollback requirement:** `gwa new-app` mutates an existing workspace (`client/deploy.toml` + `apps/<name>`) under a `.gwa-new-app.lock` file lock and **must undo both changes cleanly on failure or `Ctrl+C`**.
- **The CPython trap:** In Python's standard library, `subprocess.run()` wraps `process.communicate()` in:
  ```python
  except:  # Including KeyboardInterrupt
      process.kill()
      raise
  ```
  On POSIX, `process.kill()` sends **`SIGKILL`**, terminating the Rust child process immediately—*before* any `ctrlc` / `SIGINT` handler in Rust can restore `client/deploy.toml` or delete the half-copied directory.

### 2.3 Single-Command `uv tool install .` Packaging
- **Today:** `gwa-cli`'s `pyproject.toml` uses `build-backend = "maturin"`, so `uv tool install .` (and `pip install gwa`) compiles the Rust crate and installs the CLI in one step.
- **`poly-core v0.0.2`:** Ecosystem wheel packaging (`pyproject.toml` + bundled native binary per platform wheel) lands in `v0.0.4`, and in-process `poly-face-pyo3` lands in `v0.2.0`. Replacing `maturin` with `_generated.py` today would break one-step `uv tool install .` unless supplemented by bespoke build hooks or a separate `cargo install` step.
- *(Minor friction: `get_crate_version()` takes zero parameters, whereas `v0.0.2` rejects 0-field `#[derive(Wire)]` request structs because Kotlin forbids 0-field `data class`es.)*

---

## 3. The Deeper Architectural Mismatch

From [MANIFEST.md](./MANIFEST.md):

> **Write the logic once, in Rust. Give every language a thin face over it.**
> **Stateless and total.** The core is a processor, not a service: input in, output out, no memory between calls.

`poly-core` exists to stop pure domain logic from being rewritten across **multiple host languages** (Rust, Browser WASM, TypeScript, Python, Go, Kotlin, C#).

`gwa-cli` has the opposite shape:
1. **Heavy side effects, not pure data transformation:** Its job is cloning repositories, locking directories, editing TOML in place, streaming terminal output, handling `Ctrl+C` rollbacks, and spawning `deno`, `just`, and `gwa-native`.
2. **Only one consumer (the terminal user):** Neither Go, Kotlin, C#, nor Browser WASM needs to call `gwa create`. Even the Python layer (`Typer` + `Rich`) only parses flags, asks `"Proceed?"`, and prints the result.

Putting `poly-core` between a thin Python CLI and a Rust CLI engine adds a JSON serialization boundary and a child process solely to keep ~100 lines of Python flag parsing alive.

---

## 4. What `gwa-cli` Should Do Instead

Make `gwa` a **100% pure Rust CLI binary** (`clap` + `console`/`inquire` + `ctrlc`, folding in or invoking `gwa-native`) and delete both the Python wrapper and PyO3:

- **Keep PyPI / `uv tool install` support for free:** `maturin` supports shipping pure Rust binaries without PyO3:
  ```toml
  # pyproject.toml
  [tool.maturin]
  bindings = "bin"
  ```
  Both `uv tool install gwa` (from PyPI wheels) and `cargo install gwa` (from crates.io) install the exact same native Rust executable—with zero Python runtime overhead, direct TTY streaming, and single-process `Ctrl+C` rollback.
- **When `poly-core` *would* make sense for `gwa`:** Only if `gwa`'s project/app generator later needs to be invoked programmatically as a library from **TypeScript/Deno** (e.g., a GWA Studio desktop/web UI or VS Code extension) *in addition* to the CLI.

---

## 5. Quick Decision Rubric: Should a Project Use `poly-core`?

| Project Shape | Examples | Right Tool |
|---|---|---|
| **Pure processor needed in 2+ languages or Browser WASM** (`input → output \| diagnostic`) | `glyph` (lex/parse/analyze/encode), compilers, linters, schema/config resolvers | **`poly-core` (`v0.0.2` today)** |
| **Long-running local daemon / server launched from multiple languages** | `axion` (`serve` → ready URL → handle → shutdown) | **`poly-core` once [Protocol v1](./PROTOCOL.md) lands** |
| **Terminal-only CLI tool** (even if distributed via `pip` / `uv` / `npm`) | `gwa-cli`, `gwa-native`, interactive scaffolders | **Pure Rust binary** (`clap` + `maturin bindings = "bin"`), *not* `poly-core` |

---

## 6. Design Takeaways for `poly-core` (`v0.0.3+` / Protocol v1)

Evaluating `gwa-cli` surfaced three worthwhile improvements for `poly-core` itself:

1. **Graceful `SIGINT` window in Python's shim:** Replace `subprocess.run` in `poly-lang-python` with `Popen` + a short grace timeout on `KeyboardInterrupt` before `process.kill()`, so child executables can finish transactional cleanups.
2. **Foreground commands (`Protocol v1 §8.3`):** Interactive/TTY workflows belong in Protocol v1 `commands` (`stdio` inherited, outside the NDJSON pipe) rather than stateless `#[port]` calls.
3. **Zero-argument ports (`()`):** Allow `#[port] fn version() -> Result<Resp, Err>` by lowering unit input to `{}` on the wire instead of forcing authors to invent dummy 1-field request structs.
