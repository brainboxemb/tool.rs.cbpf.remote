//! Trusted model-run coordination. No hardcoded model dimensions or translations.

mod document;
mod input;
mod operations;
pub use input::{ModelInput, ModelSource, read_source_file, validate_source};
#[cfg(test)]
mod tests;

use cbpf_remote_control::Connection;
use cbpf_remote_model_execution::{RunResult, run_linked_model};
use document::{NewDocument, command, scoped_callback};
use serde_json::{Value, json};
use crate::parameters::{EditRequest, Snapshot, verify_change_reply};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MODEL_BUDGET: Duration = Duration::from_secs(30);
#[derive(Debug)]
pub struct ModelResult {
    pub document_id: String,
    pub execution: RunResult,
    pub measurement: Value,
    pub parameters: Result<Snapshot, String>,
    pub applied_parameters: Option<Value>,
    pub native_calls: usize,
    pub native_duration: Duration,
    pub elapsed: Duration,
}

use operations::validate_callback;

pub fn execute(
    client: &mut Connection, input: ModelInput, stop: &AtomicBool,
) -> Result<ModelResult, String> {
    execute_with(client, input, stop, None)
}

pub fn apply_parameters(client: &mut Connection, input: ModelInput, edit: EditRequest,
                        stop: &AtomicBool) -> Result<ModelResult, String> {
    execute_with(client, input, stop, Some(edit))
}

fn execute_with(client: &mut Connection, input: ModelInput, stop: &AtomicBool,
                edit: Option<EditRequest>) -> Result<ModelResult, String> {
    let started = Instant::now();
    let deadline = started + MODEL_BUDGET;
    // Capture source before any Apply pre-read. This establishes identity, not origin.
    let (filename, source) = input.source.read()?;
    if source.trim().is_empty() || filename.is_empty() || filename.contains('\0') {
        return Err("Model execution InvalidInput: No CAD document was created. Invalid model source or filename".into());
    }
    let original = edit.map(|edit| -> Result<_, String> {
        let observed = read_parameters(client, &edit.document_id, deadline, stop)?;
        edit.verify_before(&observed)?;
        Ok((edit, observed))
    }).transpose().map_err(|error| format!("Parameter Apply: {error}. No CAD document was created."))?;
    let executable = std::env::current_exe().map_err(|error| format!("Cannot locate CBPF Remote: {error}"))?;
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
            let response = scoped_callback(client, name, params.clone(), document, callback_deadline, stop)?;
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
    let partial = |error: String| format!("Parameter Apply (document: {}): {error}. New CAD tab may contain partial results.", target.id);
    let mut applied_parameters = None;
    if let Some((edit, confirmed)) = &original {
        let generated = read_parameters(client, &target.id, deadline, stop).map_err(&partial)?;
        let batch = edit.batch(confirmed, &generated).map_err(&partial)?;
        if !batch.is_empty() {
            let reply = command(client, "parameters.change", json!({"changes":batch}),
                Some(&target.id), deadline, stop, true).map_err(&partial)?;
            verify_change_reply(&reply, &batch).map_err(&partial)?;
        }
        applied_parameters = Some(json!({"source_document":edit.document_id,
            "source_revision":edit.revision,"changes":edit.changes,"native_batch":batch}));
    }
    let (measurement, parameters) = observe_and_publish(client, &target,
        original.as_ref().map(|(edit, confirmed)| (edit, confirmed)), deadline, stop)?;
    Ok(ModelResult {
        document_id: target.id, execution, measurement, parameters, applied_parameters, native_calls, native_duration,
        elapsed: started.elapsed(),
    })
}

fn observe_and_publish(
    client: &mut Connection, target: &NewDocument, original: Option<(&EditRequest, &Snapshot)>,
    deadline: Instant, stop: &AtomicBool,
) -> Result<(Value, Result<Snapshot, String>), String> {
    let inspection = |error: String| format!("Model inspection (document: {}): {error}. New CAD tab may contain partial results.", target.id);
    let measurement = target.measure(client, deadline, stop).map_err(&inspection)?;
    if let Some((edit, confirmed)) = original {
        let partial = |error: String| format!("Parameter Apply (document: {}): {error}. New CAD tab may contain partial results.", target.id);
        let parameters = read_parameters(client, &target.id, deadline, stop).map_err(&partial)?;
        edit.verify_after(confirmed, &parameters).map_err(&partial)?;
        target.publish(client, deadline, stop).map_err(&inspection)?;
        Ok((measurement, Ok(parameters)))
    } else {
        target.publish(client, deadline, stop).map_err(&inspection)?;
        // A successful ordinary Run can have geometry but no confirmed parameter table.
        Ok((measurement, read_parameters(client, &target.id, deadline, stop)))
    }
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
