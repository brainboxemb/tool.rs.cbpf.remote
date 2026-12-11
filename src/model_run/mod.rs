//! Trusted model-run coordination. No hardcoded model dimensions or translations.

mod document;
mod input;
mod operations;
pub use input::{ModelInput, ModelSource, read_source_file, validate_source};
#[cfg(test)]
mod tests;

use cbpf_remote_control::Connection;
use cbpf_remote_model_execution::{RunResult, wasm::Execution};
use document::{NewDocument, command, scoped_command};
use serde_json::{Value, json};
use crate::parameters::{EditRequest, Snapshot, verify_change_reply};
use std::sync::{Arc, Mutex};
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

/// The connection worker owns this compiled module. Every Run creates a fresh guest.
#[derive(Default)]
pub struct RunEngine {
    execution: Option<Execution>,
}

struct CadRun {
    client: Connection,
    target: Option<NewDocument>,
    creation_attempted: bool,
    native_calls: usize,
    native_duration: Duration,
}

impl RunEngine {
    pub fn execute(
        &mut self, client: &mut Option<Connection>, input: ModelInput, stop: &Arc<AtomicBool>,
    ) -> Result<ModelResult, String> {
        self.execute_with(client, input, stop, None)
    }

    pub fn apply_parameters(
        &mut self, client: &mut Option<Connection>, input: ModelInput, edit: EditRequest,
        stop: &Arc<AtomicBool>,
    ) -> Result<ModelResult, String> {
        self.execute_with(client, input, stop, Some(edit))
    }

    fn execute_with(&mut self, client_slot: &mut Option<Connection>, input: ModelInput,
                    stop: &Arc<AtomicBool>, edit: Option<EditRequest>) -> Result<ModelResult, String> {
        let started = Instant::now();
        // Read the immutable source before compilation or any CAD traffic.
        let (_filename, source) = input.source.read()?;
        if source.trim().is_empty() {
            return Err("Model execution InvalidInput: No CAD document was created. Empty model source".into());
        }
        let client = client_slot.as_mut().ok_or("Connection is not open")?;
        // The pinned trusted module is compiled once, not once per model.
        if self.execution.is_none() {
            self.execution = Some(Execution::embedded().map_err(|error|
                format!("WASM unavailable: No CAD document was created. {error}"))?);
        }
        let engine = self.execution.as_mut().expect("Initialized embedded guest");
        let deadline = Instant::now() + MODEL_BUDGET;
        let original = edit.map(|edit| -> Result<_, String> {
            let observed = read_parameters(client, &edit.document_id, deadline, stop)?;
            edit.verify_before(&observed)?;
            Ok((edit, observed))
        }).transpose().map_err(|error| format!("Parameter Apply: {error}. No CAD document was created."))?;

        // Wasmtime Store requires owned 'static data. Move the one existing
        // connection into the synchronous callback, then recover it afterwards.
        let state = Arc::new(Mutex::new(CadRun {
            client: client_slot.take().ok_or("Connection is not open")?,
            target: None, creation_attempted: false, native_calls: 0, native_duration: Duration::ZERO,
        }));
        let callback = state.clone();
        let callback_stop = stop.clone();
        let report = engine.run(&source, move |name, params, left| {
            if callback_stop.load(Ordering::Acquire) {
                return Err("Worker stopping".into());
            }
            validate_callback(name, &params)?;
            let callback_deadline = deadline.min(Instant::now() + left);
            let mut run = callback.lock().map_err(|_| "CAD callback state unavailable")?;
            if run.target.is_none() {
                run.creation_attempted = true;
                let target = NewDocument::create(&mut run.client, callback_deadline, &callback_stop)?;
                run.target = Some(target);
            }
            let document = run.target.as_ref().unwrap().id.clone();
            let clock = Instant::now();
            let response = scoped_command(&mut run.client, name, params, &document,
                                          callback_deadline, &callback_stop)?;
            run.native_duration += clock.elapsed();
            run.native_calls += 1;
            Ok(response)
        });
        let CadRun { client, target, creation_attempted, native_calls, native_duration } =
            Arc::try_unwrap(state).map_err(|_| "CAD callback state still retained")?
                .into_inner().map_err(|_| "CAD callback state unavailable")?;
        *client_slot = Some(client);
        let client = client_slot.as_mut().expect("Restored owned CAD connection");
        let denied = report.denial.is_some();
        let execution = report.result.map_err(|error| {
            let kind = if denied { "CallbackRejected" }
                else if error.model_error { "Runtime" }
                else { error.resource.unwrap_or("WASM") };
            format_run_failure(kind, &error.message,
                target.as_ref().map(|target| target.id.as_str()), creation_attempted)
        })?;
        if stop.load(Ordering::Acquire) {
            return Err(format_run_failure("Cancelled", "Worker stopping",
                target.as_ref().map(|target| target.id.as_str()), creation_attempted));
        }
        let execution = RunResult { value: execution.value, diagnostic: execution.diagnostic, elapsed: execution.elapsed };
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
                let reply = scoped_command(client, "parameters.change", json!({"changes":batch}),
                    &target.id, deadline, stop).map_err(&partial)?;
                verify_change_reply(&reply, &batch).map_err(&partial)?;
            }
            applied_parameters = Some(json!({"source_document":edit.document_id,
                "source_revision":edit.revision,"changes":edit.changes,"native_batch":batch}));
        }
        // Verify Apply's resulting parameter values before publishing the stage.
        // An ordinary Run may still report a parameter observation error.
        let parameters = read_parameters(client, &target.id, deadline, stop);
        if let Some((edit, confirmed)) = &original {
            let actual = parameters.as_ref().map_err(|error| partial(error.clone()))?;
            edit.verify_after(confirmed, actual).map_err(&partial)?;
        }
        let measurement = target.finish(client, deadline, stop)
            .map_err(|error| format!("Model inspection (document: {}): {error}", target.id))?;
        Ok(ModelResult {
            document_id: target.id, execution, measurement, parameters, applied_parameters, native_calls, native_duration,
            elapsed: started.elapsed(),
        })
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
