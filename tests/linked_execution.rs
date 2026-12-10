//! Exercise the actual linked application, not an interpreter test executable.

use cbpf_remote_model_execution::{run_linked_model, run_self_fixture, FailureKind, MODEL_SOURCE_LIMIT};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

const BUDGET: Duration = Duration::from_secs(30);

mod support;
use support::app;

fn example(name: &str) -> PathBuf {
    std::env::var_os("CBPF_TEST_ROOT").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join("vendor/cbpf/examples").join(name)
}

fn evidence(name: &str, observed: &Value) {
    println!("I026 {name} {observed}");
    if let Some(root) = std::env::var_os("CBPF_TEST_EVIDENCE") {
        std::fs::write(PathBuf::from(root).join(format!("{name}.json")),
            serde_json::to_string_pretty(observed).unwrap()).unwrap();
    }
}

fn equal(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => a == b || a.as_f64().zip(b.as_f64())
            .is_some_and(|(x, y)| x.abs() <= 1000.0 && y.abs() <= 1000.0 && x == y),
        (Value::Array(a), Value::Array(b)) =>
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(x, y)),
        (Value::Object(a), Value::Object(b)) =>
            a.len() == b.len() && a.iter().all(|(key, value)| b.get(key).is_some_and(|v| equal(value, v))),
        _ => actual == expected,
    }
}

fn fixture_steps(name: &str) -> (String, Vec<(Value, Value)>) {
    let root = example(name);
    let source = std::fs::read_to_string(root.join("model.py")).unwrap();
    let data: Value = serde_json::from_slice(&std::fs::read(root.join("connector-fixture.json")).unwrap()).unwrap();
    let native: Vec<_> = data.as_array().unwrap().iter().filter(|row|
        row["request"]["params"]["name"] == "execute").collect();
    let steps = native.iter().map(|row| {
        let request = row["request"]["params"]["arguments"].clone();
        let response: Value = serde_json::from_str(row["response"]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        (request, response)
    }).collect();
    (source, steps)
}

fn fixture(name: &str) -> (String, Value, Value) {
    let (source, mut steps) = fixture_steps(name);
    assert_eq!(steps.len(), 1);
    let (request, response) = steps.pop().unwrap();
    (source, request, response)
}

fn model(name: &str, large: bool) -> Value {
    let (source, request, response) = fixture(name);
    let source = if large { format!("# {}\n{source}", "é🧰".repeat(8192)) } else { source };
    if large { assert!(source.len() > 32768 && source.len() < MODEL_SOURCE_LIMIT); }
    let mut calls = 0;
    let result = run_linked_model(&app(), &format!("{name}/model.py"), &source, BUDGET,
        |command, params, _| {
            calls += 1;
            assert_eq!(request["command"].as_str(), Some(command));
            assert!(equal(params, &request["params"]), "{params} != {}", request["params"]);
            Ok(response.clone())
        }).unwrap();
    assert_eq!(calls, 1);
    assert_eq!(result.value["backend"], "solidcraft");
    assert_eq!(result.value["bodies"], response["created_bodies"]);
    json!({"request":request,"result":result.value,"calls":calls,"source_bytes":source.len(),
        "elapsed_ms":result.elapsed.as_secs_f64()*1000.0,"reference_equal":true})
}

#[test]
fn linked_frozen_imports_and_model_ir() {
    let (source, _, _) = fixture("absolute_box");
    let script = format!("import sys\nimport _imp\nsys.path.clear()\nimport encodings\nimport cbpf\nfrom cbpf.forge import Forge\nresult = {{'cbpf': _imp.is_frozen('cbpf'), 'encodings': _imp.is_frozen('encodings'), 'ir': Forge().load_model({}, filename='absolute_box/model.py').to_dict()}}", json!(source));
    let observed = run_self_fixture(&app(), &script, BUDGET, |_,_,_| panic!("unexpected callback")).unwrap();
    assert_eq!(observed.value["cbpf"], true);
    assert_eq!(observed.value["encodings"], true);
    let expected: Value = serde_json::from_slice(&std::fs::read(example("absolute_box").join("expected-ir.yml")).unwrap()).unwrap();
    assert!(equal(&observed.value["ir"], &expected));
    evidence("linked-imports", &json!({"cbpf_frozen":true,"stdlib_frozen":true,"ir_equal":true,
        "elapsed_ms":observed.elapsed.as_secs_f64()*1000.0}));
}

#[test]
fn linked_box_sphere_cylinder_and_large_source() {
    let mut observed = serde_json::Map::new();
    for name in ["absolute_box", "absolute_sphere", "cylinder_z"] {
        observed.insert(name.into(), model(name, false));
    }
    observed.insert("large_box".into(), model("absolute_box", true));
    let error = run_linked_model(&app(), "too-large.py", &"x".repeat(MODEL_SOURCE_LIMIT+1),
        BUDGET, |_,_,_| panic!("oversized source reached CAD")).unwrap_err();
    assert_eq!(error.kind, FailureKind::InvalidInput);
    observed.insert("oversize".into(), json!({"kind":"InvalidInput","limit_bytes":MODEL_SOURCE_LIMIT}));
    evidence("linked-callbacks", &Value::Object(observed));
}

#[test]
fn linked_refusal_timeout_and_recovery() {
    let (source, _, _) = fixture("absolute_box");
    let invalid = run_linked_model(&app(), "invalid.py", "from cbpf import Box\nmodel = Box(", BUDGET,
        |_,_,_| panic!("invalid source reached CAD")).unwrap_err();
    assert_eq!(invalid.kind, FailureKind::Runtime);
    let refused = run_linked_model(&app(), "absolute_box/model.py", &source, BUDGET,
        |_,_,_| Err("reference refusal".into())).unwrap_err();
    assert_eq!(refused.kind, FailureKind::CallbackRejected);
    let mut started = false;
    let error = run_self_fixture(&app(), "call('started', '{}')\nwhile True: pass",
        Duration::from_secs(8), |command, params, _| {
            assert_eq!(command, "started");
            assert_eq!(params, &json!({}));
            assert!(!started);
            started = true;
            Ok(json!({}))
        }).unwrap_err();
    assert!(started, "model code never entered the loop");
    assert_eq!(error.kind, FailureKind::Timeout);
    assert!(error.elapsed < Duration::from_secs(12));
    let recovered = model("absolute_box", false);
    evidence("linked-recovery", &json!({"invalid":"Runtime","refusal":"CallbackRejected",
        "loop_started":started,"timeout":"Timeout","timeout_ms":error.elapsed.as_secs_f64()*1000.0,
        "recovery":recovered}));
}

#[test]
fn linked_box_boolean_callbacks() {
    let mut observed = serde_json::Map::new();
    for name in ["cut", "join", "intersect"] {
        let (source, steps) = fixture_steps(name);
        assert_eq!(steps.len(), 2);
        let mut calls = 0;
        let result = run_linked_model(&app(), &format!("{name}/model.py"), &source, BUDGET,
            |command, params, _| {
                let (request, response) = steps.get(calls).expect("Unexpected extra callback");
                assert_eq!(request["command"].as_str(), Some(command));
                assert!(equal(params, &request["params"]), "{params} != {}", request["params"]);
                calls += 1;
                Ok(response.clone())
            }).unwrap();
        assert_eq!(calls, 2);
        assert_eq!(result.value["backend"], "solidcraft");
        assert_eq!(result.value["bodies"], steps[1].1["bodies"]);
        observed.insert(name.into(), json!({"calls":calls,"reference_equal":true,
            "result":result.value,"elapsed_ms":result.elapsed.as_secs_f64()*1000.0}));
    }
    evidence("linked-booleans", &Value::Object(observed));
}

#[test]
fn linked_representative_model_callbacks() {
    let mut observed = serde_json::Map::new();
    for (name, count) in [("parameter_box", 6), ("sketch_plate", 5),
                           ("independent_bodies", 2), ("nested_components", 15)] {
        let (source, steps) = fixture_steps(name);
        assert_eq!(steps.len(), count);
        let mut calls = 0;
        let result = run_linked_model(&app(), &format!("{name}/model.py"), &source, BUDGET,
            |command, params, _| {
                let (request, response) = steps.get(calls).expect("Unexpected extra callback");
                assert_eq!(request["command"].as_str(), Some(command));
                assert!(equal(params, &request["params"]), "{params} != {}", request["params"]);
                calls += 1;
                Ok(response.clone())
            }).unwrap();
        assert_eq!(calls, count);
        assert_eq!(result.value["backend"], "solidcraft");
        observed.insert(name.into(), json!({"calls":calls,"reference_equal":true,
            "result":result.value,"elapsed_ms":result.elapsed.as_secs_f64()*1000.0}));
    }
    evidence("linked-representative-models", &Value::Object(observed));
}
