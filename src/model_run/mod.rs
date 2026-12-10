//! Trusted model-run coordination. No hardcoded model dimensions or translations.

mod document;
mod input;
mod operations;
pub use input::{ModelInput, ModelSource, read_source_file, validate_source};
#[cfg(test)]
mod tests;

use cbpf_remote_control::Connection;
use cbpf_remote_model_execution::{RunResult, run_linked_model};
use document::{NewDocument, command};
use serde_json::{Value, json};
use crate::parameters::Snapshot;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MODEL_BUDGET: Duration = Duration::from_secs(30);
#[derive(Debug)]
pub struct ModelResult {
    pub document_id: String,
    pub execution: RunResult,
    pub measurement: Value,
    pub parameters: Result<Snapshot, String>,
    pub native_calls: usize,
    pub native_duration: Duration,
    pub elapsed: Duration,
}

use operations::validate_callback;

pub fn execute(
    client: &mut Connection, input: ModelInput, stop: &AtomicBool,
) -> Result<ModelResult, String> {
    let started = Instant::now();
    let deadline = started + MODEL_BUDGET;
    let executable = std::env::current_exe().map_err(|error| format!("Cannot locate CBPF Remote: {error}"))?;
    let (filename, source) = input.source.read()?;
    let mut target: Option<NewDocument> = None;
    let mut creation_attempted = false;
    let mut native_calls = 0;
    let mut native_duration = Duration::ZERO;

    let execution = run_linked_model(
        &executable, &filename, &source,
        deadline.saturating_duration_since(Instant::now()),
        |name, params, left| {
            if stop.load(Ordering::Acquire) {
                return Err("Worker stopping".into());
            }
            validate_callback(name, params)?;
            let callback_deadline = deadline.min(Instant::now() + left);
            if target.is_none() {
                creation_attempted = true;
                target = Some(NewDocument::create(client, callback_deadline, stop)?);
            }
            let document = &target.as_ref().unwrap().id;
            let clock = Instant::now();
            let response = command(client, name, params.clone(), Some(document), callback_deadline, stop, true)?;
            native_duration += clock.elapsed();
            native_calls += 1;
            Ok(response)
        },
    ).map_err(|error| {
        format_run_failure(&format!("{:?}", error.kind), &error.diagnostic,
            target.as_ref().map(|target| target.id.as_str()), creation_attempted)
    })?;
    let target = target.ok_or("Model returned no CAD callbacks; no CAD document created")?;
    if native_calls == 0 || execution.value["backend"] != "solidcraft"
        || execution.value["bodies"].as_array().is_none() {
        return Err(format!("Invalid model result (document: {})", target.id));
    }
    let measurement = target.finish(client, deadline, stop)
        .map_err(|error| format!("Model inspection (document: {}): {error}", target.id))?;
    let parameters = read_parameters(client, &target.id, deadline, stop);
    Ok(ModelResult {
        document_id: target.id, execution, measurement, parameters, native_calls, native_duration,
        elapsed: started.elapsed(),
    })
}

fn format_run_failure(kind: &str, diagnostic: &str, document: Option<&str>, creation_attempted: bool) -> String {
    let status = match (document, creation_attempted) {
        (Some(id), _) => format!("CAD document {id} may contain partial results."),
        (None, true) => "CAD document creation was attempted; a partial new tab may remain.".into(),
        (None, false) => "No CAD document was created.".into(),
    };
    format!("Model execution {kind}: {status}\n{diagnostic}")
}

fn read_parameters(client: &mut Connection, document: &str, deadline: Instant, stop: &AtomicBool)
    -> Result<Snapshot, String> {
    let before = command(client, "document.revision", json!({}), Some(document), deadline, stop, false)?;
    let table = command(client, "parameters.list", json!({"filter":"all"}), Some(document), deadline, stop, false)?;
    let after = command(client, "document.revision", json!({}), Some(document), deadline, stop, false)?;
    Snapshot::from_observation(document, &before, table, &after)
}
