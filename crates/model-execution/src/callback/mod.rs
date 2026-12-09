//! A bounded synchronous callback experiment. The caller owns the handler.
//! This is not a sandbox, and cannot interrupt a blocking native callback.

mod frame;
mod source;
pub use source::read_worker_source;

use crate::error::{Failure, FailureKind, Stream, failure};
use crate::output::{bounded_text, join_reader, reader};
use crate::process::{RunResult, SOURCE_LIMIT, python_command, stop_child, wait_child};
use frame::{Fault, MAX_CALLS, Message, protocol, read_frames, write_frame};
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError}};
use std::time::{Duration, Instant};

const WRAPPER: &str = include_str!("../python/callback.py");

fn remaining(start: Instant, timeout: Duration) -> Result<Duration, Fault> {
    let left = timeout.saturating_sub(start.elapsed());
    if left.is_zero() {
        Err((FailureKind::Timeout, "callback deadline expired".into()))
    } else {
        Ok(left)
    }
}

fn exchange(
    messages: Receiver<Message>,
    mut input: impl Write,
    stop: &AtomicBool,
    start: Instant,
    timeout: Duration,
    mut handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<Option<Value>, Fault> {
    let mut next_id = 1;
    let mut result = None;
    loop {
        let left = remaining(start, timeout)?;
        if stop.load(Ordering::Acquire) {
            return Err((FailureKind::Io, "diagnostic capture stopped".into()));
        }
        let message = match messages.recv_timeout(left.min(Duration::from_millis(10))) {
            Ok(message) => message?,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Err(protocol("callback reader disconnected")),
        };
        let Some(message) = message else { return Ok(result); };
        if result.is_some() {
            return Err(protocol("frame after final result"));
        }
        let object = message.as_object().ok_or_else(|| protocol("expected frame object"))?;
        match message["kind"].as_str() {
            Some("call") if object.len() == 4 && next_id <= MAX_CALLS
                && message["id"].as_u64() == Some(next_id) => {
                let command = message["command"].as_str()
                    .filter(|name| !name.is_empty() && name.len() <= 128 && !name.chars().any(char::is_control))
                    .ok_or_else(|| protocol("invalid command name"))?;
                let params = &message["params"];
                if !params.is_object() {
                    return Err(protocol("callback parameters must be an object"));
                }
                let left = remaining(start, timeout)?;
                let response = handler(command, params, left)
                    .map_err(|reason| (FailureKind::CallbackRejected, reason))?;
                remaining(start, timeout)?;
                if !response.is_object() {
                    return Err(protocol("handler result must be an object"));
                }
                write_frame(&mut input, &json!({"id": next_id, "ok": true, "result": response}))?;
                next_id += 1;
            }
            Some("result") if object.len() == 2 && message["value"].is_object() => {
                result = Some(message["value"].clone());
            }
            _ => return Err(protocol("unexpected callback frame or request identity")),
        }
    }
}

/// Run a trusted fixture which calls the supplied Rust handler synchronously.
/// The Python namespace provides call(name, JSON arguments) -> JSON result.
/// The handler must return within its remaining budget; it cannot be preempted.
/// The direct child must not start descendants or retain the pipes.
pub fn run_callback_fixture(
    python: &Path,
    source: &str,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let mut command = python_command(python);
    command.args(["-I", "-S", "-B", "-c", WRAPPER, source]);
    supervise(command, source, false, timeout, handler)
}

/// Use the bundled Rust executable, not an installed Python interpreter.
pub fn run_worker_fixture(
    worker: &Path,
    stdlib: &Path,
    source: &str,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let mut command = python_command(worker);
    command.arg("--callback-stdin").arg(stdlib);
    supervise(command, source, true, timeout, handler)
}

/// Start the same application executable in its private model-execution mode.
/// Retain the existing framed input and bounded direct-child supervision.
pub fn run_self_fixture(
    executable: &Path,
    source: &str,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let mut command = python_command(executable);
    command.arg("--internal-model");
    supervise(command, source, true, timeout, handler)
}

fn supervise(
    mut command: Command,
    source: &str,
    framed: bool,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let start = Instant::now();
    let invalid_source = if framed { self::source::validate(source).is_err() }
        else { source.len() > SOURCE_LIMIT || source.contains('\0') };
    if timeout.is_zero() || invalid_source {
        return Err(failure(FailureKind::InvalidInput, "invalid source size, NUL or timeout", start));
    }
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|error| failure(FailureKind::Start, error.to_string(), start))?;
    let input = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let stop = Arc::new(AtomicBool::new(false));
    let diagnostics = match reader(stderr, Arc::clone(&stop)) {
        Ok(reader) => reader,
        Err(error) => {
            let _ = stop_child(&mut child);
            return Err(failure(FailureKind::Io, error.to_string(), start));
        }
    };
    let (messages, frames) = match read_frames(stdout) {
        Ok(pair) => pair,
        Err(error) => {
            if stop_child(&mut child).is_ok() { let _ = join_reader(diagnostics); }
            return Err(failure(FailureKind::Io, error.to_string(), start));
        }
    };
    let mut initial_writer = None;
    let input = if framed {
        match self::source::start_writer(input, source.to_owned()) {
            Ok((receiver, writer)) => {
                initial_writer = Some(writer);
                loop {
                    let left = match remaining(start, timeout) {
                        Ok(left) => left,
                        Err(_) => break Err((FailureKind::Timeout, "initial source transfer deadline expired".into())),
                    };
                    if stop.load(Ordering::Acquire) {
                        break Err((FailureKind::Io, "diagnostic capture stopped during source transfer".into()));
                    }
                    match receiver.recv_timeout(left.min(Duration::from_millis(10))) {
                        Ok(result) => break result.map_err(|error| (FailureKind::Io, error.to_string())),
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => break Err((FailureKind::Io, "initial source writer disconnected".into())),
                    }
                }
            }
            Err(error) => Err((FailureKind::Io, error.to_string())),
        }
    } else { Ok(input) };
    let outcome = input.and_then(|input| exchange(messages, input, &stop, start, timeout, handler));
    let status = match &outcome {
        Ok(_) => wait_child(&mut child, start, timeout, &stop),
        Err(_) => stop_child(&mut child).map(|status| (status, false)),
    };
    let (status, timed_out) = match status {
        Ok(status) => status,
        Err(error) => {
            // Do not join pipes of an unstoppable child.
            if stop_child(&mut child).is_ok() {
                if let Some(writer) = initial_writer { let _ = writer.join(); }
                let _ = frames.join();
                let _ = join_reader(diagnostics);
            }
            return Err(failure(FailureKind::Io, error.to_string(), start));
        }
    };
    let writer_ok = initial_writer.map_or(true, |writer| writer.join().is_ok());
    let frames_ok = frames.join().is_ok();
    let stderr = join_reader(diagnostics)
        .map_err(|error| failure(FailureKind::Io, error.to_string(), start))?;
    let diagnostic = bounded_text(String::from_utf8_lossy(&stderr.bytes).into_owned());
    if stderr.overflow {
        return Err(failure(FailureKind::OutputLimit(Stream::Stderr), diagnostic, start));
    }
    if !writer_ok {
        return Err(failure(FailureKind::Io, "initial source writer panicked", start));
    }
    if !frames_ok {
        return Err(failure(FailureKind::Io, "callback reader panicked", start));
    }
    let value = outcome.map_err(|(kind, reason)| {
        let message = if diagnostic.is_empty() { reason } else { format!("{reason}\n{diagnostic}") };
        failure(kind, message, start)
    })?;
    if timed_out {
        return Err(failure(FailureKind::Timeout, diagnostic, start));
    }
    if !status.success() {
        let kind = match status.code() {
            Some(2) => FailureKind::Syntax,
            Some(3) => FailureKind::Runtime,
            Some(4) => FailureKind::InvalidResult,
            _ => FailureKind::UnexpectedExit,
        };
        return Err(failure(kind, diagnostic, start));
    }
    let value = value.ok_or_else(|| failure(FailureKind::InvalidResult, "missing final callback result", start))?;
    Ok(RunResult { value, diagnostic, elapsed: start.elapsed() })
}

#[cfg(test)]
mod initial_transfer_tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn blocked_initial_source_writer_has_deadline() {
        let python = std::env::var_os("CBPF_TEST_PYTHON").map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(if cfg!(windows) { "python" } else { "python3" }));
        let mut command = python_command(&python);
        command.args(["-I", "-S", "-B", "-c", "import time; time.sleep(30)"]);
        let error = supervise(command, &"x".repeat(super::source::FIXTURE_LIMIT), true,
            Duration::from_millis(100), |_, _, _| panic!("unexpected callback")).unwrap_err();
        assert_eq!(error.kind, FailureKind::Timeout, "{error:?}");
        assert!(error.diagnostic.contains("initial source transfer deadline"), "{error:?}");
        assert!(error.elapsed < Duration::from_secs(5), "{error:?}");
        let result = run_callback_fixture(&python, "result = {}", Duration::from_secs(5),
            |_, _, _| panic!("unexpected callback")).unwrap();
        assert_eq!(result.value, json!({}));
    }
}
