//! Exact application executable: frozen imports, callbacks, timeout and recovery.

use cbpf_remote_model_execution::{run_linked_model, run_self_fixture, FailureKind};
use serde_json::json;
use std::path::Path;
use std::time::Duration;

#[test]
fn single_executable_frozen_cbpf_timeout_and_recovery() {
    let executable = Path::new(env!("CARGO_BIN_EXE_cbpf-remote"));
    let budget = Duration::from_secs(30);
    let result = run_self_fixture(executable,
        "import _imp\nimport cbpf\nresult = {'cbpf': _imp.is_frozen('cbpf'), 'encodings': _imp.is_frozen('encodings')}",
        budget, |_,_,_| panic!("unexpected callback")).unwrap();
    assert_eq!(result.value, json!({"cbpf":true,"encodings":true}));
    let mut started = false;
    let error = run_self_fixture(executable, "call('started', '{}')\nwhile True: pass",
        Duration::from_secs(8), |command, params, _| {
            assert_eq!(command, "started");
            assert_eq!(params, &json!({}));
            started = true;
            Ok(json!({}))
        }).unwrap_err();
    assert!(started, "model code never entered the loop");
    assert_eq!(error.kind, FailureKind::Timeout);
    let original = include_str!("../vendor/cbpf/examples/absolute_box/model.py");
    let mut calls = 0;
    let result = run_linked_model(executable, "absolute_box/model.py", original, budget,
        |command, params, _| {
            calls += 1;
            assert_eq!(command, "solid.box");
            assert_eq!(params["operation"], "new");
            Ok(json!({"created_bodies":["Box"]}))
        }).unwrap();
    assert_eq!(calls, 1);
    assert_eq!(result.value["bodies"], json!(["Box"]));
}
