//! Explicit source-only compatibility test against the pinned CBPF checkout.

use cbpf_remote_model_execution::{FailureKind, RunResult, run_fixture};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ADAPTER: &str = include_str!("fixtures/load_model.py");
const TIMEOUT: Duration = Duration::from_secs(10);

fn fixture(root: &Path, filename: &str, source: &str) -> String {
    // JSON string literals are also valid Python string literals for these inputs.
    format!(
        "cbpf_source = {}\nmodel_filename = {}\nmodel_source = {}\n{}",
        json!(root.to_str().expect("UTF-8 source path")),
        json!(filename),
        json!(source),
        ADAPTER
    )
}

fn load(python: &Path, root: &Path, name: &str, source: &str) -> RunResult {
    run_fixture(python, &fixture(root, name, source), TIMEOUT).unwrap()
}

fn observation(result: &RunResult) -> Value {
    json!({
        "total_ms": result.elapsed.as_secs_f64() * 1000.0,
        "import_ms": result.value["import_ms"],
        "load_ms": result.value["load_ms"],
        "serialize_ms": result.value["serialize_ms"],
        "ir_bytes": result.value["ir_bytes"],
    })
}

#[test]
#[ignore = "requires the explicit qualified CBPF source checkout"]
fn loads_actual_cbpf_model() {
    let root = PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").expect("CBPF source checkout"));
    let python = PathBuf::from(std::env::var_os("CBPF_TEST_PYTHON").expect("CPython path"));
    let example = root.join("examples/absolute_box");
    let source = std::fs::read_to_string(example.join("model.py")).unwrap();
    let expected: Value = serde_json::from_slice(
        &std::fs::read(example.join("expected-ir.yml")).unwrap(),
    ).unwrap();

    let first = load(&python, &root, "absolute_box/model.py", &source);
    assert_eq!(first.value["ir"], expected);
    let mut repeated = Vec::new();
    for _ in 0..5 {
        let result = load(&python, &root, "absolute_box/model.py", &source);
        assert_eq!(result.value["ir"], expected);
        repeated.push(observation(&result));
    }

    let second = load(&python, &root, "second.py", "from cbpf import Box\nmodel = Box(20, 30, 40)");
    assert_eq!(second.value["ir"]["objects"][0]["geometry"],
        json!({"type": "box", "length": 20, "width": 30, "height": 40}));
    let error = run_fixture(
        &python,
        &fixture(&root, "invalid.py", "from cbpf import Box\nmodel = Box("),
        TIMEOUT,
    ).unwrap_err();
    assert_eq!(error.kind, FailureKind::Runtime);
    assert!(error.diagnostic.contains("invalid.py") || error.diagnostic.contains("SYNTAX"),
        "{}", error.diagnostic);
    let recovery = load(&python, &root, "absolute_box/model.py", &source);
    assert_eq!(recovery.value["ir"], expected);

    println!("I014_CBPF_EVIDENCE {}", json!({
        "first": observation(&first),
        "repeated": repeated,
        "second": observation(&second),
        "recovery": observation(&recovery),
        "invalid_source": format!("{:?}", error.kind),
        "reference_equal": true,
        "cache_controlled": false
    }));
}
