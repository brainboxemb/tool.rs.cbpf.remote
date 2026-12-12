//! Source-first trusted CBPF model adapter; no native transport or document ownership.

use crate::error::{Failure, FailureKind, failure};
use crate::{RunResult, run_callback_fixture, run_self_fixture};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};
use std::time::{Duration, Instant};

const ADAPTER: &str = include_str!("../python/model.py");
const PROJECT_ADAPTER: &str = include_str!("../python/project_imports.py");
/// Maximum UTF-8 model source bytes, shared with the application editor.
pub const MODEL_SOURCE_LIMIT: usize = 128 * 1024;

/// Inputs captured by the trusted local project owner. Not a permission grant.
#[derive(Clone, Debug)]
pub struct ProjectImports {
    pub root: String,
    pub directory: String,
    pub patterns: Vec<String>,
    pub descriptor: String,
    pub entry: String,
    pub buffers: BTreeMap<String, String>,
    pub restricted: Vec<String>,
    pub expected_fingerprint: Option<String>,
}

impl ProjectImports {
    fn json(&self) -> Value {
        json!({"root":self.root,"directory":self.directory,"patterns":self.patterns,"descriptor":self.descriptor,"entry":self.entry,
               "buffers":self.buffers,"restricted":self.restricted,
               "expected_fingerprint":self.expected_fingerprint})
    }
}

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
    let fixture = model_fixture(Some(cbpf_source), filename, source, None, start)?;
    run_callback_fixture(python, &fixture, timeout.saturating_sub(start.elapsed()), handler)
}

/// Execute the actual application with frozen CBPF, without a companion runtime.
pub fn run_linked_model(
    executable: &Path,
    filename: &str,
    source: &str,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    run_linked_model_with_imports(executable, filename, source, None, timeout, handler)
}

/// Use the same embedded interpreter and the pinned CBPF import-path API.
pub fn run_linked_model_with_imports(
    executable: &Path,
    filename: &str,
    source: &str,
    imports: Option<&ProjectImports>,
    timeout: Duration,
    handler: impl FnMut(&str, &Value, Duration) -> Result<Value, String>,
) -> Result<RunResult, Failure> {
    let start = Instant::now();
    if source.len() > MODEL_SOURCE_LIMIT {
        return Err(failure(FailureKind::InvalidInput, "model source exceeds byte limit", start));
    }
    let fixture = model_fixture(None, filename, source, imports, start)?;
    run_self_fixture(executable, &fixture, timeout.saturating_sub(start.elapsed()), handler)
}

fn model_fixture(cbpf_source: Option<&Path>, filename: &str, source: &str,
                 imports: Option<&ProjectImports>, start: Instant) -> Result<String, Failure> {
    let root = match cbpf_source {
        Some(path) => json!(path.to_str().ok_or_else(|| failure(FailureKind::InvalidInput, "CBPF source path must be UTF-8", start))?).to_string(),
        None => "None".to_owned(),
    };
    if source.contains('\0') || filename.contains('\0') {
        return Err(failure(FailureKind::InvalidInput, "NUL in model input", start));
    }
    // These JSON string literals are data, not concatenated executable model statements.
    let project = imports.map(|input| json!(input.json().to_string()).to_string())
        .unwrap_or_else(|| "None".to_owned());
    // Keep the ordinary source fixture small; project preparation is only
    // included when a project was actually captured.
    let helper = if imports.is_some() { PROJECT_ADAPTER } else { "" };
    Ok(format!(
        "cbpf_source = {}\nmodel_filename = {}\nmodel_source = {}\nproject_imports_json = {}\n{}\n{}",
        root, json!(filename), json!(source), project, helper, ADAPTER,
    ))
}
