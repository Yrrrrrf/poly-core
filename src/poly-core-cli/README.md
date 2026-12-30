# poly-core-cli

`poly`, the [poly-core](https://github.com/Yrrrrrf/poly-core) developer tool. Never shipped to end users. It is driven by `poly.toml` (found by walking up from the current directory, or `--root`), so the same binary serves any workspace and any cargo crate.

| Command | Does |
|---|---|
| `poly ir [--check] [--exe PATH]` | Builds `[cargo]` (or uses `--exe`), runs `<exe> ir`, validates it and writes `ports.json`. |
| `poly gen [--check] [-t ID]` | Runs every configured target over `ports.json`. |
| `poly parity [--strict] [--exe PATH] [-t ID]` | Replays `vectors/` through the executable, then through every target's harness with its own toolchain. |
| `poly targets` | Lists linked targets, their lane, output folder and parity toolchain. |

The built-in targets are features (`lang-typescript`, `lang-python`, `lang-go`, `lang-kotlin`, `lang-csharp`, `face-wasm`, all on by default). `src/targets.rs` is the only place in the workspace that names them.
