//! Command-line adapters for the application connection worker.

use crate::connection::{BoxResult, Client, Command, Config, Outcome, Worker};
use crate::model_run::ModelInput;
use serde_json::{Value, json};
use std::io;
use std::time::Duration;

fn command_result(client: &mut Client, command: Command) -> io::Result<Outcome> {
    client.submit(command)?;
    match client.wait(Duration::from_secs(10))?.outcome {
        Outcome::Failed(error) => Err(io::Error::other(error)),
        Outcome::BoxFailed(error) => Err(io::Error::other(error)),
        outcome => Ok(outcome),
    }
}

/// The existing read-only CLI uses the same service as the GUI.
pub fn check_once(config: Config) -> io::Result<Value> {
    let (mut client, worker) = Worker::start()?;
    let result = (|| {
        let Outcome::Connected(state) = command_result(&mut client, Command::Connect(config))? else {
            return Err(io::Error::other("Unexpected connect result"));
        };
        if !matches!(command_result(&mut client, Command::Disconnect)?, Outcome::Disconnected) {
            return Err(io::Error::other("Unexpected disconnect result"));
        }
        if !state.stable() {
            return Err(io::Error::other("Document state changed or invalid control response"));
        }
        Ok(json!({
            "revision": state.before,
            "documents": state.documents,
            "connect_ms": state.connect_ms,
            "revision_ms": state.revision_ms,
            "documents_ms": state.documents_ms,
            "final_revision_ms": state.final_revision_ms
        }))
    })();
    let stopped = worker.shutdown();
    result.and_then(|value| {
        stopped?;
        Ok(value)
    })
}

// Keep the fixed verification CLI contract at this adapter boundary.
fn box_cli_result(result: &BoxResult, connect_ms: f64) -> Value {
    let t = &result.timings;
    json!({"document_id": result.document_id, "measurement": result.measurement(),
        "new_ms": t.new_ms, "blank_ms": t.blank_ms, "box_ms": t.box_ms,
        "measure_ms": t.measure_ms, "total_ms": t.total_ms, "connect_ms": connect_ms})
}

/// Execute the fixed CAD operation through the same authenticated worker as the GUI.
pub fn box_once(config: Config) -> Result<Value, Box<dyn std::error::Error>> {
    let (mut client, worker) = Worker::start()?;
    let result = (|| -> Result<Value, Box<dyn std::error::Error>> {
        let Outcome::Connected(state) = command_result(&mut client, Command::Connect(config))? else {
            return Err("Unexpected connect result".into());
        };
        let connect_ms = state.connect_ms.ok_or("Missing connection timing")?;
        client.submit(Command::CreateBox)?;
        let result = match client.wait(Duration::from_secs(45))?.outcome {
            Outcome::BoxCreated(result) => result,
            Outcome::BoxFailed(error) => return Err(Box::new(error)),
            Outcome::Failed(error) => return Err(error.into()),
            _ => return Err("Unexpected CAD result".into()),
        };
        if !matches!(command_result(&mut client, Command::Disconnect)?, Outcome::Disconnected) {
            return Err("Unexpected disconnect result".into());
        }
        Ok(box_cli_result(&result, connect_ms))
    })();
    let stopped = worker.shutdown();
    result.and_then(|value| {
        stopped?;
        Ok(value)
    })
}


/// Run explicit model source through the same isolated sole-owner worker.
pub fn run_model_once(config: Config, input: ModelInput) -> io::Result<Value> {
    let (mut client, worker) = Worker::start()?;
    let result = (|| {
        let Outcome::Connected(state) = command_result(&mut client, Command::Connect(config))? else {
            return Err(io::Error::other("Unexpected connect result"));
        };
        if !state.stable() { return Err(io::Error::other("Unstable document state")); }
        client.submit(Command::RunModel(input))?;
        let result = match client.wait(Duration::from_secs(45))?.outcome {
            Outcome::ModelExecuted(result) => result,
            Outcome::Failed(error) => return Err(io::Error::other(error)),
            _ => return Err(io::Error::other("Unexpected model-run result")),
        };
        if !matches!(command_result(&mut client, Command::Disconnect)?, Outcome::Disconnected) {
            return Err(io::Error::other("Unexpected disconnect result"));
        }
        Ok(json!({
            "document_id": result.document_id,
            "execution_engine": "wasm",
            "design": result.execution.value,
            "diagnostic": result.execution.diagnostic,
            "execution_ms": result.execution.elapsed.as_secs_f64() * 1000.0,
            "measurement": result.measurement,
            "parameter_observation": result.parameters.as_ref().ok().map(|snapshot| snapshot.observation()),
            "parameter_error": result.parameters.as_ref().err(),
            "applied_parameters": result.applied_parameters,
            "native_calls": result.native_calls,
            "native_ms": result.native_duration.as_secs_f64() * 1000.0,
            "total_ms": result.elapsed.as_secs_f64() * 1000.0,
            "connect_ms": state.connect_ms
        }))
    })();
    let stopped = worker.shutdown();
    result.and_then(|value| {
        stopped?;
        Ok(value)
    })
}
