//! Verify the exact embedded WASM guest against pinned CBPF reference fixtures.
//! Real executable Run/Apply and geometry are verified by the control task.

use cbpf_remote_model_execution::{wasm::Execution, MODEL_SOURCE_LIMIT};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

fn engine() -> std::sync::MutexGuard<'static, Execution> {
    static ENGINE: OnceLock<Mutex<Execution>> = OnceLock::new();
    ENGINE.get_or_init(|| Mutex::new(Execution::embedded().unwrap())).lock().unwrap()
}

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/cbpf/examples").join(name)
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

fn execute_steps(engine: &mut Execution, source: &str, steps: &[(Value, Value)])
    -> cbpf_remote_model_execution::wasm::ExecutionResult {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let capture = observed.clone();
    let expected = steps.to_vec();
    let report = engine.run(source, move |name, params, _| {
        let mut rows = capture.lock().unwrap();
        let (request, response) = expected.get(rows.len()).ok_or("Unexpected extra callback")?;
        rows.push(json!({"command":name,"params":params}));
        if request["command"] != name || !equal(&params, &request["params"]) {
            return Err(format!("Unexpected reference callback: {name} {params}"));
        }
        Ok(response.clone())
    });
    let rows = observed.lock().unwrap();
    assert_eq!(rows.len(), steps.len(), "{report:?}");
    assert_eq!((report.attempts, report.accepted), (steps.len(), steps.len()), "{report:?}");
    assert!(rows.iter().zip(steps).all(|(actual,(request,_))| equal(actual,request)));
    let result = report.result.unwrap();
    assert_eq!(result.value["backend"], "solidcraft");
    result
}

fn model(engine: &mut Execution, name: &str, large: bool) -> Value {
    let (source, request, response) = fixture(name);
    let source = if large { format!("# {}\n{source}", "é🧰".repeat(8192)) } else { source };
    if large { assert!(source.len() > 32768 && source.len() < MODEL_SOURCE_LIMIT); }
    let result = execute_steps(engine, &source, &[(request.clone(), response.clone())]);
    assert_eq!(result.value["bodies"], response["created_bodies"]);
    json!({"request":request,"result":result.value,"calls":1,"source_bytes":source.len(),
        "elapsed_ms":result.elapsed.as_secs_f64()*1000.0,"reference_equal":true,
        "execution_engine":"wasm"})
}

#[test]
fn linked_frozen_imports_and_model_ir() {
    let (source, _, _) = fixture("absolute_box");
    // Assertions execute inside the real guest before CBPF constructs the IR.
    let source = format!("import _imp\nimport encodings\nimport cbpf\nassert _imp.is_frozen('cbpf')\nassert _imp.is_frozen('encodings')\n{source}");
    let observed = engine().validate_ir(&source).unwrap();
    let expected: Value = serde_json::from_slice(&std::fs::read(example("absolute_box").join("expected-ir.yml")).unwrap()).unwrap();
    assert!(equal(&observed.ir, &expected), "{:?}", observed.ir);
    evidence("linked-imports", &json!({"cbpf_frozen":true,"stdlib_frozen":true,"ir_equal":true,
        "execution_engine":"wasm","elapsed_ms":observed.elapsed.as_secs_f64()*1000.0}));
}

#[test]
fn linked_box_sphere_cylinder_and_large_source() {
    let mut engine = engine();
    let mut observed = serde_json::Map::new();
    for name in ["absolute_box", "absolute_sphere", "cylinder_z"] {
        observed.insert(name.into(), model(&mut engine, name, false));
    }
    observed.insert("large_box".into(), model(&mut engine, "absolute_box", true));
    let report = engine.run(&"x".repeat(MODEL_SOURCE_LIMIT+1), |_,_,_| panic!("oversized source reached CAD"));
    assert_eq!(report.attempts, 0);
    assert!(report.result.unwrap_err().message.contains("Invalid source size"));
    observed.insert("oversize".into(), json!({"kind":"InvalidInput","limit_bytes":MODEL_SOURCE_LIMIT}));
    evidence("linked-callbacks", &Value::Object(observed));
}

#[test]
fn linked_refusal_timeout_and_recovery() {
    let mut engine = engine();
    let (source, _, _) = fixture("absolute_box");
    let invalid = engine.run("from cbpf import Box\nmodel = Box(", |_,_,_| panic!("invalid source reached CAD"));
    assert_eq!(invalid.attempts, 0);
    assert!(invalid.result.unwrap_err().model_error);
    let refused = engine.run(&source, |_,_,_| Err("reference refusal".into()));
    assert_eq!(refused.denial.as_deref(), Some("reference refusal"));
    assert!(refused.result.is_err());
    let started = Instant::now();
    let report = engine.run("from cbpf import Box\nwhile True: pass", |_,_,_| panic!("loop reached CAD"));
    let elapsed = started.elapsed();
    assert_eq!(report.attempts, 0);
    let error = report.result.unwrap_err();
    assert_eq!(error.progress, 2, "{error:?}");
    assert!(matches!(error.resource, Some("OutOfFuel" | "Interrupt")), "{error:?}");
    assert!(elapsed < Duration::from_secs(18));
    let recovered = model(&mut engine, "absolute_box", false);
    evidence("linked-recovery", &json!({"invalid":"Runtime","refusal":"CallbackRejected",
        "loop_started":true,"timeout":error.resource,"timeout_ms":elapsed.as_secs_f64()*1000.0,
        "recovery":recovered,"execution_engine":"wasm"}));
}

#[test]
fn linked_box_boolean_callbacks() {
    let mut engine = engine();
    let mut observed = serde_json::Map::new();
    for name in ["cut", "join", "intersect"] {
        let (source, steps) = fixture_steps(name);
        assert_eq!(steps.len(), 2);
        let result = execute_steps(&mut engine, &source, &steps);
        assert_eq!(result.value["bodies"], steps[1].1["bodies"]);
        observed.insert(name.into(), json!({"calls":steps.len(),"reference_equal":true,
            "result":result.value,"elapsed_ms":result.elapsed.as_secs_f64()*1000.0,"execution_engine":"wasm"}));
    }
    evidence("linked-booleans", &Value::Object(observed));
}

#[test]
fn linked_representative_model_callbacks() {
    let mut engine = engine();
    let mut observed = serde_json::Map::new();
    for (name, count) in [("parameter_box", 6), ("sketch_plate", 5),
                           ("independent_bodies", 2), ("nested_components", 15)] {
        let (source, steps) = fixture_steps(name);
        assert_eq!(steps.len(), count);
        let result = execute_steps(&mut engine, &source, &steps);
        observed.insert(name.into(), json!({"calls":steps.len(),"reference_equal":true,
            "result":result.value,"elapsed_ms":result.elapsed.as_secs_f64()*1000.0,"execution_engine":"wasm"}));
    }
    evidence("linked-representative-models", &Value::Object(observed));
}

#[test]
fn linked_model_output_is_bounded_and_returned_to_workbench() {
    let mut engine = engine();
    let (source, request, response) = fixture("absolute_box");
    let source = format!("print('guest diagnostic')\nprint('x' * 5000)\n{source}");
    let result = execute_steps(&mut engine, &source, &[(request,response)]);
    assert!(result.diagnostic.starts_with("guest diagnostic\n"));
    assert!(result.diagnostic.ends_with("\n[output truncated]"));
    assert_eq!(result.diagnostic.chars().count(),4096+"\n[output truncated]".len());
    assert!(result.value.get("diagnostic").is_none());
}
