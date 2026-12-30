//! `poly parity`: replay `vectors/` through the executable and every target's harness.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use poly_codegen::Selected;
use poly_contract::emit::{ENV_BIN_VAR, ENV_VECTORS_DIR};
use serde::Deserialize;
use serde_json::Value;

use crate::exe;

#[derive(Deserialize)]
struct VectorInput {
    port: String,
    input: Value,
}

/// A vector: its file name, input, and expected envelope.
struct Vector {
    name: String,
    input: VectorInput,
    expected: Value,
}

fn load(vectors: &Path) -> Result<Vec<Vector>, String> {
    let input_dir = vectors.join("input");
    let mut paths: Vec<PathBuf> = fs::read_dir(&input_dir)
        .map_err(|err| format!("cannot read {}: {err}", input_dir.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    if paths.is_empty() {
        return Err(format!(
            "no parity vectors found in {}",
            input_dir.display()
        ));
    }
    paths
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let read = |p: &Path| {
                fs::read_to_string(p).map_err(|err| format!("cannot read {}: {err}", p.display()))
            };
            let input = serde_json::from_str(&read(&path)?)
                .map_err(|err| format!("{}: {err}", path.display()))?;
            let expected_path = vectors.join("expected").join(&name);
            let expected = serde_json::from_str(&read(&expected_path)?)
                .map_err(|err| format!("{}: {err}", expected_path.display()))?;
            Ok(Vector {
                name,
                input,
                expected,
            })
        })
        .collect()
}

/// Call the executable the way every exe-lane shim does: `call <port> --json`, JSON on stdin.
fn call_exe(exe: &Path, vector: &Vector) -> Result<Value, String> {
    let payload = serde_json::to_string(&vector.input.input).map_err(|err| err.to_string())?;
    let mut child = Command::new(exe)
        .args(["call", &vector.input.port, "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("failed to start {}: {err}", exe.display()))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload.as_bytes())
            .map_err(|err| format!("failed to write stdin: {err}"))?;
    }
    let output = child.wait_with_output().map_err(|err| err.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let raw = stdout.trim();
    if raw.is_empty() {
        return Err(format!(
            "empty stdout (exit {}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_str(raw).map_err(|err| format!("invalid JSON ({err}): {raw}"))
}

pub struct Outcome {
    pub ran: Vec<String>,
    pub skipped: Vec<String>,
    pub failures: usize,
    pub vectors: usize,
}

pub fn run(
    root: &Path,
    exe: &Path,
    vectors_dir: &Path,
    selected: &[Selected<'_>],
) -> Result<Outcome, String> {
    let vectors = load(vectors_dir)?;
    let exe_name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "exe".to_owned());
    let mut outcome = Outcome {
        ran: vec![exe_name.clone()],
        skipped: Vec::new(),
        failures: 0,
        vectors: vectors.len(),
    };

    // 1. The executable itself: the floor every exe-lane target stands on.
    for vector in &vectors {
        match call_exe(exe, vector) {
            Ok(actual) if actual == vector.expected => println!("  ✓ {exe_name} {}", vector.name),
            Ok(actual) => {
                eprintln!("  ✗ {exe_name} {}", vector.name);
                eprintln!("    expected: {}", vector.expected);
                eprintln!("    actual:   {actual}");
                outcome.failures += 1;
            }
            Err(err) => {
                eprintln!("  ✗ {exe_name} {} — {err}", vector.name);
                outcome.failures += 1;
            }
        }
    }

    // 2. Every selected target that ships a harness, through its own toolchain.
    for sel in selected {
        let id = sel.target.id();
        let Some(parity) = sel.target.parity() else {
            continue;
        };
        let Some(runner) = parity
            .runners
            .iter()
            .find(|runner| runner.first().is_some_and(|program| exe::on_path(program)))
        else {
            let wanted: Vec<&str> = parity
                .runners
                .iter()
                .filter_map(|r| r.first().copied())
                .collect();
            println!("  ⊘ {id} skipped (none of {} installed)", wanted.join(", "));
            outcome
                .skipped
                .push(format!("{id} (needs {})", wanted.join(" | ")));
            continue;
        };

        let dir = root.join(&sel.out_dir);
        let output = Command::new(runner[0])
            .args(&runner[1..])
            .current_dir(&dir)
            .env(ENV_BIN_VAR, exe)
            .env(ENV_VECTORS_DIR, vectors_dir)
            .envs(parity.env.iter().copied())
            .stdin(Stdio::null())
            .output()
            .map_err(|err| {
                format!(
                    "failed to run {} in {}: {err}",
                    runner.join(" "),
                    dir.display()
                )
            })?;
        outcome.ran.push(id.to_owned());

        let stdout = String::from_utf8_lossy(&output.stdout);
        if output.status.success() {
            if stdout.contains('✓') {
                print!("{stdout}");
            } else {
                println!("  ✓ {id} — {} vectors", vectors.len());
            }
        } else {
            eprintln!("  ✗ {id} ({})", runner.join(" "));
            eprint!("{stdout}");
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
            outcome.failures += 1;
        }
    }

    Ok(outcome)
}
