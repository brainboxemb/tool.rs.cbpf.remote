//! Fresh direct child lifecycle, deadline, and result validation.

use crate::error::{Failure, FailureKind, Stream, failure};
use crate::output::{Reader, bounded_text, join_reader, reader};
use serde_json::Value;
use std::io;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const SOURCE_LIMIT: usize = 4096;
const POLL: Duration = Duration::from_millis(2);
const WRAPPER: &str = include_str!("../python/fixture.py");

pub(crate) fn python_command(python: &Path) -> Command {
    let command = Command::new(python);
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        // CREATE_NO_WINDOW: retain piped handles without a console flash.
        command.creation_flags(0x0800_0000);
        command
    };
    command
}

#[derive(Debug)]
pub struct RunResult {
    pub value: Value,
    pub diagnostic: String,
    pub elapsed: Duration,
}

// A concurrent exit can race with kill. Always reap a successfully stopped child.
pub(crate) fn stop_child(child: &mut Child) -> io::Result<ExitStatus> {
    match child.kill() {
        Ok(()) => child.wait(),
        Err(error) => match child.try_wait()? {
            Some(status) => Ok(status),
            None => Err(error),
        },
    }
}

pub(crate) fn wait_child(
    child: &mut Child,
    start: Instant,
    timeout: Duration,
    stop: &AtomicBool,
) -> io::Result<(ExitStatus, bool)> {
    loop {
        if stop.load(Ordering::Acquire) {
            return stop_child(child).map(|status| (status, false));
        }
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return stop_child(child).map(|status| (status, true));
        }
        if let Some(status) = child.try_wait()? {
            return Ok((status, false));
        }
        thread::sleep(POLL.min(remaining));
    }
}

fn cleanup_error(
    child: &mut Child,
    error: io::Error,
    readers: impl IntoIterator<Item = Reader>,
    start: Instant,
) -> Failure {
    let diagnostic = match stop_child(child) {
        Ok(_) => {
            for reader in readers {
                let _ = join_reader(reader);
            }
            error.to_string()
        }
        // Do not block on a pipe still owned by an unstoppable process.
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
    let mut command = python_command(python);
    let mut child = command.args(["-I", "-S", "-B", "-c", WRAPPER, source])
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
        .map_err(|error| cleanup_error(&mut child, error, [], start))?;
    let err_reader = match reader(stderr, Arc::clone(&stop)) {
        Ok(reader) => reader,
        Err(error) => return Err(cleanup_error(&mut child, error, [out_reader], start)),
    };
    let (status, timed_out) = match wait_child(&mut child, start, timeout, &stop) {
        Ok(observation) => observation,
        Err(error) => return Err(cleanup_error(&mut child, error, [out_reader, err_reader], start)),
    };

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

