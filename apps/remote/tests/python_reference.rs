//! I010 reference experiment. Fixed trusted strings only, not a product runner.

use serde_json::{Value, json};
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MODEL: &str = "import json\ndimensions = [20, 30, 40]\nprint(json.dumps({'dimensions_mm': dimensions, 'volume_mm3': dimensions[0] * dimensions[1] * dimensions[2]}))";
const NORMAL: Duration = Duration::from_secs(5);

struct Observation {
    output: Output,
    elapsed_ms: f64,
    timed_out: bool,
}

fn run(python: &OsStr, source: &str, limit: Duration) -> io::Result<Observation> {
    let start = Instant::now();
    let mut child = Command::new(python)
        .args(["-I", "-S", "-B", "-c", source])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // The test strings emit at most a few hundred bytes and spawn no children.
    // Waiting before reading their pipes is not suitable for arbitrary scripts.
    let timed_out = loop {
        match child.try_wait() {
            Ok(Some(_)) => break false,
            Ok(None) if start.elapsed() >= limit => {
                if let Err(error) = child.kill() {
                    // A concurrent normal exit is allowed; otherwise preserve the error.
                    if child.try_wait()?.is_none() {
                        return Err(error);
                    }
                }
                break true;
            }
            Ok(None) => thread::sleep(Duration::from_millis(2)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
    };
    let output = child.wait_with_output()?;
    Ok(Observation {
        output,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        timed_out,
    })
}

fn success(obs: &Observation) {
    assert!(!obs.timed_out);
    assert_eq!(obs.output.status.code(), Some(0));
    assert!(obs.output.stderr.is_empty());
}

fn model(python: &OsStr) -> Observation {
    let obs = run(python, MODEL, NORMAL).unwrap();
    success(&obs);
    let value: Value = serde_json::from_slice(&obs.output.stdout).unwrap();
    assert_eq!(value, json!({"dimensions_mm": [20,30,40], "volume_mm3": 24000}));
    obs
}

fn negative(python: &OsStr, source: &str, marker: &str) -> Value {
    let obs = run(python, source, NORMAL).unwrap();
    assert!(!obs.timed_out);
    assert_eq!(obs.output.status.code(), Some(1));
    assert!(obs.output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&obs.output.stderr).contains(marker));
    json!({"exit_code": obs.output.status.code(), "diagnostic": marker, "ms": obs.elapsed_ms})
}

#[test]
fn fixed_python_reference() {
    let python = std::env::var_os("CBPF_TEST_PYTHON").unwrap_or_else(|| {
        if cfg!(windows) { "python".into() } else { "python3".into() }
    });
    let first = model(&python);
    let mut repeated = Vec::new();
    for _ in 0..10 {
        repeated.push(model(&python).elapsed_ms);
    }
    let mut startup = Vec::new();
    for _ in 0..5 {
        let obs = run(&python, "pass", NORMAL).unwrap();
        success(&obs);
        assert!(obs.output.stdout.is_empty());
        startup.push(obs.elapsed_ms);
    }
    let version = run(&python, "import sys; print(sys.version.split()[0]); print(sys.executable)", NORMAL).unwrap();
    success(&version);
    let version_text = String::from_utf8(version.output.stdout).unwrap();
    let mut lines = version_text.lines();
    let version = lines.next().unwrap();
    let executable = lines.next().unwrap();
    assert!(version.starts_with("3."));
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        assert!(version.starts_with("3.12."), "hosted reference uses Python 3.12");
    }

    let syntax = negative(&python, "def broken(:", "SyntaxError");
    let runtime = negative(&python, "raise RuntimeError('I010 reference failure')", "RuntimeError: I010 reference failure");
    let missing = std::env::temp_dir().join(format!(
        "cbpf-i010-missing-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
    ));
    assert!(!missing.exists());
    let missing_error = run(missing.as_os_str(), MODEL, NORMAL).err().expect("missing executable");
    assert_eq!(missing_error.kind(), io::ErrorKind::NotFound);

    let timeout = run(&python, "import time; time.sleep(30)", Duration::from_millis(100)).unwrap();
    assert!(timeout.timed_out);
    assert!(!timeout.output.status.success());
    assert!(timeout.output.stdout.is_empty());
    // A new launch must still succeed after all negative cases.
    let recovery = model(&python);
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_cbpf-remote"));
    let evidence = json!({
        "interpreter": version,
        "executable": executable,
        "args": ["-I", "-S", "-B", "-c"],
        "first_model_ms": first.elapsed_ms,
        "repeated_model_ms": repeated,
        "noop_ms": startup,
        "result": serde_json::from_slice::<Value>(&first.output.stdout).unwrap(),
        "syntax": syntax,
        "runtime": runtime,
        "missing": "NotFound",
        "timeout": {"limit_ms": 100, "ms": timeout.elapsed_ms, "exit_code": timeout.output.status.code(), "timed_out": timeout.timed_out},
        "recovery_ms": recovery.elapsed_ms,
        "remote_binary_bytes": std::fs::metadata(binary).unwrap().len(),
        "cache_controlled": false
    });
    // The direct stdout handle keeps evidence visible in ordinary Cargo test logs.
    writeln!(io::stdout().lock(), "I010_PYTHON_REFERENCE {evidence}").unwrap();
}
