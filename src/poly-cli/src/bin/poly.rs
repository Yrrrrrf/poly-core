//! `poly` — workspace developer tool (`ir`, `gen`). Never shipped to end users.
//!
//! Follows `axion/bindings/_shared/generate.rs`: supports `--check` so CI fails
//! whenever `ports.json` or any generated face/shim is stale.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use poly_core_codegen::{IrManifest, generate_all};

#[derive(Debug, Parser)]
#[command(name = "poly", version, about = "poly-core developer & codegen tool")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Export `ports.json` from `polyglot-core` (or verify it is up to date).
    Ir {
        /// Fail instead of writing if `ports.json` is stale.
        #[arg(long)]
        check: bool,

        /// Runtime binary name recorded in `ports.json`.
        #[arg(long, default_value = "polyc")]
        binary: String,

        /// Output path relative to workspace root.
        #[arg(long, default_value = "ports.json")]
        out: PathBuf,
    },

    /// Generate target faces/shims from `ports.json` (or verify they are up to date).
    Gen {
        /// Fail instead of writing if any generated file is stale.
        #[arg(long)]
        check: bool,

        /// IR file path relative to workspace root.
        #[arg(long, default_value = "ports.json")]
        ir: PathBuf,
    },
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn write_or_check(root: &Path, rel: &Path, content: &[u8], check: bool) -> Result<bool, String> {
    let full = root.join(rel);
    if fs::read(&full).ok().as_deref() == Some(content) {
        return Ok(false);
    }
    if check {
        return Ok(true);
    }
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create {}: {err}", parent.display()))?;
    }
    fs::write(&full, content)
        .map_err(|err| format!("failed to write {}: {err}", full.display()))?;
    Ok(false)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let root = workspace_root();

    match cli.command {
        Command::Ir { check, binary, out } => {
            let manifest = polyglot_core::export_ir(&binary);
            if let Err(err) = manifest.validate() {
                eprintln!("invalid IR exported by polyglot-core: {err}");
                return ExitCode::FAILURE;
            }
            let mut rendered =
                serde_json::to_string_pretty(&manifest).expect("IR serializes to JSON");
            rendered.push('\n');

            match write_or_check(&root, &out, rendered.as_bytes(), check) {
                Ok(true) => {
                    eprintln!("Stale IR file: {}. Run `just ports`.", out.display());
                    ExitCode::FAILURE
                }
                Ok(false) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Gen { check, ir } => {
            let ir_path = root.join(&ir);
            let raw = match fs::read_to_string(&ir_path) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("failed to read {}: {err}", ir_path.display());
                    return ExitCode::FAILURE;
                }
            };
            let manifest: IrManifest = match serde_json::from_str(&raw) {
                Ok(m) => m,
                Err(err) => {
                    eprintln!("invalid IR in {}: {err}", ir_path.display());
                    return ExitCode::FAILURE;
                }
            };

            let files = match generate_all(&manifest) {
                Ok(f) => f,
                Err(err) => {
                    eprintln!("codegen failed: {err}");
                    return ExitCode::FAILURE;
                }
            };

            let mut stale = Vec::new();
            for file in files {
                match write_or_check(&root, Path::new(&file.path), file.content.as_bytes(), check) {
                    Ok(true) => stale.push(file.path),
                    Ok(false) => {}
                    Err(err) => {
                        eprintln!("{err}");
                        return ExitCode::FAILURE;
                    }
                }
            }

            if !stale.is_empty() {
                eprintln!("Stale generated artifacts. Run `just gen`:");
                for path in stale {
                    eprintln!("  {path}");
                }
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
    }
}
