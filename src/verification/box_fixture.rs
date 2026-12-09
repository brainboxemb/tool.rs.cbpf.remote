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
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::thread;

    const TIMEOUT: Duration = Duration::from_secs(2);
    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn server(handler: impl FnOnce(BufReader<TcpStream>) + Send + 'static)
        -> (u16, thread::JoinHandle<()>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let worker = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            handler(BufReader::new(socket));
        });
        (port, worker)
    }

    fn request(stream: &mut BufReader<TcpStream>) -> Value {
        let mut line = String::new();
        stream.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn box_measurement_requires_closed_body_and_all_dimensions() {
        let mut measure = json!({"body_count": 1, "bodies": [{"closed": true, "volume_mm3": 24000,
            "bbox": {"min": [0,0,0], "max": [20,30,40]}}]});
        assert!(is_expected_box(&measure));
        measure["bodies"][0]["bbox"]["max"][0] = json!(30);
        assert!(!is_expected_box(&measure));
    }

    // Exercise the real protocol without installing SolidCraft. The stub returns
    // fixed replies; the independent desktop fixture still proves actual geometry.
    #[test]
    fn box_sequence_reuses_authenticated_socket_and_targets_new_document() {
        let measure = json!({"body_count": 1, "bodies": [{
            "closed": true, "volume_mm3": 24000,
            "bbox": {"min": [0,0,0], "max": [20,30,40]}
        }]});
        let expected_measurement = measure.clone();
        let (port, worker) = server(move |mut stream| {
            assert_eq!(request(&mut stream), json!({
                "id": 1, "method": "document.revision", "params": {}, "token": TOKEN
            }));
            writeln!(stream.get_mut(), "{}", json!({
                "id": 1, "ok": true, "result": {"document_id": "original", "revision": 7}
            })).unwrap();
            let original = json!({"document_id": "original", "path": null});
            let steps = [
                (json!({"command": "document.list", "params": {}}),
                 json!({"documents": [original.clone()]})),
                (json!({"command": "file.new", "params": {"name": "CBPF Box", "new_tab": true}}),
                 json!({"document_id": "new-tab"})),
                (json!({"command": "inspect.measure", "params": {}, "document": "new-tab"}),
                 json!({"body_count": 0, "bodies": []})),
                (json!({"command": "solid.box", "params": {"length": 20, "width": 30, "height": 40}, "document": "new-tab"}),
                 json!({})),
                (json!({"command": "inspect.measure", "params": {}, "document": "new-tab"}),
                 measure),
                (json!({"command": "document.activate", "params": {"document_id": "new-tab"}}),
                 json!({})),
                (json!({"command": "document.list", "params": {}}),
                 json!({"documents": [original, {"document_id": "new-tab", "path": null, "active": true}],
                        "active_document_id": "new-tab", "start_page": false})),
            ];
            for (index, (params, result)) in steps.into_iter().enumerate() {
                let id = index + 2;
                assert_eq!(request(&mut stream), json!({
                    "id": id, "method": "engine.execute", "params": params
                }));
                writeln!(stream.get_mut(), "{}", json!({"id": id, "ok": true, "result": result})).unwrap();
            }
            let mut line = String::new();
            assert_eq!(stream.read_line(&mut line).unwrap(), 0);
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        assert_eq!(client.request("document.revision", json!({})).unwrap()["revision"], 7);
        let result = first_box(&mut client, || false).unwrap();
        assert_eq!(result.document_id, "new-tab");
        assert_eq!(result.measurement(), &expected_measurement);
        assert_eq!(result.dimensions_mm(), [20.0, 30.0, 40.0]);
        assert_eq!(result.volume_mm3(), 24000.0);
        let t = &result.timings;
        assert!([t.new_ms, t.blank_ms, t.box_ms, t.measure_ms, t.total_ms]
            .iter().all(|value| value.is_finite() && *value >= 0.0));
        drop(client);
        worker.join().unwrap();
    }

    fn reply(stream: &mut BufReader<TcpStream>, id: u64, result: Value) {
        writeln!(stream.get_mut(), "{}", json!({"id": id, "ok": true, "result": result})).unwrap();
    }

    fn assert_eof(stream: &mut BufReader<TcpStream>) {
        let mut line = String::new();
        assert_eq!(stream.read_line(&mut line).unwrap(), 0, "unexpected retry or later command");
    }

    fn box_before(stream: &mut BufReader<TcpStream>) {
        assert_eq!(request(stream), json!({
            "id": 1, "method": "document.revision", "params": {}, "token": TOKEN
        }));
        reply(stream, 1, json!({"document_id": "original", "revision": 7}));
        assert_eq!(request(stream), json!({
            "id": 2, "method": "engine.execute", "params": {"command": "document.list", "params": {}}
        }));
        reply(stream, 2, json!({"documents": [{"document_id": "original"}]}));
        assert_eq!(request(stream), json!({
            "id": 3, "method": "engine.execute",
            "params": {"command": "file.new", "params": {"name": "CBPF Box", "new_tab": true}}
        }));
    }

    fn box_write(stream: &mut BufReader<TcpStream>) {
        box_before(stream);
        reply(stream, 3, json!({"document_id": "new-tab"}));
        assert_eq!(request(stream), json!({"id": 4, "method": "engine.execute",
            "params": {"command": "inspect.measure", "params": {}, "document": "new-tab"}}));
        reply(stream, 4, json!({"body_count": 0, "bodies": []}));
        assert_eq!(request(stream), json!({"id": 5, "method": "engine.execute",
            "params": {"command": "solid.box", "params": {"length": 20, "width": 30, "height": 40},
                       "document": "new-tab"}}));
    }

    fn authenticated(port: u16) -> Connection {
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        client.request("document.revision", json!({})).unwrap();
        client
    }

    #[test]
    fn box_refusal_preserves_safe_reason_and_known_document() {
        let (port, worker) = server(|mut stream| {
            box_write(&mut stream);
            let reason = format!("Kernel refused: {}\n{}", TOKEN.to_uppercase(), "x".repeat(300));
            writeln!(stream.get_mut(), "{}", json!({"id": 5, "ok": false, "error": reason})).unwrap();
            assert_eof(&mut stream);
        });
        let mut client = authenticated(port);
        let error = first_box(&mut client, || false).unwrap_err();
        assert_eq!(error.step, "solid.box");
        assert_eq!(error.document_id.as_deref(), Some("new-tab"));
        assert_eq!(error.disposition, Disposition::Refused);
        assert!(error.reason.contains("Kernel refused: [redacted]"));
        assert!(!error.to_string().to_ascii_lowercase().contains(TOKEN));
        assert!(!error.reason.contains('\n'));
        assert!(error.reason.chars().count() <= 280);
        assert!(client.request("document.revision", json!({})).is_err());
        worker.join().unwrap();
    }

    #[test]
    fn invalid_new_document_id_is_uncertain_and_never_targets_original() {
        for invalid_id in ["", "original", TOKEN] {
            let (port, worker) = server(move |mut stream| {
                box_before(&mut stream);
                reply(&mut stream, 3, json!({"document_id": invalid_id}));
                assert_eof(&mut stream);
            });
            let mut client = authenticated(port);
            let error = first_box(&mut client, || false).unwrap_err();
            assert_eq!(error.step, "file.new");
            assert!(error.document_id.is_none());
            assert_eq!(error.disposition, Disposition::WriteOutcomeUnknown);
            assert!(error.to_string().contains("uncertain"));
            assert!(!error.to_string().contains(TOKEN));
            worker.join().unwrap();
        }
    }

    #[test]
    fn box_lost_or_invalid_write_reply_is_uncertain() {
        for invalid_reply in [None, Some(json!({"id": 6, "ok": false})),
                              Some(json!({"id": 5, "ok": true})),
                              Some(json!({"id": 5, "ok": "invalid"}))] {
            let (port, worker) = server(move |mut stream| {
                box_write(&mut stream);
                if let Some(reply) = invalid_reply {
                    writeln!(stream.get_mut(), "{reply}").unwrap();
                    assert_eof(&mut stream);
                }
            });
            let mut client = authenticated(port);
            let error = first_box(&mut client, || false).unwrap_err();
            assert_eq!(error.step, "solid.box");
            assert_eq!(error.document_id.as_deref(), Some("new-tab"));
            assert_eq!(error.disposition, Disposition::WriteOutcomeUnknown);
            assert!(client.request("document.revision", json!({})).is_err());
            worker.join().unwrap();
        }
    }

    #[test]
    fn box_write_timeout_never_retries() {
        let (port, worker) = server(|mut stream| {
            box_write(&mut stream);
            thread::sleep(Duration::from_millis(300));
            assert_eof(&mut stream);
        });
        let mut client = authenticated(port);
        let error = first_box_with_timeout(&mut client, || false, Duration::from_millis(100)).unwrap_err();
        assert_eq!(error.step, "solid.box");
        assert_eq!(error.document_id.as_deref(), Some("new-tab"));
        assert_eq!(error.disposition, Disposition::WriteOutcomeUnknown);
        worker.join().unwrap();
    }

    #[test]
    fn box_shutdown_stops_before_next_exchange() {
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
        let stop = Arc::new(AtomicBool::new(false));
        let server_stop = Arc::clone(&stop);
        let (port, worker) = server(move |mut stream| {
            box_write(&mut stream);
            server_stop.store(true, Ordering::Release);
            reply(&mut stream, 5, json!({}));
            assert_eof(&mut stream);
        });
        let mut client = authenticated(port);
        let error = first_box(&mut client, || stop.load(Ordering::Acquire)).unwrap_err();
        assert_eq!(error.step, "inspect.measure (box)");
        assert_eq!(error.document_id.as_deref(), Some("new-tab"));
        assert_eq!(error.disposition, Disposition::NotSent);
        worker.join().unwrap();
    }

    #[test]
    fn read_failure_and_geometry_failure_are_distinct() {
        for bad_geometry in [false, true] {
            let (port, worker) = server(move |mut stream| {
                box_write(&mut stream);
                reply(&mut stream, 5, json!({}));
                assert_eq!(request(&mut stream)["params"]["command"], "inspect.measure");
                if bad_geometry {
                    reply(&mut stream, 6, json!({"body_count": 0, "bodies": []}));
                } else {
                    writeln!(stream.get_mut(), "not JSON").unwrap();
                }
                assert_eof(&mut stream);
            });
            let mut client = authenticated(port);
            let error = first_box(&mut client, || false).unwrap_err();
            assert_eq!(error.step, "inspect.measure (box)");
            assert_eq!(error.document_id.as_deref(), Some("new-tab"));
            assert_eq!(error.disposition, if bad_geometry { Disposition::VerificationFailed } else { Disposition::ReadFailed });
            worker.join().unwrap();
        }
    }


}
