//! `poly-codegen` — runs registered targets over a manifest and lays out their output.
//!
//! It knows no language by name: targets arrive as `Box<dyn Target>` (registered by the
//! tool that links them, `poly-cli`), and every path comes from the target or `poly.toml`.
//! Pure and synchronous: no file I/O, so the caller decides whether to write or `--check`.

use std::collections::{BTreeMap, HashMap};

use poly_contract::{EmitCx, GenError, Lane, Manifest, Target};

/// The set of targets a tool links in.
#[derive(Default)]
pub struct Targets {
    targets: Vec<Box<dyn Target>>,
}

impl Targets {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a target. Ids and aliases must not collide with an existing target.
    pub fn register(&mut self, target: Box<dyn Target>) -> Result<&mut Self, GenError> {
        let names = std::iter::once(target.id()).chain(target.aliases().iter().copied());
        for name in names {
            if let Some(existing) = self.find(name) {
                return Err(GenError::Config {
                    target: target.id(),
                    message: format!("name `{name}` is already taken by `{}`", existing.id()),
                });
            }
        }
        self.targets.push(target);
        Ok(self)
    }

    /// Look a target up by id or alias.
    pub fn find(&self, name: &str) -> Option<&dyn Target> {
        self.targets
            .iter()
            .find(|target| target.answers_to(name))
            .map(Box::as_ref)
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn Target> {
        self.targets.iter().map(Box::as_ref)
    }

    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }
}

/// One target chosen for a run, with its settings and resolved output directory.
pub struct Selected<'a> {
    pub target: &'a dyn Target,
    pub cx: EmitCx,
    /// Output directory relative to the workspace root (`/`-separated).
    pub out_dir: String,
}

/// Resolve the output directory: `[target.<id>] out`, else `<dist>/<default_dir>` for the
/// exe lane. In-process faces write into the cargo crate, so they must say where.
pub fn out_dir(target: &dyn Target, cx: &EmitCx, dist: &str) -> Result<String, GenError> {
    if let Some(out) = cx.option("out") {
        return Ok(out.trim_end_matches('/').to_owned());
    }
    match target.lane() {
        Lane::Exe => Ok(format!(
            "{}/{}",
            dist.trim_end_matches('/'),
            target.default_dir()
        )),
        Lane::InProcess => Err(GenError::Config {
            target: target.id(),
            message: format!(
                "in-process faces need `[target.{}] out = \"<folder inside the cargo crate>\"` in poly.toml",
                target.id()
            ),
        }),
    }
}

/// Pick targets by name, in the order given, with their `[target.<id>]` settings.
pub fn select<'a>(
    targets: &'a Targets,
    names: &[String],
    options: &BTreeMap<String, BTreeMap<String, String>>,
    dist: &str,
) -> Result<Vec<Selected<'a>>, GenError> {
    let mut selected: Vec<Selected<'a>> = Vec::with_capacity(names.len());
    for name in names {
        let target = targets.find(name).ok_or_else(|| GenError::Config {
            target: "poly",
            message: format!(
                "unknown target `{name}` (known: {})",
                targets
                    .iter()
                    .map(|t| t.id())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        })?;
        if selected.iter().any(|s| s.target.id() == target.id()) {
            continue;
        }
        let settings = options
            .get(target.id())
            .or_else(|| {
                target
                    .aliases()
                    .iter()
                    .find_map(|alias| options.get(*alias))
            })
            .cloned()
            .unwrap_or_default();
        let cx = EmitCx { options: settings };
        let out_dir = out_dir(target, &cx, dist)?;
        selected.push(Selected {
            target,
            cx,
            out_dir,
        });
    }
    Ok(selected)
}

/// A generated file, relative to the workspace root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutFile {
    pub target: &'static str,
    pub path: String,
    pub content: String,
}

/// Validate `manifest`, check every name each target would generate, run the targets, and
/// place each file under its target's
/// output directory. Two targets writing the same path is an error, never a silent overwrite.
pub fn generate(manifest: &Manifest, selected: &[Selected<'_>]) -> Result<Vec<OutFile>, GenError> {
    manifest.validate().map_err(GenError::InvalidManifest)?;
    let mut files = Vec::new();
    let mut owners: HashMap<String, &'static str> = HashMap::new();
    for sel in selected {
        poly_contract::naming::check(sel.target, manifest)?;
        for file in sel.target.emit(manifest, &sel.cx)? {
            let rel = file.path.trim_start_matches('/');
            if rel.split('/').any(|part| part == "..") {
                return Err(GenError::Config {
                    target: sel.target.id(),
                    message: format!(
                        "generated path `{}` escapes its output directory",
                        file.path
                    ),
                });
            }
            let path = format!("{}/{}", sel.out_dir, rel);
            if let Some(owner) = owners.insert(path.clone(), sel.target.id()) {
                return Err(GenError::Config {
                    target: sel.target.id(),
                    message: format!("`{path}` is also generated by `{owner}`"),
                });
            }
            files.push(OutFile {
                target: sel.target.id(),
                path,
                content: file.content,
            });
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use poly_contract::{GenFile, LatticeType, fixture};
    use pretty_assertions::assert_eq;

    use super::*;

    struct Fake {
        id: &'static str,
        lane: Lane,
        file: &'static str,
    }

    impl Target for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn aliases(&self) -> &'static [&'static str] {
            if self.id == "alpha" { &["a"] } else { &[] }
        }
        fn label(&self) -> &'static str {
            "Fake"
        }
        fn lane(&self) -> Lane {
            self.lane
        }
        fn type_name(&self, _ty: &LatticeType) -> String {
            String::new()
        }
        fn emit(&self, ir: &Manifest, cx: &EmitCx) -> Result<Vec<GenFile>, GenError> {
            let suffix = cx.option("suffix").unwrap_or("");
            Ok(vec![GenFile::new(
                self.file,
                format!("{}{suffix}", ir.ports.len()),
            )])
        }
    }

    fn targets() -> Targets {
        let mut t = Targets::new();
        t.register(Box::new(Fake {
            id: "alpha",
            lane: Lane::Exe,
            file: "src/a.txt",
        }))
        .unwrap();
        t.register(Box::new(Fake {
            id: "face",
            lane: Lane::InProcess,
            file: "face.rs",
        }))
        .unwrap();
        t
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn lays_out_exe_targets_under_dist_and_applies_options() {
        let t = targets();
        let mut options = BTreeMap::new();
        options.insert(
            "alpha".to_owned(),
            BTreeMap::from([("suffix".to_owned(), "!".to_owned())]),
        );
        let sel = select(&t, &names(&["a"]), &options, "dist/").unwrap();
        let files = generate(&fixture::compound(), &sel).unwrap();
        assert_eq!(
            files,
            vec![OutFile {
                target: "alpha",
                path: "dist/alpha/src/a.txt".to_owned(),
                content: "1!".to_owned(),
            }]
        );
    }

    #[test]
    fn in_process_faces_must_name_their_folder() {
        let t = targets();
        let err = select(&t, &names(&["face"]), &BTreeMap::new(), "dist")
            .err()
            .expect("missing `out` must fail");
        assert!(err.to_string().contains("[target.face] out"), "{err}");

        let options = BTreeMap::from([(
            "face".to_owned(),
            BTreeMap::from([("out".to_owned(), "crate/src/face".to_owned())]),
        )]);
        let sel = select(&t, &names(&["face"]), &options, "dist").unwrap();
        assert_eq!(sel[0].out_dir, "crate/src/face");
    }

    #[test]
    fn rejects_unknown_targets_duplicate_names_and_clashing_paths() {
        let mut t = targets();
        assert!(select(&t, &names(&["nope"]), &BTreeMap::new(), "dist").is_err());
        assert!(
            t.register(Box::new(Fake {
                id: "a",
                lane: Lane::Exe,
                file: "x",
            }))
            .is_err()
        );

        t.register(Box::new(Fake {
            id: "beta",
            lane: Lane::Exe,
            file: "src/a.txt",
        }))
        .unwrap();
        let options = BTreeMap::from([(
            "beta".to_owned(),
            BTreeMap::from([("out".to_owned(), "dist/alpha".to_owned())]),
        )]);
        let sel = select(&t, &names(&["alpha", "beta"]), &options, "dist").unwrap();
        let err = generate(&fixture::compound(), &sel).unwrap_err();
        assert!(
            err.to_string().contains("also generated by `alpha`"),
            "{err}"
        );
    }

    #[test]
    fn rejects_invalid_manifests_before_any_target_runs() {
        let t = targets();
        let sel = select(&t, &names(&["alpha"]), &BTreeMap::new(), "dist").unwrap();
        let mut ir = fixture::compound();
        ir.ports[0].output = "DoesNotExist".to_owned();
        assert!(matches!(
            generate(&ir, &sel),
            Err(GenError::InvalidManifest(_))
        ));
    }
}
