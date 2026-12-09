//! Independent, trusted-fixture Python experiment. Not a sandbox or product runner.
//! Fixtures must not start descendants or retain the output pipes.

use serde_json::Value;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const SOURCE_LIMIT: usize = 4096;
const OUTPUT_LIMIT: usize = 4096;
const POLL: Duration = Duration::from_millis(2);

const WRAPPER: &str = r#"
import contextlib
import json
import sys
import traceback

try:
    code = compile(sys.argv[1], "<fixture>", "exec")
except SyntaxError:
    traceback.print_exc()
    sys.exit(2)

namespace = {"__name__": "__main__"}
try:
    with contextlib.redirect_stdout(sys.stderr):
        exec(code, namespace)
except Exception:
    traceback.print_exc()
    sys.exit(3)

try:
    result = namespace["result"]
    if not isinstance(result, dict):
        raise TypeError("fixture result must be an object")
    print(json.dumps(result, allow_nan=False))
except (KeyError, TypeError, ValueError):
    traceback.print_exc()
    sys.exit(4)
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    InvalidInput,
    Start,
    Io,
    Timeout,
    OutputLimit(Stream),
    Syntax,
    Runtime,
    InvalidResult,
    UnexpectedExit,
}

#[derive(Debug)]
pub struct Failure {
    pub kind: FailureKind,
    pub diagnostic: String,
    pub elapsed: Duration,
}

#[derive(Debug)]
pub struct RunResult {
    pub value: Value,
    pub diagnostic: String,
    pub elapsed: Duration,
}

struct Capture {
    bytes: Vec<u8>,
    overflow: bool,
}

fn bounded_text(mut text: String) -> String {
    if text.len() > OUTPUT_LIMIT {
        let mut end = OUTPUT_LIMIT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

fn failure(kind: FailureKind, diagnostic: impl Into<String>, start: Instant) -> Failure {
    Failure {
        kind,
        diagnostic: bounded_text(diagnostic.into()),
        elapsed: start.elapsed(),
    }
}

fn capture(mut pipe: impl Read, stop: &AtomicBool) -> io::Result<Capture> {
    let mut bytes = Vec::with_capacity(OUTPUT_LIMIT);
    let mut buffer = [0; 1024];
    loop {
        let count = match pipe.read(&mut buffer) {
            Ok(0) => {
                return Ok(Capture {
                    bytes,
                    overflow: false,
                });
            }
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                stop.store(true, Ordering::Release);
                return Err(error);
            }
        };
        let room = OUTPUT_LIMIT - bytes.len();
        bytes.extend_from_slice(&buffer[..count.min(room)]);
        if count > room {
            stop.store(true, Ordering::Release);
            return Ok(Capture {
                bytes,
                overflow: true,
            });
        }
    }
}

type Reader = JoinHandle<io::Result<Capture>>;

fn reader(pipe: impl Read + Send + 'static, stop: Arc<AtomicBool>) -> io::Result<Reader> {
    thread::Builder::new().spawn(move || capture(pipe, &stop))
}

fn join_reader(reader: Reader) -> io::Result<Capture> {
    reader
        .join()
        .map_err(|_| io::Error::other("output reader panicked"))?
}

// A concurrent exit can race with kill. Always reap a successfully stopped child.
fn stop_child(child: &mut Child) -> io::Result<ExitStatus> {
    match child.kill() {
        Ok(()) => child.wait(),
        Err(error) => match child.try_wait()? {
            Some(status) => Ok(status),
            None => Err(error),
        },
    }
}

fn wait_child(
    child: &mut Child,
    start: Instant,
    timeout: Duration,
    stop: &AtomicBool,
) -> io::Result<(ExitStatus, bool)> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((status, false));
        }
        if stop.load(Ordering::Acquire) {
            return stop_child(child).map(|status| (status, false));
        }
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return stop_child(child).map(|status| (status, true));
        }
        thread::sleep(POLL.min(remaining));
    }
}

fn cleanup_error(child: &mut Child, error: io::Error, start: Instant) -> Failure {
    let diagnostic = match stop_child(child) {
        Ok(_) => error.to_string(),
        Err(cleanup) => format!("{error}; could not stop/reap child: {cleanup}"),
    };
    failure(FailureKind::Io, diagnostic, start)
}

/// Run one fixed, trusted Python fixture in a fresh direct child.
///
/// The fixture sets a dictionary named result. Its printed output is diagnostic.
/// Both output streams are bounded. This does not isolate arbitrary Python,
/// control descendants, or enforce filesystem/network permissions.
pub fn run_fixture(
    python: &Path,
    source: &str,
    timeout: Duration,
) -> Result<RunResult, Failure> {
    let start = Instant::now();
    if timeout.is_zero() || source.len() > SOURCE_LIMIT || source.contains('\0') {
        return Err(failure(
            FailureKind::InvalidInput,
            "invalid source size, NUL or timeout",
            start,
        ));
    }
    let mut child = Command::new(python)
        .args(["-I", "-S", "-B", "-c", WRAPPER, source])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| failure(FailureKind::Start, error.to_string(), start))?;

    // Piped streams are present after a successful spawn.
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let stop = Arc::new(AtomicBool::new(false));
    let out_reader = reader(stdout, Arc::clone(&stop))
        .map_err(|error| cleanup_error(&mut child, error, start))?;
    let err_reader = match reader(stderr, Arc::clone(&stop)) {
        Ok(reader) => reader,
        Err(error) => {
            // If cleanup fails, do not block on a pipe still owned by the child.
            let cleaned = stop_child(&mut child);
            if cleaned.is_ok() {
                let _ = join_reader(out_reader);
            }
            let message = match cleaned {
                Ok(_) => error.to_string(),
                Err(cleanup) => format!("{error}; could not stop/reap child: {cleanup}"),
            };
            return Err(failure(FailureKind::Io, message, start));
        }
    };

    let waited = wait_child(&mut child, start, timeout, &stop);
    if let Err(error) = waited {
        let cleaned = stop_child(&mut child);
        if cleaned.is_ok() {
            let _ = join_reader(out_reader);
            let _ = join_reader(err_reader);
        }
        let message = match cleaned {
            Ok(_) => error.to_string(),
            Err(cleanup) => format!("{error}; could not stop/reap child: {cleanup}"),
        };
        return Err(failure(FailureKind::Io, message, start));
    }
    let (status, timed_out) = waited.expect("handled wait error");

    // Join both readers even if one failed. A fixed fixture owns no descendants.
    let stdout = join_reader(out_reader);
    let stderr = join_reader(err_reader);
    let stdout = stdout.map_err(|error| failure(FailureKind::Io, error.to_string(), start))?;
    let stderr = stderr.map_err(|error| failure(FailureKind::Io, error.to_string(), start))?;
    let diagnostic = bounded_text(String::from_utf8_lossy(&stderr.bytes).into_owned());
    if stdout.overflow {
        return Err(failure(
            FailureKind::OutputLimit(Stream::Stdout),
            diagnostic,
            start,
        ));
    }
    if stderr.overflow {
        return Err(failure(
            FailureKind::OutputLimit(Stream::Stderr),
            diagnostic,
            start,
        ));
    }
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
    let value: Value = serde_json::from_slice(&stdout.bytes)
        .map_err(|error| failure(FailureKind::InvalidResult, error.to_string(), start))?;
    if !value.is_object() {
        return Err(failure(
            FailureKind::InvalidResult,
            "expected one JSON object",
            start,
        ));
    }
    Ok(RunResult {
        value,
        diagnostic,
        elapsed: start.elapsed(),
    })
}

#[cfg(test)]
mod tests;
