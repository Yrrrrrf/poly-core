//! `poly` — the poly-core developer tool. Never shipped to end users.
//!
//! Driven by `poly.toml` (found by walking up from the current directory), so the same
//! binary serves any workspace and any cargo crate:
//!
//! * `poly ir`      — ask the cargo crate's executable for its manifest → `ports.json`
//! * `poly gen`     — run every configured target over `ports.json`
//! * `poly parity`  — replay `vectors/` through the executable and every target's harness
//! * `poly targets` — list the targets this build links in
//!
//! `ir` and `gen` take `--check` so CI fails whenever anything generated is stale.

mod config;
mod exe;
mod parity;
mod targets;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use poly_codegen::{Selected, Targets};
use poly_contract::{Lane, Manifest};

use crate::config::Workspace;

#[derive(Debug, Parser)]
#[command(name = "poly", version, about = "poly-core developer & codegen tool")]
struct Cli {
    /// Workspace root (the folder holding poly.toml). Default: search upward from here.
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,

    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Export the manifest from the cargo crate's executable (or verify it is up to date).
    Ir {
        /// Fail instead of writing if the manifest is stale.
        #[arg(long)]
        check: bool,

        /// Use this executable instead of building `[cargo]` from poly.toml.
        #[arg(long, value_name = "PATH")]
        exe: Option<PathBuf>,
    },

    /// Generate every target from the manifest (or verify they are up to date).
    Gen {
        /// Fail instead of writing if any generated file is stale.
        #[arg(long)]
        check: bool,

        /// Only these targets (id or alias). Default: `targets` in poly.toml.
        #[arg(long = "target", short = 't', value_name = "ID")]
        only: Vec<String>,
    },

    /// Replay parity vectors through the executable and every target's harness.
    Parity {
        /// Fail if any target's toolchain is missing instead of skipping it.
        #[arg(long)]
        strict: bool,

        /// Use this executable instead of building `[cargo]` from poly.toml.
        #[arg(long, value_name = "PATH")]
        exe: Option<PathBuf>,

        /// Only these targets (id or alias). Default: `targets` in poly.toml.
        #[arg(long = "target", short = 't', value_name = "ID")]
        only: Vec<String>,
    },

    /// List the targets this build of `poly` links in.
    Targets,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let targets = targets::builtin();
    let result = Workspace::discover(cli.root).and_then(|ws| match cli.command {
        Cmd::Ir { check, exe } => ir(&ws, check, exe),
        Cmd::Gen { check, only } => generate(&ws, &targets, check, &only),
        Cmd::Parity { strict, exe, only } => parity(&ws, &targets, strict, exe, &only),
        Cmd::Targets => {
            list(&ws, &targets);
            Ok(())
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("poly: {err}");
            ExitCode::FAILURE
        }
    }
}

/// Write `content` to `root/rel`, or with `check` only report whether it differs.
/// Returns `true` when the file is stale.
fn write_or_check(root: &Path, rel: &str, content: &[u8], check: bool) -> Result<bool, String> {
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

fn ir(ws: &Workspace, check: bool, exe: Option<PathBuf>) -> Result<(), String> {
    let exe = exe::resolve(ws, exe)?;
    let output = Command::new(&exe)
        .arg("ir")
        .output()
        .map_err(|err| format!("failed to run {} ir: {err}", exe.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} ir failed: {}",
            exe.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let manifest: Manifest = serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("{} ir printed an invalid manifest: {err}", exe.display()))?;
    manifest
        .validate()
        .map_err(|err| format!("invalid manifest from {}: {err}", exe.display()))?;
    let mut rendered = serde_json::to_string_pretty(&manifest).map_err(|err| err.to_string())?;
    rendered.push('\n');

    let rel = &ws.config.paths.manifest;
    if write_or_check(&ws.root, rel, rendered.as_bytes(), check)? {
        return Err(format!("stale manifest: {rel}. Run `just ports`."));
    }
    Ok(())
}

fn read_manifest(ws: &Workspace) -> Result<Manifest, String> {
    let path = ws.path(&ws.config.paths.manifest);
    let raw = fs::read_to_string(&path)
        .map_err(|err| format!("failed to read {} (run `poly ir`): {err}", path.display()))?;
    serde_json::from_str(&raw)
        .map_err(|err| format!("invalid manifest in {}: {err}", path.display()))
}

fn selection<'a>(
    ws: &Workspace,
    targets: &'a Targets,
    only: &[String],
) -> Result<Vec<Selected<'a>>, String> {
    let names = if only.is_empty() {
        &ws.config.targets
    } else {
        only
    };
    poly_codegen::select(targets, names, &ws.config.target, &ws.config.paths.dist)
        .map_err(|err| err.to_string())
}

fn generate(ws: &Workspace, targets: &Targets, check: bool, only: &[String]) -> Result<(), String> {
    let manifest = read_manifest(ws)?;
    let selected = selection(ws, targets, only)?;
    let files = poly_codegen::generate(&manifest, &selected).map_err(|err| err.to_string())?;

    let mut stale = Vec::new();
    for file in &files {
        if write_or_check(&ws.root, &file.path, file.content.as_bytes(), check)? {
            stale.push(format!("{} ({})", file.path, file.target));
        }
    }
    if !stale.is_empty() {
        return Err(format!(
            "stale generated files. Run `just gen`:\n  {}",
            stale.join("\n  ")
        ));
    }
    Ok(())
}

fn parity(
    ws: &Workspace,
    targets: &Targets,
    strict: bool,
    exe: Option<PathBuf>,
    only: &[String],
) -> Result<(), String> {
    let selected = selection(ws, targets, only)?;
    let exe = exe::resolve(ws, exe)?;
    let vectors = ws.path(&ws.config.paths.vectors);
    let outcome = parity::run(&ws.root, &exe, &vectors, &selected)?;

    if strict && !outcome.skipped.is_empty() {
        return Err(format!(
            "strict parity failed: skipped {}",
            outcome.skipped.join(", ")
        ));
    }
    if outcome.failures > 0 {
        return Err(format!(
            "parity failed: {} executable/target failure(s)",
            outcome.failures
        ));
    }
    let skip_note = if outcome.skipped.is_empty() {
        String::new()
    } else {
        format!(" [skipped: {}]", outcome.skipped.join(", "))
    };
    println!(
        "✓ parity green — {} vectors across {}{skip_note}",
        outcome.vectors,
        outcome.ran.join(", ")
    );
    Ok(())
}

fn list(ws: &Workspace, targets: &Targets) {
    println!(
        "{:<12} {:<18} {:<10} {:<9} {:<28} parity",
        "id", "aliases", "lane", "enabled", "output"
    );
    for target in targets.iter() {
        let enabled = ws.config.targets.iter().any(|name| target.answers_to(name));
        let options = ws
            .config
            .target
            .get(target.id())
            .cloned()
            .unwrap_or_default();
        let cx = poly_contract::EmitCx { options };
        let out = poly_codegen::out_dir(target, &cx, &ws.config.paths.dist)
            .unwrap_or_else(|_| "(needs [target] out)".to_owned());
        let lane = match target.lane() {
            Lane::Exe => "exe",
            Lane::InProcess => "in-process",
        };
        let parity = match target.parity() {
            None => "—".to_owned(),
            Some(parity) => parity
                .runners
                .iter()
                .filter_map(|r| r.first().copied())
                .find(|program| exe::on_path(program))
                .map(|program| format!("via {program}"))
                .unwrap_or_else(|| "toolchain missing".to_owned()),
        };
        println!(
            "{:<12} {:<18} {:<10} {:<9} {:<28} {parity}",
            target.id(),
            target.aliases().join(","),
            lane,
            if enabled { "yes" } else { "no" },
            out
        );
    }
}
