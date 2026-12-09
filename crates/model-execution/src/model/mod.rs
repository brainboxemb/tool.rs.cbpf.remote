//! Source-first trusted CBPF model adapter; no native transport or document ownership.

use crate::error::{Failure, FailureKind, failure};
use crate::{RunResult, run_callback_fixture, run_worker_fixture, run_self_fixture};
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

const ADAPTER: &str = include_str!("../python/model.py");
/// Maximum UTF-8 model source bytes, shared with the application editor.
pub const MODEL_SOURCE_LIMIT: usize = 128 * 1024;

/// Load and execute trusted model source through CBPF's actual EmbeddedConnector.
/// The caller supplies the explicit CBPF checkout and command handler.
/// The initial fixture limits still apply to the combined adapter and input.
/// This is not a sandbox or interpreter distribution mechanism.
pub fn run_model(
    python: &Path,
    cbpf_source: &Path,
    filename: &str,
    source: &str,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let start = Instant::now();
    let fixture = model_fixture(Some(cbpf_source), filename, source, start)?;
    run_callback_fixture(python, &fixture, timeout.saturating_sub(start.elapsed()), handler)
}

/// Candidate embedded-worker execution. The same CBPF adapter and native
/// authorization callback are used; no duplicate model translation.
pub fn run_embedded_model(
    worker: &Path,
    stdlib: &Path,
    cbpf_source: &Path,
    filename: &str,
    source: &str,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let start = Instant::now();
    if source.len() > MODEL_SOURCE_LIMIT {
        return Err(failure(FailureKind::InvalidInput, "model source exceeds byte limit", start));
    }
    let fixture = model_fixture(Some(cbpf_source), filename, source, start)?;
    run_worker_fixture(worker, stdlib, &fixture, timeout.saturating_sub(start.elapsed()), handler)
}

/// Execute the actual application with frozen CBPF, without a companion runtime.
pub fn run_linked_model(
    executable: &Path,
    filename: &str,
    source: &str,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let start = Instant::now();
    if source.len() > MODEL_SOURCE_LIMIT {
        return Err(failure(FailureKind::InvalidInput, "model source exceeds byte limit", start));
    }
    let fixture = model_fixture(None, filename, source, start)?;
    run_self_fixture(executable, &fixture, timeout.saturating_sub(start.elapsed()), handler)
}

fn model_fixture(cbpf_source: Option<&Path>, filename: &str, source: &str, start: Instant) -> Result<String, Failure> {
    let root = match cbpf_source {
        Some(path) => json!(path.to_str().ok_or_else(|| failure(FailureKind::InvalidInput, "CBPF source path must be UTF-8", start))?).to_string(),
        None => "None".to_owned(),
    };
    if source.contains('\0') || filename.contains('\0') {
        return Err(failure(FailureKind::InvalidInput, "NUL in model input", start));
    }
    // These JSON string literals are data, not concatenated executable model statements.
    Ok(format!(
        "cbpf_source = {}\nmodel_filename = {}\nmodel_source = {}\n{}",
        root, json!(filename), json!(source), ADAPTER,
    ))
}
