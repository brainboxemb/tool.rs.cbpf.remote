use super::*;
use crate::output::{OUTPUT_LIMIT, bounded_text, capture};
use crate::process::{SOURCE_LIMIT, wait_child};
use serde_json::json;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MODEL: &str = "dimensions = [20,30,40]\nresult = {'dimensions_mm': dimensions, 'volume_mm3': dimensions[0]*dimensions[1]*dimensions[2]}";
const NORMAL: Duration = Duration::from_secs(5);

fn python() -> PathBuf {
    std::env::var_os("CBPF_TEST_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }))
}

fn model() -> RunResult {
    let report = run_fixture(&python(), MODEL, NORMAL).unwrap();
    assert_eq!(
        report.value,
        json!({"dimensions_mm": [20,30,40], "volume_mm3": 24000})
    );
    assert!(report.diagnostic.is_empty());
    report
}

fn rejected(source: &str, kind: FailureKind) -> Failure {
    let error = run_fixture(&python(), source, NORMAL).unwrap_err();
    assert_eq!(error.kind, kind, "{error:?}");
    assert!(error.diagnostic.len() <= OUTPUT_LIMIT);
    error
}

#[test]
fn arithmetic_and_diagnostics() {
    model();
    let result = run_fixture(&python(), "print('fixture log')\nresult = {}", NORMAL).unwrap();
    assert_eq!(result.value, json!({}));
    assert!(result.diagnostic.contains("fixture log"));
}

#[test]
fn distinct_errors_and_recovery() {
    assert!(
        rejected("def broken(:", FailureKind::Syntax)
            .diagnostic
            .contains("SyntaxError")
    );
    assert!(
        rejected("raise RuntimeError('fixture failure')", FailureKind::Runtime)
            .diagnostic
            .contains("fixture failure")
    );
    rejected("raise SystemExit(7)", FailureKind::UnexpectedExit);
    rejected("result = [1,2,3]", FailureKind::InvalidResult);
    rejected("pass", FailureKind::InvalidResult);
    rejected("result = {'x': float('nan')}", FailureKind::InvalidResult);
    model();
}

#[test]
fn state_is_fresh() {
    let first = run_fixture(&python(), "marker = 42\nresult = {'value': marker}", NORMAL).unwrap();
    assert_eq!(first.value, json!({"value": 42}));
    let second = run_fixture(&python(), "result = {'present': 'marker' in globals()}", NORMAL).unwrap();
    assert_eq!(second.value, json!({"present": false}));
}

#[test]
fn invalid_result_channel() {
    rejected(
        "import os\nos.write(1, b'not-json')\nresult = {}",
        FailureKind::InvalidResult,
    );
    model();
}

#[test]
fn both_output_limits_and_recovery() {
    rejected(
        "result = {'text': 'x' * 8192}",
        FailureKind::OutputLimit(Stream::Stdout),
    );
    rejected(
        "print('x' * 8192)\nresult = {}",
        FailureKind::OutputLimit(Stream::Stderr),
    );
    model();
}


#[test]
fn exact_output_boundaries_and_failure_precedence() {
    // Default Python JSON formatting and its trailing newline consume 13 bytes.
    let result = run_fixture(
        &python(),
        "import sys\nsys.stderr.write('x' * 4096)\nresult = {'text': 'y' * 4083}",
        NORMAL,
    ).unwrap();
    assert_eq!(result.diagnostic.len(), OUTPUT_LIMIT);
    assert_eq!(result.value["text"].as_str().unwrap().len(), 4083);

    rejected(
        "result = {'text': 'y' * 4084}",
        FailureKind::OutputLimit(Stream::Stdout),
    );
    rejected(
        "import sys\nsys.stderr.write('x' * 4097)\nresult = {}",
        FailureKind::OutputLimit(Stream::Stderr),
    );
    rejected(
        "import os\nos.write(1, b'{}')\nraise SystemExit(7)",
        FailureKind::UnexpectedExit,
    );
    model();
}

#[test]
fn timeout_and_recovery() {
    let error = run_fixture(
        &python(),
        "import time\ntime.sleep(30)\nresult = {}",
        Duration::from_millis(100),
    )
    .unwrap_err();
    assert_eq!(error.kind, FailureKind::Timeout);
    assert!(error.elapsed >= Duration::from_millis(100));
    assert!(error.elapsed < Duration::from_secs(5));
    println!("timeout_ms={:.3}", error.elapsed.as_secs_f64() * 1000.0);
    model();
}

#[test]
fn direct_child_is_reaped_on_deadline() {
    let start = Instant::now();
    let mut child = Command::new(python())
        .args(["-I", "-S", "-B", "-c", "import time; time.sleep(30)"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let (status, timed_out) = wait_child(
        &mut child, start, Duration::from_millis(100), &AtomicBool::new(false),
    ).unwrap();
    assert!(timed_out);
    assert!(!status.success());
    assert_eq!(child.try_wait().unwrap(), Some(status));
}

#[test]
fn invalid_input_and_missing_interpreter() {
    for (source, timeout) in [
        ("result = {}".to_string(), Duration::ZERO),
        ("x".repeat(SOURCE_LIMIT + 1), NORMAL),
        ("result = {}\0".to_string(), NORMAL),
    ] {
        let error = run_fixture(&python(), &source, timeout).unwrap_err();
        assert_eq!(error.kind, FailureKind::InvalidInput);
    }
    let missing = std::env::temp_dir().join(format!("cbpf-missing-python-{}", std::process::id()));
    assert!(!missing.exists());
    let error = run_fixture(&missing, MODEL, NORMAL).unwrap_err();
    assert_eq!(error.kind, FailureKind::Start);
}

#[test]
fn bounded_capture_and_utf8() {
    let stop = AtomicBool::new(false);
    let exact = capture(io::Cursor::new(vec![b'x'; OUTPUT_LIMIT]), &stop).unwrap();
    assert!(!exact.overflow);
    assert_eq!(exact.bytes.len(), OUTPUT_LIMIT);
    let overflow = capture(io::Cursor::new(vec![b'x'; OUTPUT_LIMIT + 1]), &stop).unwrap();
    assert!(overflow.overflow);
    assert_eq!(overflow.bytes.len(), OUTPUT_LIMIT);
    assert!(stop.load(Ordering::Acquire));
    assert!(bounded_text("é".repeat(OUTPUT_LIMIT)).len() <= OUTPUT_LIMIT);
}

#[test]
fn repeated_measurement() {
    let first = model().elapsed.as_secs_f64() * 1000.0;
    let repeated: Vec<f64> = (0..10)
        .map(|_| model().elapsed.as_secs_f64() * 1000.0)
        .collect();
    let noop: Vec<f64> = (0..5)
        .map(|_| {
            run_fixture(&python(), "result = {}", NORMAL)
                .unwrap()
                .elapsed
                .as_secs_f64()
                * 1000.0
        })
        .collect();
    let test_binary_bytes = std::fs::metadata(std::env::current_exe().unwrap())
        .unwrap()
        .len();
    println!(
        "I013_EXECUTION_EVIDENCE {}",
        json!({"first_ms": first, "repeated_ms": repeated, "empty_result_ms": noop,
            "test_binary_bytes": test_binary_bytes, "cache_controlled": false})
    );
}
