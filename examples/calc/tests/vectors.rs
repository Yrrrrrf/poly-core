//! In-process Rust parity: replay (`vectors/input/*.json` -> `vectors/expected/*.json`).

use std::fs;
use std::path::Path;

use poly_example_calc::registry;
use pretty_assertions::assert_eq;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct VectorInput {
    port: String,
    input: Value,
}

#[test]
fn replay_all_vectors_in_rust() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let input_dir = root.join("vectors/input");
    let expected_dir = root.join("vectors/expected");

    let registry = registry();
    let mut cases: Vec<_> = fs::read_dir(&input_dir)
        .expect("vectors/input exists")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "expected at least one parity vector");

    for input_path in cases {
        let name = input_path.file_name().unwrap();
        let expected_path = expected_dir.join(name);

        let raw_in = fs::read_to_string(&input_path).unwrap();
        let vec_in: VectorInput = serde_json::from_str(&raw_in).unwrap();
        let payload = serde_json::to_string(&vec_in.input).unwrap();

        let actual = serde_json::to_value(registry.call_envelope(&vec_in.port, &payload)).unwrap();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(&expected_path).unwrap()).unwrap();

        assert_eq!(actual, expected, "vector mismatch for {}", name.display());
    }
}
