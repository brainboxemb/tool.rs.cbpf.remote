//! Trusted model-run coordination. No hardcoded model dimensions or translations.

mod document;
#[cfg(test)]
mod tests;

use cbpf_remote_control::Connection;
use cbpf_remote_model_execution::{RunResult, run_model};
use document::{NewDocument, command};
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MODEL_BUDGET: Duration = Duration::from_secs(30);
const SOURCE_FILE_LIMIT: u64 = 4096;

pub struct ModelInput {
    pub python: PathBuf,
    pub cbpf_source: PathBuf,
    pub model_file: PathBuf,
}

#[derive(Debug)]
pub struct ModelResult {
    pub document_id: String,
    pub execution: RunResult,
    pub measurement: Value,
    pub native_calls: usize,
    pub native_duration: Duration,
    pub elapsed: Duration,
}

fn validate_native(name: &str, params: &Value) -> Result<(), String> {
    // Pilot capability, not a second geometry API or a security sandbox.
    if name != "solid.box" {
        return Err(format!("unsupported native command: {name}"));
    }
    let object = params.as_object().ok_or("native parameters must be an object")?;
    if params["operation"] != "new" || object.keys().any(|key|
        !["length", "width", "height", "corner", "operation", "body_name"].contains(&key.as_str())) {
        return Err("unsupported solid.box operation or parameter".into());
    }
    Ok(())
}

pub fn execute(
    client: &mut Connection, input: ModelInput, stop: &AtomicBool,
) -> Result<ModelResult, String> {
    let started = Instant::now();
    let deadline = started + MODEL_BUDGET;
    let file = File::open(&input.model_file).map_err(|error| format!("Model file: {error}"))?;
    if !file.metadata().map_err(|error| error.to_string())?.is_file() {
        return Err("Model path is not a regular file".into());
    }
    let mut source = String::new();
    file.take(SOURCE_FILE_LIMIT + 1).read_to_string(&mut source)
        .map_err(|error| format!("Model source: {error}"))?;
    if source.len() as u64 > SOURCE_FILE_LIMIT {
        return Err("Model source exceeds fixture limit".into());
    }
    let filename = input.model_file.to_str().ok_or("Model filename must be UTF-8")?;
    let mut target: Option<NewDocument> = None;
    let mut native_calls = 0;
    let mut native_duration = Duration::ZERO;

    let execution = run_model(
        &input.python, &input.cbpf_source, filename, &source,
        deadline.saturating_duration_since(Instant::now()),
        |name, params, left| {
            if stop.load(Ordering::Acquire) {
                return Err("Worker stopping".into());
            }
            validate_native(name, params)?;
            let callback_deadline = deadline.min(Instant::now() + left);
            if target.is_none() {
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
