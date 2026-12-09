//! Explicit source-only compatibility test against the pinned CBPF checkout.

use cbpf_remote_model_execution::{FailureKind, RunResult, run_fixture, run_model};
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

// The upstream Python reference compares numeric values, not JSON integer
// vs float encodings. These fixtures contain only small exact dimensions.
// Require identical keys, array order, types other than numbers, and exact
// numeric equality; no geometry tolerance or missing-field allowance.
fn equal_ir(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            a == b || a.as_f64().zip(b.as_f64()).is_some_and(|(x, y)|
                x.abs() <= 1000.0 && y.abs() <= 1000.0 && x == y)
        }
        (Value::Array(a), Value::Array(b)) =>
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal_ir(x, y)),
        (Value::Object(a), Value::Object(b)) =>
            a.len() == b.len() && a.iter().all(|(key, value)|
                b.get(key).is_some_and(|expected| equal_ir(value, expected))),
        _ => actual == expected,
    }
}

fn assert_ir(actual: &Value, expected: &Value) {
    assert!(equal_ir(actual, expected), "actual={actual}, expected={expected}");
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
    assert_ir(&first.value["ir"], &expected);
    let mut repeated = Vec::new();
    for _ in 0..5 {
        let result = load(&python, &root, "absolute_box/model.py", &source);
        assert_ir(&result.value["ir"], &expected);
        repeated.push(observation(&result));
    }

    let second = load(&python, &root, "second.py", "from cbpf import Box\nmodel = Box(20, 30, 40)");
    assert_ir(&second.value["ir"]["objects"][0]["geometry"],
        &json!({"type": "box", "length": 20, "width": 30, "height": 40}));
    let error = run_fixture(
        &python,
        &fixture(&root, "invalid.py", "from cbpf import Box\nmodel = Box("),
        TIMEOUT,
    ).unwrap_err();
    assert_eq!(error.kind, FailureKind::Runtime);
    assert!(error.diagnostic.contains("invalid.py") || error.diagnostic.contains("SYNTAX"),
        "{}", error.diagnostic);
    let recovery = load(&python, &root, "absolute_box/model.py", &source);
    assert_ir(&recovery.value["ir"], &expected);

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


#[test]
#[ignore = "requires the explicit qualified CBPF source checkout"]
fn executes_actual_cbpf_native_command() {
    let root = PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").expect("CBPF source checkout"));
    let python = PathBuf::from(std::env::var_os("CBPF_TEST_PYTHON").expect("CPython path"));
    let example = root.join("examples/absolute_box");
    let source = std::fs::read_to_string(example.join("model.py")).unwrap();
    let fixture_data: Value = serde_json::from_slice(
        &std::fs::read(example.join("connector-fixture.json")).unwrap(),
    ).unwrap();
    let native = fixture_data.as_array().unwrap().iter().find(|row|
        row["request"]["params"]["name"] == "execute").unwrap();
    let request = &native["request"]["params"]["arguments"];
    let response: Value = serde_json::from_str(
        native["response"]["result"]["content"][0]["text"].as_str().unwrap(),
    ).unwrap();
    let mut calls = 0;
    let mut callback_ms = Vec::new();
    let result = run_model(&python, &root, "absolute_box/model.py", &source, TIMEOUT, |command, params, _| {
        let started = std::time::Instant::now();
        calls += 1;
        if calls != 1 || request["command"].as_str() != Some(command)
            || !equal_ir(params, &request["params"]) {
            return Err(format!("unexpected native request: {command} {params}"));
        }
        callback_ms.push(started.elapsed().as_secs_f64() * 1000.0);
        Ok(response.clone())
    }).unwrap();
    assert_eq!(calls, 1);
    assert_eq!(result.value["backend"], "solidcraft");
    assert_eq!(result.value["bodies"], response["created_bodies"]);
    assert_eq!(result.value["bodies"], json!(["FixtureBody"]));

    let mut refused = 0;
    let error = run_model(&python, &root, "absolute_box/model.py", &source, TIMEOUT, |_, _, _| {
        refused += 1;
        Err("synthetic native refusal".into())
    }).unwrap_err();
    assert_eq!(refused, 1);
    assert_eq!(error.kind, FailureKind::CallbackRejected);
    let recovery = run_model(&python, &root, "absolute_box/model.py", &source, TIMEOUT,
        |command, params, _| {
            if request["command"].as_str() == Some(command) && equal_ir(params, &request["params"]) {
                Ok(response.clone())
            } else {
                Err("unexpected recovery request".into())
            }
        }).unwrap();
    assert_eq!(recovery.value["bodies"], json!(["FixtureBody"]));
    println!("I016_CALLBACK_EVIDENCE {}", json!({
        "result": result.value,
        "total_ms": result.elapsed.as_secs_f64() * 1000.0,
        "handler_ms": callback_ms,
        "native_request": request,
        "native_response": response,
        "refused": refused,
        "recovery_ms": recovery.elapsed.as_secs_f64() * 1000.0,
        "synthetic": true
    }));
}

#[cfg(feature = "embedded-python")]
#[test]
#[ignore = "requires pinned CBPF source and explicit RustPython qualification"]
fn rustpython_actual_ir_parity() {
    // The upstream embedded interpreter needs more stack than libtest defaults.
    std::thread::Builder::new().stack_size(32 * 1024 * 1024).spawn(|| {
        use cbpf_remote_model_execution::embedded::load_ir;
        let root = PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").expect("Pinned source"));
        let example = root.join("examples/absolute_box");
        let source = std::fs::read_to_string(example.join("model.py")).unwrap();
        let expected: Value = serde_json::from_slice(
            &std::fs::read(example.join("expected-ir.yml")).unwrap()).unwrap();
        let first = load_ir(&root, "absolute_box/model.py", &source).unwrap();
        assert_ir(&first, &expected);
        let invalid = load_ir(&root, "invalid.py", "from cbpf import Box\nmodel = Box(");
        assert!(invalid.is_err(), "Invalid source succeeded");
        let second = load_ir(&root, "absolute_box/model.py", &source).unwrap();
        assert_ir(&second, &expected);
        println!("I023_RUSTPYTHON_IR_PARITY {}", json!({"reference_equal":true,
            "invalid_refused":true,"recovery_equal":true,"interpreter":"RustPython 0.6.1"}));
    }).unwrap().join().unwrap();
}

#[cfg(feature = "embedded-python")]
#[test]
#[ignore = "requires explicit qualified CBPF and embedded worker"]
fn rustpython_actual_callback_parity() {
    use cbpf_remote_model_execution::{run_embedded_model, run_worker_fixture};
    let root = PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").unwrap());
    let stdlib = Path::new(rustpython_pylib::LIB_PATH);
    let worker = Path::new(env!("CARGO_BIN_EXE_cbpf-model-worker"));
    let example = root.join("examples/absolute_box");
    let source = std::fs::read_to_string(example.join("model.py")).unwrap();
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(example.join("connector-fixture.json")).unwrap()).unwrap();
    let native = fixture.as_array().unwrap().iter().find(|row|
        row["request"]["params"]["name"] == "execute").unwrap();
    let request = &native["request"]["params"]["arguments"];
    let response: Value = serde_json::from_str(
        native["response"]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let budget = Duration::from_secs(30);
    let mut timings = Vec::new();
    for _ in 0..2 {
        let mut calls = 0;
        let result = run_embedded_model(worker, stdlib, &root, "absolute_box/model.py", &source, budget,
            |name, params, _| {
                calls += 1;
                if calls != 1 || request["command"].as_str() != Some(name) || !equal_ir(params, &request["params"]) {
                    return Err(format!("Unexpected native request: {name} {params}"));
                }
                Ok(response.clone())
            }).unwrap();
        assert_eq!(calls, 1);
        assert_eq!(result.value["backend"], "solidcraft");
        assert_eq!(result.value["bodies"], response["created_bodies"]);
        timings.push(result.elapsed.as_secs_f64()*1000.0);
    }
    let mut calls = 0;
    let refused = run_embedded_model(worker, stdlib, &root, "absolute_box/model.py", &source, budget,
        |_, _, _| { calls += 1; Err("fixture refusal".into()) }).unwrap_err();
    assert_eq!(calls, 1);
    assert_eq!(refused.kind, FailureKind::CallbackRejected);
    let invalid = run_embedded_model(worker, stdlib, &root, "invalid.py",
        "from cbpf import Box\nmodel = Box(", budget, |_,_,_| panic!("Invalid source called native handler"))
        .unwrap_err();
    assert_eq!(invalid.kind, FailureKind::Runtime);
    // Require evidence that the worker reached the loop, not merely that VM startup timed out.
    let mut started = false;
    let timed = run_worker_fixture(worker, stdlib,
        "call('started', '{}')\nwhile True: pass", budget,
        |command, params, _| {
            assert_eq!(command, "started");
            assert_eq!(params, &json!({}));
            assert!(!started);
            started = true;
            Ok(json!({}))
        }).unwrap_err();
    assert!(started, "Worker never reached the infinite-loop fixture");
    assert_eq!(timed.kind, FailureKind::Timeout);
    let recovered_model = run_embedded_model(worker, stdlib, &root,
        "absolute_box/model.py", &source, budget, |name, params, _| {
            if request["command"].as_str() == Some(name) && equal_ir(params, &request["params"]) {
                Ok(response.clone())
            } else {
                Err("Unexpected recovery request".into())
            }
        }).unwrap();
    assert_eq!(recovered_model.value["bodies"], response["created_bodies"]);
    let recovered = run_worker_fixture(worker, stdlib, "result = {'ok': True}", budget,
        |_,_,_| panic!("Unexpected callback")).unwrap();
    assert_eq!(recovered.value, json!({"ok":true}));
    println!("I023_WORKER_PARITY {}", json!({"actual_cbpf":true,"callback_timings_ms":timings,
        "refused":true,"invalid_source":true,"loop_started":started,"timeout":true,"model_recovery":true,"recovery":true}));
}

#[cfg(feature = "embedded-python")]
#[test]
#[ignore = "requires pinned primitive fixtures and explicit RustPython qualification"]
fn rustpython_actual_primitive_callback_parity() {
    use cbpf_remote_model_execution::run_embedded_model;
    let root = PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").unwrap());
    let stdlib = Path::new(rustpython_pylib::LIB_PATH);
    let worker = Path::new(env!("CARGO_BIN_EXE_cbpf-model-worker"));
    for name in ["absolute_sphere", "cylinder_z"] {
        let example = root.join("examples").join(name);
        let source = std::fs::read_to_string(example.join("model.py")).unwrap();
        let data: Value = serde_json::from_slice(
            &std::fs::read(example.join("connector-fixture.json")).unwrap()).unwrap();
        let native: Vec<_> = data.as_array().unwrap().iter().filter(|row|
            row["request"]["params"]["name"] == "execute").collect();
        assert_eq!(native.len(), 1);
        let request = &native[0]["request"]["params"]["arguments"];
        let response: Value = serde_json::from_str(
            native[0]["response"]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        let mut calls = 0;
        let result = run_embedded_model(worker, stdlib, &root,
            &format!("{name}/model.py"), &source, Duration::from_secs(30), |command, params, _| {
                calls += 1;
                if calls != 1 || request["command"].as_str() != Some(command)
                    || !equal_ir(params, &request["params"]) {
                    return Err(format!("Unexpected {name} native request: {command} {params}"));
                }
                Ok(response.clone())
            }).unwrap();
        assert_eq!(calls, 1);
        assert_eq!(result.value["backend"], "solidcraft");
        assert_eq!(result.value["bodies"], response["created_bodies"]);
        println!("I018_WORKER_PARITY {} {}", name, json!({"request":request,
            "elapsed_ms":result.elapsed.as_secs_f64()*1000.0, "reference_equal":true}));
    }
}

#[cfg(feature = "embedded-python")]
#[test]
#[ignore = "requires pinned source and actual embedded worker"]
fn rustpython_actual_large_source_frame() {
    use cbpf_remote_model_execution::{run_embedded_model, MODEL_SOURCE_LIMIT};
    let root = PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").unwrap());
    let stdlib = Path::new(rustpython_pylib::LIB_PATH);
    let worker = Path::new(env!("CARGO_BIN_EXE_cbpf-model-worker"));
    let example = root.join("examples/absolute_box");
    let original = std::fs::read_to_string(example.join("model.py")).unwrap();
    let source = format!("# {}\n{}", "é🧰".repeat(8192), original);
    assert!(source.len() > 32768 && source.len() < MODEL_SOURCE_LIMIT);
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(example.join("connector-fixture.json")).unwrap()).unwrap();
    let native = fixture.as_array().unwrap().iter().find(|row|
        row["request"]["params"]["name"] == "execute").unwrap();
    let request = &native["request"]["params"]["arguments"];
    let response: Value = serde_json::from_str(
        native["response"]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let mut calls = 0;
    let result = run_embedded_model(worker, stdlib, &root, "large.py", &source, Duration::from_secs(30),
        |command, params, _| {
            calls += 1;
            assert_eq!(request["command"].as_str(), Some(command));
            assert!(equal_ir(params, &request["params"]));
            Ok(response.clone())
        }).unwrap();
    assert_eq!(calls, 1);
    assert_eq!(result.value["bodies"], response["created_bodies"]);
    println!("I025_LARGE_SOURCE_EVIDENCE {}", json!({"source_bytes":source.len(),"elapsed_ms":result.elapsed.as_secs_f64()*1000.0}));
    let error = run_embedded_model(worker, stdlib, &root, "too-large.py", &"x".repeat(MODEL_SOURCE_LIMIT+1),
        Duration::from_secs(30), |_,_,_| panic!("oversized source must not call CAD")).unwrap_err();
    assert_eq!(error.kind, cbpf_remote_model_execution::FailureKind::InvalidInput);
}
