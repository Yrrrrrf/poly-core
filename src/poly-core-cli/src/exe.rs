//! Finding programs: the cargo crate's executable, and runners on `PATH`.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::Workspace;

/// The cargo crate's executable: `--exe` if given, else build it with cargo.
pub fn resolve(ws: &Workspace, exe: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(exe) = exe {
        let exe = if exe.is_absolute() {
            exe
        } else {
            env::current_dir().map_err(|err| err.to_string())?.join(exe)
        };
        return if exe.is_file() {
            Ok(exe)
        } else {
            Err(format!("--exe {} does not exist", exe.display()))
        };
    }

    let cargo = &ws.config.cargo;
    let status = Command::new("cargo")
        .args([
            "build",
            "--quiet",
            "-p",
            &cargo.package,
            "--bin",
            &cargo.bin,
        ])
        .current_dir(&ws.root)
        .status()
        .map_err(|err| format!("failed to run cargo: {err}"))?;
    if !status.success() {
        return Err(format!(
            "cargo build -p {} --bin {} failed",
            cargo.package, cargo.bin
        ));
    }

    let path = target_dir(&ws.root)?.join("debug").join(format!(
        "{}{}",
        cargo.bin,
        env::consts::EXE_SUFFIX
    ));
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("built executable not found at {}", path.display()))
    }
}

/// Cargo's target directory for the workspace (honours `CARGO_TARGET_DIR` and config).
fn target_dir(root: &Path) -> Result<PathBuf, String> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|err| format!("failed to run cargo metadata: {err}"))?;
    if !output.status.success() {
        return Err("cargo metadata failed".to_owned());
    }
    let meta: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|err| format!("invalid cargo metadata: {err}"))?;
    meta["target_directory"]
        .as_str()
        .map(PathBuf::from)
        .ok_or_else(|| "cargo metadata has no target_directory".to_owned())
}

/// Whether `program` can be spawned: a path that exists, or a name found on `PATH`.
pub fn on_path(program: &str) -> bool {
    if program.contains(std::path::MAIN_SEPARATOR) {
        return Path::new(program).is_file();
    }
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| {
        let candidate = dir.join(program);
        candidate.is_file()
            || dir
                .join(format!("{program}{}", env::consts::EXE_SUFFIX))
                .is_file()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_on_path() {
        assert!(on_path("cargo"));
        assert!(!on_path("definitely-not-a-real-program-poly"));
    }
}
