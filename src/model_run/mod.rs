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
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MODEL_BUDGET: Duration = Duration::from_secs(30);
#[derive(Debug)]
pub struct ModelResult {
    pub document_id: String,
    pub execution: RunResult,
    pub measurement: Value,
    pub native_calls: usize,
    pub native_duration: Duration,
    pub elapsed: Duration,
}

use operations::{observed_bodies, validate_native, validate_declaration};

pub fn execute(
    client: &mut Connection, input: ModelInput, stop: &AtomicBool,
) -> Result<ModelResult, String> {
    let started = Instant::now();
    let deadline = started + MODEL_BUDGET;
    let executable = std::env::current_exe().map_err(|error| format!("Cannot locate CBPF Remote: {error}"))?;
    let (filename, source) = input.source.read()?;
    let mut target: Option<NewDocument> = None;
    let mut observed = Vec::new();
    let mut geometry_started = false;
    let mut native_calls = 0;
    let mut native_duration = Duration::ZERO;

    let execution = run_linked_model(
        &executable, &filename, &source,
        deadline.saturating_duration_since(Instant::now()),
        |name, params, left| {
            if stop.load(Ordering::Acquire) {
                return Err("Worker stopping".into());
            }
            let declaration = name == "parameters.add";
            if declaration {
                validate_declaration(params, geometry_started)?;
            } else {
                validate_native(name, params, &observed)?;
            }
            let callback_deadline = deadline.min(Instant::now() + left);
            if target.is_none() {
                target = Some(NewDocument::create(client, callback_deadline, stop)?);
            }
            let document = &target.as_ref().unwrap().id;
            let clock = Instant::now();
            let response = command(client, name, params.clone(), Some(document), callback_deadline, stop, true)?;
            native_duration += clock.elapsed();
            native_calls += 1;
            if !declaration {
                geometry_started = true;
                observed = observed_bodies(&response)?;
            }
            Ok(response)
        },
    ).map_err(|error| {
        let document = target.as_ref().map(|target| target.id.as_str()).unwrap_or("none or unknown");
        format!("Model execution {:?} (document: {document}): {}. A partial new tab may remain if creation started.",
            error.kind, error.diagnostic)
    })?;
    let target = target.ok_or("Model returned no supported native command")?;
    if native_calls == 0 || execution.value["backend"] != "solidcraft"
        || execution.value["bodies"].as_array().is_none_or(|bodies| bodies.is_empty()) {
        return Err(format!("Invalid model result (document: {})", target.id));
    }
    let measurement = target.finish(client, deadline, stop)
        .map_err(|error| format!("Model inspection (document: {}): {error}", target.id))?;
    Ok(ModelResult {
        document_id: target.id, execution, measurement, native_calls, native_duration,
        elapsed: started.elapsed(),
    })
}
