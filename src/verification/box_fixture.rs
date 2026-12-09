//! Temporary direct-control verification fixture; not a modeling API.

use cbpf_remote_control::{Connection, RequestState};
use serde_json::{Value, json};
use std::fmt;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Disposition {
    NotSent,
    Refused,
    WriteOutcomeUnknown,
    ReadFailed,
    VerificationFailed,
}

#[derive(Debug)]
pub struct BoxFailure {
    pub step: &'static str,
    pub document_id: Option<String>,
    pub reason: String,
    pub disposition: Disposition,
}

impl fmt::Display for BoxFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (document: {}): {} [{:?}]. A partial new tab may remain.",
            self.step, self.document_id.as_deref().unwrap_or("unknown"), self.reason, self.disposition)?;
        if self.disposition == Disposition::WriteOutcomeUnknown {
            write!(f, " Write outcome is uncertain.")?;
        }
        Ok(())
    }
}

impl std::error::Error for BoxFailure {}

#[derive(Debug)]
pub struct BoxResult {
    pub document_id: String,
    measurement: Value,
    pub timings: BoxTimings,
}

/// Measurements of the fixed verification sequence, not transport state.
#[derive(Debug)]
pub struct BoxTimings {
    pub new_ms: f64,
    pub blank_ms: f64,
    pub box_ms: f64,
    pub measure_ms: f64,
    pub total_ms: f64,
}

impl BoxResult {
    pub fn measurement(&self) -> &Value {
        &self.measurement
    }

    /// The measurement was validated before construction.
    pub fn dimensions_mm(&self) -> [f64; 3] {
        let body = &self.measurement["bodies"][0];
        std::array::from_fn(|i|
            body["bbox"]["max"][i].as_f64().unwrap() - body["bbox"]["min"][i].as_f64().unwrap())
    }

    pub fn volume_mm3(&self) -> f64 {
        self.measurement["bodies"][0]["volume_mm3"].as_f64().unwrap()
    }
}

fn failure(step: &'static str, id: Option<&str>, reason: impl Into<String>,
           disposition: Disposition) -> BoxFailure {
    BoxFailure { step, document_id: id.map(str::to_owned), reason: reason.into(), disposition }
}

#[derive(Clone, Copy)]
enum BoxStep {
    ListBefore, CreateDocument, MeasureEmpty, CreateBox, MeasureBox, Activate, ListAfter,
}

impl BoxStep {
    fn name(self) -> &'static str {
        match self {
            Self::ListBefore => "document.list (before)",
            Self::CreateDocument => "file.new",
            Self::MeasureEmpty => "inspect.measure (empty tab)",
            Self::CreateBox => "solid.box",
            Self::MeasureBox => "inspect.measure (box)",
            Self::Activate => "document.activate",
            Self::ListAfter => "document.list (final)",
        }
    }

    fn command(self) -> &'static str {
        match self {
            Self::ListBefore | Self::ListAfter => "document.list",
            Self::CreateDocument => "file.new",
            Self::MeasureEmpty | Self::MeasureBox => "inspect.measure",
            Self::CreateBox => "solid.box",
            Self::Activate => "document.activate",
        }
    }

    fn writes(self) -> bool {
        matches!(self, Self::CreateDocument | Self::CreateBox | Self::Activate)
    }

    fn targeted(self) -> bool {
        matches!(self, Self::MeasureEmpty | Self::CreateBox | Self::MeasureBox)
    }
}

fn box_call(client: &mut Connection, step: BoxStep, params: Value, id: Option<&str>,
            stopped: &impl Fn() -> bool, model_timeout: Duration) -> Result<Value, BoxFailure> {
    if stopped() {
        return Err(failure(step.name(), id, "Worker stopping", Disposition::NotSent));
    }
    let target = if step.targeted() { id } else { None };
    let timeout = if step.writes() { model_timeout } else { client.read_timeout() };
    client.execute_request(step.command(), params, target, timeout).map_err(|error| {
        let disposition = match error.state {
            RequestState::NotSent => Disposition::NotSent,
            RequestState::Refused => Disposition::Refused,
            RequestState::PossiblySent if step.writes() => Disposition::WriteOutcomeUnknown,
            RequestState::PossiblySent => Disposition::ReadFailed,
        };
        failure(step.name(), id, error.error.to_string(), disposition)
    })
}

pub fn first_box(client: &mut Connection, stopped: impl Fn() -> bool) -> Result<BoxResult, BoxFailure> {
    first_box_with_timeout(client, stopped, Duration::from_secs(10))
}

fn first_box_with_timeout(client: &mut Connection, stopped: impl Fn() -> bool,
                          model_timeout: Duration) -> Result<BoxResult, BoxFailure> {
    let result = box_sequence(client, &stopped, model_timeout);
    if result.is_err() {
        client.close();
    }
    result
}

fn box_sequence(client: &mut Connection, stopped: &impl Fn() -> bool,
                model_timeout: Duration) -> Result<BoxResult, BoxFailure> {
    let started = Instant::now();
    let before = box_call(client, BoxStep::ListBefore, json!({}), None, stopped, model_timeout)?;
    let rows = before["documents"].as_array().filter(|rows| {
        rows.iter().all(|row| row["document_id"].as_str().is_some_and(|id| !id.is_empty()))
    }).ok_or_else(|| failure(BoxStep::ListBefore.name(), None, "Invalid document list", Disposition::VerificationFailed))?;
    let clock = Instant::now();
    let created = box_call(client, BoxStep::CreateDocument, json!({"name": "CBPF Box", "new_tab": true}),
                                None, stopped, model_timeout)?;
    let new_ms = clock.elapsed().as_secs_f64() * 1000.0;
    let id = created["document_id"].as_str().filter(|id| client.is_safe_identifier(id))
        .ok_or_else(|| failure(BoxStep::CreateDocument.name(), None, "Invalid new document ID", Disposition::WriteOutcomeUnknown))?;
    if rows.iter().any(|row| row["document_id"].as_str() == Some(id)) {
        return Err(failure(BoxStep::CreateDocument.name(), None, "SolidCraft did not create a new document", Disposition::WriteOutcomeUnknown));
    }
    let clock = Instant::now();
    let blank = box_call(client, BoxStep::MeasureEmpty, json!({}), Some(id), stopped, model_timeout)?;
    let blank_ms = clock.elapsed().as_secs_f64() * 1000.0;
    if blank["body_count"].as_u64() != Some(0) || blank["bodies"].as_array().is_none_or(|b| !b.is_empty()) {
        return Err(failure(BoxStep::MeasureEmpty.name(), Some(id), "New document is not empty", Disposition::VerificationFailed));
    }
    let clock = Instant::now();
    box_call(client, BoxStep::CreateBox, json!({"length": 20, "width": 30, "height": 40}),
                  Some(id), stopped, model_timeout)?;
    let box_ms = clock.elapsed().as_secs_f64() * 1000.0;
    let clock = Instant::now();
    let measurement = box_call(client, BoxStep::MeasureBox, json!({}), Some(id), stopped, model_timeout)?;
    let measure_ms = clock.elapsed().as_secs_f64() * 1000.0;
    if !is_expected_box(&measurement) {
        return Err(failure(BoxStep::MeasureBox.name(), Some(id), "Box measurement does not match 20 x 30 x 40 mm", Disposition::VerificationFailed));
    }
    box_call(client, BoxStep::Activate, json!({"document_id": id}), Some(id), stopped, model_timeout)?;
    let after = box_call(client, BoxStep::ListAfter, json!({}), Some(id), stopped, model_timeout)?;
    let after_rows = after["documents"].as_array().ok_or_else(||
        failure(BoxStep::ListAfter.name(), Some(id), "Missing document list", Disposition::VerificationFailed))?;
    if after["active_document_id"].as_str() != Some(id)
        || after["start_page"] != false
        || after_rows.len() != rows.len() + 1
        || !rows.iter().all(|row| after_rows.iter().any(|next| next["document_id"] == row["document_id"]))
        || !after_rows.iter().any(|row| row["document_id"].as_str() == Some(id)
            && row.get("path").is_some_and(Value::is_null)) {
        return Err(failure(BoxStep::ListAfter.name(), Some(id), "New box is not active in a separate unsaved tab", Disposition::VerificationFailed));
    }
    Ok(BoxResult {
        document_id: id.into(),
        measurement,
        timings: BoxTimings { new_ms, blank_ms, box_ms, measure_ms,
            total_ms: started.elapsed().as_secs_f64() * 1000.0 },
    })
}

fn is_expected_box(measurement: &Value) -> bool {
    let Some(bodies) = measurement["bodies"].as_array() else { return false; };
    if measurement["body_count"].as_u64() != Some(1) || bodies.len() != 1 {
        return false;
    }
    let body = &bodies[0];
    let near = |value: &Value, expected: f64| value.as_f64()
        .is_some_and(|number| (number - expected).abs() <= 0.001);
    let point = |value: &Value, expected: [f64; 3]| value.as_array()
        .is_some_and(|values| values.len() == 3 && values.iter().zip(expected).all(|(v, e)| near(v, e)));
    body["closed"] == true && near(&body["volume_mm3"], 24000.0)
        && point(&body["bbox"]["min"], [0.0, 0.0, 0.0])
        && point(&body["bbox"]["max"], [20.0, 30.0, 40.0])
}

#[cfg(test)]
mod tests;
