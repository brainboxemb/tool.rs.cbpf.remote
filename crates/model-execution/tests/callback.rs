//! Independent protocol tests; no CBPF installation or CAD required.

use cbpf_remote_model_execution::{FailureKind, Stream, run_callback_fixture};
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;

const NORMAL: Duration = Duration::from_secs(5);

fn python() -> PathBuf {
    std::env::var_os("CBPF_TEST_PYTHON").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
}

#[test]
fn round_trip_and_separate_diagnostics() {
    let mut calls = Vec::new();
    let result = run_callback_fixture(&python(),
        "import json\nprint('fixture log')\na = json.loads(call('one', '{}'))\nresult = json.loads(call('two', json.dumps(a)))",
        NORMAL, |name, params, left| {
            assert!(left > Duration::ZERO && left <= NORMAL);
            calls.push((name.to_owned(), params.clone()));
            Ok(json!({"value": calls.len()}))
        }).unwrap();
    assert_eq!(calls, vec![("one".into(), json!({})), ("two".into(), json!({"value": 1}))]);
    assert_eq!(result.value, json!({"value": 2}));
    assert!(result.diagnostic.contains("fixture log"));
}

#[test]
fn rejection_aborts_and_recovers() {
    let mut count = 0;
    let error = run_callback_fixture(&python(),
        "call('one', '{}')\ncall('two', '{}')\nresult = {}",
        NORMAL, |_, _, _| { count += 1; Err("refused by fixture".into()) }).unwrap_err();
    assert_eq!(count, 1);
    assert_eq!(error.kind, FailureKind::CallbackRejected);
    assert!(error.diagnostic.contains("refused by fixture"));
    let result = run_callback_fixture(&python(), "result = {}", NORMAL,
        |_, _, _| panic!("unexpected callback")).unwrap();
    assert_eq!(result.value, json!({}));
}

#[test]
fn invalid_requests_never_reach_handler() {
    for source in [
        "import os\nos.write(1,b'{\"kind\":\"call\",\"id\":2,\"command\":\"x\",\"params\":{}}\\n')\nresult = {}",
        "call('x', '[]')\nresult = {}",
        "call('', '{}')\nresult = {}",
        "import os\nos.write(1,b'not-json\\n')\nresult = {}",
        "import os\nos.write(1,b'{\"kind\":\"result\",\"value\":{}}\\n')\nresult = {}",
        "import os\nos.write(1,b'{}')\nraise SystemExit(0)",
    ] {
        let error = run_callback_fixture(&python(), source, NORMAL,
            |_, _, _| panic!("unexpected handler")).unwrap_err();
        assert_eq!(error.kind, FailureKind::Protocol, "{error:?}");
    }
}

#[test]
fn result_and_response_limits() {
    let error = run_callback_fixture(&python(), "result = {'x': 'a' * (2 * 1024 * 1024)}", NORMAL,
        |_, _, _| panic!("unexpected callback")).unwrap_err();
    assert_eq!(error.kind, FailureKind::OutputLimit(Stream::Stdout));
    let error = run_callback_fixture(&python(), "print('x' * 8192)\nresult = {}", NORMAL,
        |_, _, _| panic!("unexpected callback")).unwrap_err();
    assert_eq!(error.kind, FailureKind::OutputLimit(Stream::Stderr));
    for response in [json!([]), json!({"x": "a".repeat(2 * 1024 * 1024)})] {
        let error = run_callback_fixture(&python(), "call('one', '{}')\nresult = {}", NORMAL,
            |_, _, _| Ok(response.clone())).unwrap_err();
        assert_eq!(error.kind, FailureKind::Protocol);
    }
}

#[test]
fn model_sized_callback_exchange() {
    let mut calls = 0;
    let result = run_callback_fixture(&python(),
        "import json\nfor i in range(32):\n    a = json.loads(call('x', json.dumps({'index': i, 'text': 'x' * 8192})))\n    assert len(a['text']) == 65536\nresult = {'completed': 32}",
        NORMAL, |name, args, _| {
            assert_eq!(name, "x");
            assert_eq!(args["index"], calls);
            assert_eq!(args["text"].as_str().unwrap().len(), 8192);
            calls += 1;
            Ok(json!({"text": "a".repeat(65536)}))
        }).unwrap();
    assert_eq!(calls, 32);
    assert_eq!(result.value, json!({"completed":32}));
}

#[test]
fn deadline_and_exit_status() {
    let error = run_callback_fixture(&python(), "import time\ntime.sleep(30)\nresult = {}",
        Duration::from_millis(100), |_, _, _| panic!("unexpected callback")).unwrap_err();
    assert_eq!(error.kind, FailureKind::Timeout);
    assert!(error.elapsed < NORMAL);
    for (source, kind) in [
        ("raise RuntimeError('failure')", FailureKind::Runtime),
        ("def x(:", FailureKind::Syntax),
        ("pass", FailureKind::InvalidResult),
        ("import os\nos.write(1,b'{\"kind\":\"result\",\"value\":{}}\\n')\nraise SystemExit(7)", FailureKind::UnexpectedExit),
    ] {
        let error = run_callback_fixture(&python(), source, NORMAL,
            |_, _, _| panic!("unexpected callback")).unwrap_err();
        assert_eq!(error.kind, kind, "{error:?}");
    }
}
