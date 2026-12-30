//! `poly.toml`: everything `poly` needs to know about a workspace, so nothing is hardcoded.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

pub const FILE: &str = "poly.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Targets `gen` and `parity` run, by id or alias.
    pub targets: Vec<String>,
    pub cargo: Cargo,
    #[serde(default)]
    pub paths: Paths,
    /// `[target.<id>]` settings handed to each target.
    #[serde(default)]
    pub target: BTreeMap<String, BTreeMap<String, String>>,
}

/// The cargo crate whose executable serves every exe-lane target.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cargo {
    pub package: String,
    pub bin: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Paths {
    pub manifest: String,
    pub dist: String,
    pub vectors: String,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            manifest: "ports.json".to_owned(),
            dist: "dist".to_owned(),
            vectors: "vectors".to_owned(),
        }
    }
}

/// The workspace root (the folder holding `poly.toml`) and its parsed config.
pub struct Workspace {
    pub root: PathBuf,
    pub config: Config,
}

impl Workspace {
    /// Use `root` if given, else walk up from the current directory to the first `poly.toml`.
    pub fn discover(root: Option<PathBuf>) -> Result<Self, String> {
        let root = match root {
            Some(root) => root,
            None => {
                let cwd = std::env::current_dir()
                    .map_err(|err| format!("cannot read the current directory: {err}"))?;
                cwd.ancestors()
                    .find(|dir| dir.join(FILE).is_file())
                    .map(Path::to_path_buf)
                    .ok_or_else(|| {
                        format!(
                            "no {FILE} found in {} or any parent (pass --root)",
                            cwd.display()
                        )
                    })?
            }
        };
        let path = root.join(FILE);
        let raw = fs::read_to_string(&path)
            .map_err(|err| format!("cannot read {}: {err}", path.display()))?;
        let config: Config =
            toml::from_str(&raw).map_err(|err| format!("invalid {}: {err}", path.display()))?;
        if config.targets.is_empty() {
            return Err(format!("{}: `targets` is empty", path.display()));
        }
        let root = root
            .canonicalize()
            .map_err(|err| format!("cannot resolve {}: {err}", root.display()))?;
        Ok(Self { root, config })
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_workspace_config_with_defaults() {
        let config: Config = toml::from_str(
            r#"
            targets = ["ts"]
            [cargo]
            package = "app"
            bin = "app"
            [target.wasm]
            out = "src/face"
            "#,
        )
        .unwrap();
        assert_eq!(config.paths.manifest, "ports.json");
        assert_eq!(config.target["wasm"]["out"], "src/face");
    }

    #[test]
    fn rejects_unknown_keys() {
        let err = toml::from_str::<Config>(
            "targets = []\ntypo = 1\n[cargo]\npackage = \"a\"\nbin = \"a\"\n",
        )
        .unwrap_err();
        assert!(err.to_string().contains("typo"), "{err}");
    }
}
