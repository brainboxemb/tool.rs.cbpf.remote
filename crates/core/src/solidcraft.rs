//! CAD command sequences and authorization. Transport belongs to the control crate.

use cbpf_remote_control::Connection as Transport;
use serde_json::{Value, json};
use std::fmt;
use std::io;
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
    pub dimensions_mm: [f64; 3],
    pub volume_mm3: f64,
    measurement: Value,
    new_ms: f64,
    blank_ms: f64,
    box_ms: f64,
    measure_ms: f64,
    total_ms: f64,
}

impl BoxResult {
    pub fn cli_result(&self, connect_ms: f64) -> Value {
        json!({"document_id": self.document_id, "measurement": self.measurement,
            "new_ms": self.new_ms, "blank_ms": self.blank_ms, "box_ms": self.box_ms,
            "measure_ms": self.measure_ms, "total_ms": self.total_ms, "connect_ms": connect_ms})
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

pub struct Connection {
    transport: Transport,
}

impl Connection {
    pub fn connect(port: u16, token: String) -> io::Result<Self> {
        Ok(Self { transport: Transport::connect(port, token)? })
    }

    pub fn revision(&mut self) -> io::Result<Value> { self.transport.revision() }

    pub fn documents(&mut self) -> io::Result<Value> { self.transport.documents() }

    fn box_call(&mut self, step: BoxStep, params: Value, id: Option<&str>,
                stopped: &impl Fn() -> bool, model_timeout: Duration) -> Result<Value, BoxFailure> {
        if stopped() {
            return Err(failure(step.name(), id, "Worker stopping", Disposition::NotSent));
        }
        let target = if step.targeted() { id } else { None };
        let timeout = if step.writes() { model_timeout } else { self.transport.read_timeout() };
        self.transport.execute_request(step.command(), params, target, timeout).map_err(|error| {
            let disposition = if !error.sent { Disposition::NotSent }
                else if error.refused { Disposition::Refused }
                else if step.writes() { Disposition::WriteOutcomeUnknown }
                else { Disposition::ReadFailed };
            failure(step.name(), id, error.error.to_string(), disposition)
        })
    }

    #[cfg(feature = "model-runtime")]
    fn model_call(&mut self, step: BoxStep, params: Value, id: Option<&str>,
                  deadline: Instant, stopped: &impl Fn() -> bool) -> Result<Value, BoxFailure> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if stopped() || remaining.is_zero() {
            return Err(failure(step.name(), id, "Worker stopped or callback deadline reached", Disposition::NotSent));
        }
        let limit = if step.writes() { Duration::from_secs(10) } else { self.transport.read_timeout() };
        let target = if step.targeted() { id } else { None };
        self.transport.execute_request(step.command(), params, target, remaining.min(limit)).map_err(|error| {
            let disposition = if !error.sent { Disposition::NotSent }
                else if error.refused { Disposition::Refused }
                else if step.writes() { Disposition::WriteOutcomeUnknown }
                else { Disposition::ReadFailed };
            failure(step.name(), id, error.error.to_string(), disposition)
        })
    }

    #[cfg(feature = "model-runtime")]
    pub fn run_model(&mut self, worker: &crate::model_runtime::Worker, directory: std::path::PathBuf, source: String,
                       stopped: impl Fn() -> bool) -> Result<Value, BoxFailure> {
        let result = self.model_sequence(worker, directory, source, &stopped);
        if result.is_err() { self.transport.close(); }
        result
    }

    #[cfg(feature = "model-runtime")]
    fn model_sequence(&mut self, worker: &crate::model_runtime::Worker, directory: std::path::PathBuf, source: String,
                      stopped: &impl Fn() -> bool) -> Result<Value, BoxFailure> {
        let clock = Instant::now();
        let receiver = worker.submit(directory, source).map_err(|e| failure("Runtime submission", None,
            e.to_string(), Disposition::NotSent))?;
        self.model_messages(receiver, clock, stopped)
    }

    #[cfg(feature = "model-runtime")]
    fn model_messages(&mut self, receiver: std::sync::mpsc::Receiver<crate::model_runtime::Message>,
                      clock: Instant, stopped: &impl Fn() -> bool) -> Result<Value, BoxFailure> {
        use crate::model_runtime::Message;
        use crate::model_request::{BoxSpec, permitted};
        use std::sync::mpsc::RecvTimeoutError;
        let mut document: Option<String> = None;
        let mut before = Vec::new();
        let mut measurement = None;
        let mut spec: Option<BoxSpec> = None;
        let mut first_error = None;
        let mut run_id: Option<String> = None;
        let mut index = 0;
        let overall = clock + Duration::from_secs(240);
        let timing = loop {
            if stopped() || Instant::now() >= overall {
                return Err(first_error.unwrap_or_else(|| failure("Model execution", document.as_deref(),
                    "Worker stopped or model wait expired", Disposition::VerificationFailed)));
            }
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(first_error.unwrap_or_else(||
                    failure("Runtime", document.as_deref(), "Model worker stopped", Disposition::VerificationFailed))),
                Ok(Message::Finished(result)) => {
                    if let Some(error) = first_error { return Err(error); }
                    break result.map_err(|reason| failure("CBPF execution", document.as_deref(),
                        self.transport.safe_reason(&reason), Disposition::VerificationFailed))?;
                }
                Ok(Message::Callback(call)) => {
                    let result = (|| {
                        if first_error.is_some() || call.run_id.is_empty()
                            || run_id.as_ref().is_some_and(|id| id != &call.run_id)
                            || !permitted(index, &call.command, &call.params) {
                            return Err(failure("CAD callback authorization", document.as_deref(),
                                "Unexpected model command, parameters or run identity", Disposition::NotSent));
                        }
                        if stopped() || call.deadline <= Instant::now() {
                            return Err(failure("CAD callback", document.as_deref(),
                                "Callback expired before dispatch", Disposition::NotSent));
                        }
                        run_id.get_or_insert_with(|| call.run_id.clone());
                        if index == 0 {
                            spec = BoxSpec::from_request(&call.params);
                            let listed = self.model_call(BoxStep::ListBefore, json!({}), None, call.deadline, stopped)?;
                            before = listed["documents"].as_array().filter(|rows| rows.iter().all(|row|
                                row["document_id"].as_str().is_some_and(|id| !id.is_empty())))
                                .ok_or_else(|| failure(BoxStep::ListBefore.name(), None, "Invalid document list", Disposition::VerificationFailed))?
                                .clone();
                            let created = self.model_call(BoxStep::CreateDocument, json!({"name":"CBPF Model","new_tab":true}),
                                None, call.deadline, stopped)?;
                            let id = created["document_id"].as_str().filter(|id| self.transport.valid_document_id(id)
                                && !before.iter().any(|row| row["document_id"].as_str() == Some(id)))
                                .ok_or_else(|| failure(BoxStep::CreateDocument.name(), None,
                                    "Invalid or existing document ID", Disposition::WriteOutcomeUnknown))?;
                            document = Some(id.to_owned());
                            let blank = self.model_call(BoxStep::MeasureEmpty, json!({}), document.as_deref(), call.deadline, stopped)?;
                            if blank["body_count"].as_u64() != Some(0) || blank["bodies"].as_array().is_none_or(|b| !b.is_empty()) {
                                return Err(failure(BoxStep::MeasureEmpty.name(), document.as_deref(),
                                    "New document is not empty", Disposition::VerificationFailed));
                            }
                            self.model_call(BoxStep::CreateBox, call.params, document.as_deref(), call.deadline, stopped)
                        } else {
                            let measured = self.model_call(BoxStep::MeasureBox, call.params, document.as_deref(), call.deadline, stopped)?;
                            if !spec.as_ref().is_some_and(|expected| expected.matches_measurement(&measured)) {
                                return Err(failure(BoxStep::MeasureBox.name(), document.as_deref(),
                                    "CBPF box measurement does not match the accepted request", Disposition::VerificationFailed));
                            }
                            measurement = Some(measured.clone());
                            Ok(measured)
                        }
                    })();
                    match result {
                        Ok(value) => {
                            index += 1;
                            if call.reply.send(Ok(value)).is_err() {
                                first_error.get_or_insert_with(|| failure("CAD callback reply", document.as_deref(),
                                    "Runtime stopped waiting for CAD result", Disposition::VerificationFailed));
                            }
                        }
                        Err(error) => {
                            let reason = error.to_string();
                            first_error.get_or_insert(error);
                            let _ = call.reply.send(Err(reason));
                        }
                    }
                }
            }
        };
        let id = document.as_deref().ok_or_else(|| failure("CBPF execution", None,
            "No new document was created", Disposition::VerificationFailed))?;
        let measurement = measurement.filter(|_| index == 2).ok_or_else(|| failure("CBPF execution", Some(id),
            "Missing measured model", Disposition::VerificationFailed))?;
        let expected = spec.ok_or_else(|| failure("CBPF execution", Some(id), "Missing accepted box", Disposition::VerificationFailed))?;
        if (timing.volume_mm3 - expected.volume()).abs() > 0.001 {
            return Err(failure("CBPF execution", Some(id), "Runtime volume differs from measured box", Disposition::VerificationFailed));
        }
        let deadline = Instant::now() + Duration::from_secs(12);
        self.model_call(BoxStep::Activate, json!({"document_id":id}), Some(id), deadline, stopped)?;
        let after = self.model_call(BoxStep::ListAfter, json!({}), Some(id), deadline, stopped)?;
        let rows = after["documents"].as_array().ok_or_else(|| failure(BoxStep::ListAfter.name(), Some(id),
            "Missing document list", Disposition::VerificationFailed))?;
        if after["active_document_id"].as_str() != Some(id) || after["start_page"] != false
            || rows.len() != before.len()+1
            || !before.iter().all(|row| rows.iter().any(|next| next["document_id"] == row["document_id"]))
            || !rows.iter().any(|row| row["document_id"].as_str() == Some(id)
                && row.get("path").is_some_and(Value::is_null)) {
            return Err(failure(BoxStep::ListAfter.name(), Some(id), "New model is not active in a separate unsaved tab",
                Disposition::VerificationFailed));
        }
        Ok(json!({"document_id":id, "measurement":measurement, "dimensions_mm":expected.dimensions, "volume_mm3":expected.volume(), "load_ms":timing.load_ms,
            "run_ms":timing.run_ms, "total_ms":clock.elapsed().as_secs_f64()*1000.0}))
    }

    pub fn first_box(&mut self, stopped: impl Fn() -> bool) -> Result<BoxResult, BoxFailure> {
        self.first_box_with_timeout(stopped, Duration::from_secs(10))
    }

    fn first_box_with_timeout(&mut self, stopped: impl Fn() -> bool,
                              model_timeout: Duration) -> Result<BoxResult, BoxFailure> {
        let result = self.box_sequence(&stopped, model_timeout);
        if result.is_err() {
            self.transport.close();
        }
        result
    }

    fn box_sequence(&mut self, stopped: &impl Fn() -> bool,
                    model_timeout: Duration) -> Result<BoxResult, BoxFailure> {
        let started = Instant::now();
        let before = self.box_call(BoxStep::ListBefore, json!({}), None, stopped, model_timeout)?;
        let rows = before["documents"].as_array().filter(|rows| {
            rows.iter().all(|row| row["document_id"].as_str().is_some_and(|id| !id.is_empty()))
        }).ok_or_else(|| failure(BoxStep::ListBefore.name(), None, "Invalid document list", Disposition::VerificationFailed))?;
        let clock = Instant::now();
        let created = self.box_call(BoxStep::CreateDocument, json!({"name": "CBPF Box", "new_tab": true}),
                                    None, stopped, model_timeout)?;
        let new_ms = clock.elapsed().as_secs_f64() * 1000.0;
        let id = created["document_id"].as_str().filter(|id| self.transport.valid_document_id(id))
            .ok_or_else(|| failure(BoxStep::CreateDocument.name(), None, "Invalid new document ID", Disposition::WriteOutcomeUnknown))?;
        if rows.iter().any(|row| row["document_id"].as_str() == Some(id)) {
            return Err(failure(BoxStep::CreateDocument.name(), None, "SolidCraft did not create a new document", Disposition::WriteOutcomeUnknown));
        }
        let clock = Instant::now();
        let blank = self.box_call(BoxStep::MeasureEmpty, json!({}), Some(id), stopped, model_timeout)?;
        let blank_ms = clock.elapsed().as_secs_f64() * 1000.0;
        if blank["body_count"].as_u64() != Some(0) || blank["bodies"].as_array().is_none_or(|b| !b.is_empty()) {
            return Err(failure(BoxStep::MeasureEmpty.name(), Some(id), "New document is not empty", Disposition::VerificationFailed));
        }
        let clock = Instant::now();
        self.box_call(BoxStep::CreateBox, json!({"length": 20, "width": 30, "height": 40}),
                      Some(id), stopped, model_timeout)?;
        let box_ms = clock.elapsed().as_secs_f64() * 1000.0;
        let clock = Instant::now();
        let measurement = self.box_call(BoxStep::MeasureBox, json!({}), Some(id), stopped, model_timeout)?;
        let measure_ms = clock.elapsed().as_secs_f64() * 1000.0;
        if !is_expected_box(&measurement) {
            return Err(failure(BoxStep::MeasureBox.name(), Some(id), "Box measurement does not match 20 x 30 x 40 mm", Disposition::VerificationFailed));
        }
        self.box_call(BoxStep::Activate, json!({"document_id": id}), Some(id), stopped, model_timeout)?;
        let after = self.box_call(BoxStep::ListAfter, json!({}), Some(id), stopped, model_timeout)?;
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
        let body = &measurement["bodies"][0];
        let dimensions_mm = std::array::from_fn(|i|
            body["bbox"]["max"][i].as_f64().unwrap() - body["bbox"]["min"][i].as_f64().unwrap());
        let volume_mm3 = body["volume_mm3"].as_f64().unwrap();
        Ok(BoxResult { document_id: id.into(), dimensions_mm, volume_mm3, measurement,
            new_ms, blank_ms, box_ms, measure_ms, total_ms: started.elapsed().as_secs_f64() * 1000.0 })
    }

}

fn is_expected_box(measurement: &Value) -> bool {
    is_box_at(measurement, [0.0,0.0,0.0], [20.0,30.0,40.0])
}

fn is_box_at(measurement: &Value, min: [f64;3], max: [f64;3]) -> bool {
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
        && point(&body["bbox"]["min"], min)
        && point(&body["bbox"]["max"], max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    const TIMEOUT: Duration = Duration::from_secs(2);
    use std::thread;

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
        assert_eq!(client.revision().unwrap()["revision"], 7);
        let result = client.first_box(|| false).unwrap().cli_result(0.0);
        assert_eq!(result["document_id"], "new-tab");
        assert_eq!(result["measurement"], expected_measurement);
        for key in ["new_ms", "blank_ms", "box_ms", "measure_ms", "total_ms"] {
            assert!(result[key].as_f64().is_some_and(|value| value >= 0.0));
        }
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
        client.revision().unwrap();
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
        let error = client.first_box(|| false).unwrap_err();
        assert_eq!(error.step, "solid.box");
        assert_eq!(error.document_id.as_deref(), Some("new-tab"));
        assert_eq!(error.disposition, Disposition::Refused);
        assert!(error.reason.contains("Kernel refused: [redacted]"));
        assert!(!error.to_string().to_ascii_lowercase().contains(TOKEN));
        assert!(!error.reason.contains('\n'));
        assert!(error.reason.chars().count() <= 280);
        assert!(client.revision().is_err());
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
            let error = client.first_box(|| false).unwrap_err();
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
            let error = client.first_box(|| false).unwrap_err();
            assert_eq!(error.step, "solid.box");
            assert_eq!(error.document_id.as_deref(), Some("new-tab"));
            assert_eq!(error.disposition, Disposition::WriteOutcomeUnknown);
            assert!(client.revision().is_err());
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
        let error = client.first_box_with_timeout(|| false, Duration::from_millis(100)).unwrap_err();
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
        let error = client.first_box(|| stop.load(Ordering::Acquire)).unwrap_err();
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
            let error = client.first_box(|| false).unwrap_err();
            assert_eq!(error.step, "inspect.measure (box)");
            assert_eq!(error.document_id.as_deref(), Some("new-tab"));
            assert_eq!(error.disposition, if bad_geometry { Disposition::VerificationFailed } else { Disposition::ReadFailed });
            worker.join().unwrap();
        }
    }

    #[cfg(feature = "model-runtime")]
    fn centered_parameters() -> Value {
        json!({"operation":"new","body_name":"FixtureBody","length":20,"width":30,
               "height":40,"corner":[-10,-15,-20]})
    }

    #[cfg(feature = "model-runtime")]
    fn simulated_callback(sender: &std::sync::mpsc::SyncSender<crate::model_runtime::Message>,
                          command: &str, params: Value, deadline: Instant)
        -> Result<Value, String> {
        use crate::model_runtime::{Callback, Message};
        let (reply, result) = std::sync::mpsc::sync_channel(1);
        sender.send(Message::Callback(Callback { command: command.into(), params, run_id:"fixture-run".into(),
            deadline, reply })).unwrap_or_else(|_| panic!("CAD owner dropped callback"));
        result.recv_timeout(Duration::from_secs(3)).unwrap()
    }

    #[cfg(feature = "model-runtime")]
    #[test]
    fn model_owner_targets_new_tab_and_waits_for_completed_run() {
        use crate::model_runtime::{Message, Timing};
        let geometry = json!({"body_count":1,"bodies":[{"name":"FixtureBody","closed":true,
            "volume_mm3":24000,"bbox":{"min":[-10,-15,-20],"max":[10,15,20]}}]});
        let expected = geometry.clone();
        let (port, server) = server(move |mut stream| {
            assert_eq!(request(&mut stream),json!({"id":1,"method":"document.revision","params":{},"token":TOKEN}));
            reply(&mut stream,1,json!({"document_id":"original","revision":7}));
            let original = json!({"document_id":"original","path":null});
            let steps = [
                (json!({"command":"document.list","params":{}}),json!({"documents":[original.clone()]})),
                (json!({"command":"file.new","params":{"name":"CBPF Model","new_tab":true}}),json!({"document_id":"new-tab"})),
                (json!({"command":"inspect.measure","params":{},"document":"new-tab"}),json!({"body_count":0,"bodies":[]})),
                (json!({"command":"solid.box","params":centered_parameters(),"document":"new-tab"}),json!({"created_bodies":["FixtureBody"]})),
                (json!({"command":"inspect.measure","params":{},"document":"new-tab"}),geometry),
                (json!({"command":"document.activate","params":{"document_id":"new-tab"}}),json!({})),
                (json!({"command":"document.list","params":{}}),json!({"documents":[original,{"document_id":"new-tab","path":null}],
                    "active_document_id":"new-tab","start_page":false})),
            ];
            for (i,(params,result)) in steps.into_iter().enumerate() {
                let id = (i+2) as u64;
                assert_eq!(request(&mut stream),json!({"id":id,"method":"engine.execute","params":params}));
                reply(&mut stream,id,result);
            }
            assert_eof(&mut stream);
        });
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let model = thread::spawn(move || {
            let deadline = Instant::now()+Duration::from_secs(3);
            assert_eq!(simulated_callback(&sender,"solid.box",centered_parameters(),deadline).unwrap(),
                json!({"created_bodies":["FixtureBody"]}));
            assert_eq!(simulated_callback(&sender,"inspect.measure",json!({}),deadline).unwrap(),expected);
            sender.send(Message::Finished(Ok(Timing { load_ms:0.0,run_ms:10.0,volume_mm3:24000.0 })))
                .unwrap_or_else(|_| panic!("CAD owner dropped completion"));
        });
        let mut client = authenticated(port);
        let result = client.model_messages(receiver,Instant::now(),&|| false).unwrap();
        assert_eq!(result["document_id"],"new-tab");
        assert_eq!(result["measurement"]["bodies"][0]["volume_mm3"],24000);
        drop(client);
        model.join().unwrap();
        server.join().unwrap();
    }

    #[cfg(feature = "model-runtime")]
    #[test]
    fn model_owner_refuses_target_injection_before_any_cad_command() {
        use crate::model_runtime::Message;
        let (port, server) = server(|mut stream| {
            assert_eq!(request(&mut stream),json!({"id":1,"method":"document.revision","params":{},"token":TOKEN}));
            reply(&mut stream,1,json!({"document_id":"original","revision":7}));
            assert_eof(&mut stream);
        });
        let (sender,receiver) = std::sync::mpsc::sync_channel(1);
        let model = thread::spawn(move || {
            let mut params = centered_parameters();
            params["document"] = json!("original");
            assert!(simulated_callback(&sender,"solid.box",params,Instant::now()+Duration::from_secs(2)).is_err());
            sender.send(Message::Finished(Err("Runtime refused".into())))
                .unwrap_or_else(|_| panic!("CAD owner dropped completion"));
        });
        let mut client = authenticated(port);
        let error = client.model_messages(receiver,Instant::now(),&|| false).unwrap_err();
        assert_eq!(error.step,"CAD callback authorization");
        assert_eq!(error.disposition,Disposition::NotSent);
        assert!(error.document_id.is_none());
        drop(client);
        model.join().unwrap();
        server.join().unwrap();
    }

}
