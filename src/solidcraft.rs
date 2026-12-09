//! Connection to the SolidCraft desktop control channel.

use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(2);
const MAX_REPLY: usize = 1024 * 1024;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub struct Connection {
    stream: Option<BufReader<TcpStream>>,
    token: Option<String>,
    next_id: u64,
    timeout: Duration,
}

impl Connection {
    pub fn connect(port: u16, token: String) -> io::Result<Self> {
        Self::connect_with_timeout(port, token, TIMEOUT)
    }

    fn connect_with_timeout(port: u16, token: String, timeout: Duration) -> io::Result<Self> {
        if port == 0 || token.len() < 32 || token.len() > 128
            || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(invalid("Invalid control port or token"));
        }
        let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
        let socket = TcpStream::connect_timeout(&address.into(), timeout)?;
        socket.set_nodelay(true)?;
        Ok(Self {
            stream: Some(BufReader::new(socket)),
            token: Some(token),
            next_id: 1,
            timeout,
        })
    }

    pub fn revision(&mut self) -> io::Result<Value> {
        self.call("document.revision", json!({}))
    }

    pub fn documents(&mut self) -> io::Result<Value> {
        self.call("engine.execute", json!({"command": "document.list", "params": {}}))
    }

    fn call(&mut self, method: &str, params: Value) -> io::Result<Value> {
        self.exchange(method, params, self.timeout)
    }

    fn execute(&mut self, command: &str, params: Value, document: Option<&str>, timeout: Duration) -> io::Result<Value> {
        let mut request = json!({"command": command, "params": params});
        if let Some(id) = document {
            request["document"] = json!(id);
        }
        self.exchange("engine.execute", request, timeout)
    }

    pub fn first_box(&mut self) -> io::Result<Value> {
        let started = Instant::now();
        let before = self.documents()?;
        let rows = before["documents"].as_array().ok_or_else(|| invalid("Missing document list"))?;
        let model_timeout = Duration::from_secs(10);
        let step = Instant::now();
        let created = self.execute("file.new", json!({"name": "CBPF Box", "new_tab": true}), None, model_timeout)?;
        let new_ms = step.elapsed().as_secs_f64() * 1000.0;
        let id = created["document_id"].as_str().filter(|id| !id.is_empty())
            .ok_or_else(|| invalid("Missing new document ID"))?;
        if rows.iter().any(|row| row["document_id"].as_str() == Some(id)) {
            return Err(invalid("SolidCraft did not create a new document"));
        }
        let step = Instant::now();
        let blank = self.execute("inspect.measure", json!({}), Some(id), self.timeout)?;
        let blank_ms = step.elapsed().as_secs_f64() * 1000.0;
        if blank["body_count"].as_u64() != Some(0) || blank["bodies"].as_array().is_none_or(|b| !b.is_empty()) {
            return Err(invalid("New document is not empty"));
        }
        let step = Instant::now();
        self.execute("solid.box", json!({"length": 20, "width": 30, "height": 40}), Some(id), model_timeout)?;
        let box_ms = step.elapsed().as_secs_f64() * 1000.0;
        let step = Instant::now();
        let measurement = self.execute("inspect.measure", json!({}), Some(id), self.timeout)?;
        let measure_ms = step.elapsed().as_secs_f64() * 1000.0;
        if !is_expected_box(&measurement) {
            return Err(invalid("Box measurement does not match 20 x 30 x 40 mm"));
        }
        self.execute("document.activate", json!({"document_id": id}), None, model_timeout)?;
        let after = self.documents()?;
        let after_rows = after["documents"].as_array().ok_or_else(|| invalid("Missing document list"))?;
        if after["active_document_id"].as_str() != Some(id)
            || after["start_page"] != false
            || after_rows.len() != rows.len() + 1
            || !rows.iter().all(|row| after_rows.iter().any(|next| next["document_id"] == row["document_id"]))
            || !after_rows.iter().any(|row| row["document_id"].as_str() == Some(id) && row["path"].is_null()) {
            return Err(invalid("New box is not active in a separate unsaved tab"));
        }
        Ok(json!({"document_id": id, "measurement": measurement,
            "new_ms": new_ms, "blank_ms": blank_ms, "box_ms": box_ms,
            "measure_ms": measure_ms, "total_ms": started.elapsed().as_secs_f64() * 1000.0}))
    }

    fn exchange(&mut self, method: &str, params: Value, timeout: Duration) -> io::Result<Value> {
        // A failed exchange closes the socket. Never resend a request automatically.
        let mut stream = self.stream.take().ok_or_else(|| invalid("Connection closed"))?;
        let id = self.next_id;
        self.next_id += 1;
        let mut request = json!({"id": id, "method": method, "params": params});
        if let Some(token) = self.token.take() {
            request["token"] = json!(token);
        }
        let deadline = Instant::now() + timeout;
        stream.get_ref().set_write_timeout(Some(timeout))?;
        let mut line = serde_json::to_vec(&request).map_err(|_| invalid("Invalid request"))?;
        line.push(b'\n');
        stream.get_mut().write_all(&line)?;

        let mut reply = Vec::new();
        loop {
            let remaining = deadline.checked_duration_since(Instant::now())
                .filter(|duration| !duration.is_zero())
                .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "Control reply timed out"))?;
            stream.get_ref().set_read_timeout(Some(remaining))?;
            let buffer = stream.fill_buf()?;
            if buffer.is_empty() {
                return Err(invalid("Control connection ended before reply"));
            }
            let end = buffer.iter().position(|byte| *byte == b'\n');
            let count = end.map_or(buffer.len(), |index| index + 1);
            if reply.len() + count > MAX_REPLY {
                return Err(invalid("Control reply exceeds 1 MiB"));
            }
            reply.extend_from_slice(&buffer[..count]);
            stream.consume(count);
            if end.is_some() {
                break;
            }
        }
        let response: Value = serde_json::from_slice(&reply)
            .map_err(|_| invalid("Malformed control reply"))?;
        // Authentication refusal can omit the request ID.
        if response["ok"] == false && response["error"].as_str()
            .is_some_and(|error| error.starts_with("unauthorized")) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Control authentication refused"));
        }
        if response["id"].as_u64() != Some(id) {
            return Err(invalid("Unexpected control reply ID"));
        }
        if response["ok"] != true {
            return Err(invalid("SolidCraft refused the request"));
        }
        let result = response.get("result").cloned().ok_or_else(|| invalid("Missing control result"))?;
        self.stream = Some(stream);
        Ok(result)
    }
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
    use std::net::TcpListener;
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
    fn reuses_authenticated_connection() {
        let (port, worker) = server(|mut stream| {
            let first = request(&mut stream);
            assert_eq!(first, json!({"id": 1, "method": "document.revision", "params": {}, "token": TOKEN}));
            writeln!(stream.get_mut(), "{}", json!({"id": 1, "ok": true, "result": {"revision": 7}})).unwrap();
            let second = request(&mut stream);
            assert_eq!(second, json!({"id": 2, "method": "engine.execute", "params": {"command": "document.list", "params": {}}}));
            writeln!(stream.get_mut(), "{}", json!({"id": 2, "ok": true, "result": {"documents": []}})).unwrap();
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        assert_eq!(client.revision().unwrap()["revision"], 7);
        assert_eq!(client.documents().unwrap()["documents"], json!([]));
        worker.join().unwrap();
    }

    fn fails(reply: Vec<u8>, expected: &str) {
        let (port, worker) = server(move |mut stream| {
            request(&mut stream);
            let _ = stream.get_mut().write_all(&reply);
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        let error = client.revision().unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert!(!error.contains(TOKEN));
        assert_eq!(client.revision().unwrap_err().to_string(), "Connection closed");
        worker.join().unwrap();
    }

    #[test]
    fn rejects_authentication_without_leaking_token() {
        fails(format!("{{\"ok\":false,\"error\":\"unauthorized: {TOKEN}\"}}\n").into_bytes(),
              "authentication refused");
    }

    #[test]
    fn rejects_wrong_id() {
        fails(b"{\"id\":2,\"ok\":true,\"result\":{}}\n".to_vec(), "reply ID");
    }

    #[test]
    fn rejects_malformed_reply() {
        fails(b"not JSON\n".to_vec(), "Malformed");
    }

    #[test]
    fn rejects_tool_error() {
        fails(b"{\"id\":1,\"ok\":false,\"error\":\"failed\"}\n".to_vec(), "refused");
    }

    #[test]
    fn rejects_oversized_reply() {
        fails(vec![b'x'; MAX_REPLY + 1], "exceeds");
    }

    #[test]
    fn rejects_disconnect() {
        fails(Vec::new(), "ended before reply");
    }

    #[test]
    fn box_measurement_requires_closed_body_and_all_dimensions() {
        let mut measure = json!({"body_count": 1, "bodies": [{"closed": true, "volume_mm3": 24000,
            "bbox": {"min": [0,0,0], "max": [20,30,40]}}]});
        assert!(is_expected_box(&measure));
        measure["bodies"][0]["bbox"]["max"][0] = json!(30);
        assert!(!is_expected_box(&measure));
    }

    #[test]
    fn failed_targeted_write_is_not_retried() {
        let (port, worker) = server(|mut stream| {
            let first = request(&mut stream);
            assert_eq!(first, json!({"id": 1, "method": "engine.execute", "token": TOKEN,
                "params": {"command": "solid.box", "params": {"length": 20, "width": 30, "height": 40},
                    "document": "new-tab"}}));
            writeln!(stream.get_mut(), "{}", json!({"id": 1, "ok": false, "error": "failed"})).unwrap();
            let mut line = String::new();
            assert_eq!(stream.read_line(&mut line).unwrap(), 0);
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        assert!(client.execute("solid.box", json!({"length": 20, "width": 30, "height": 40}),
            Some("new-tab"), TIMEOUT).is_err());
        assert!(client.revision().is_err());
        worker.join().unwrap();
    }

    #[test]
    fn times_out() {
        let (port, worker) = server(|mut stream| {
            request(&mut stream);
            thread::sleep(Duration::from_millis(300));
        });
        let mut client = Connection::connect_with_timeout(port, TOKEN.into(), Duration::from_millis(100)).unwrap();
        let error = client.revision().unwrap_err();
        assert!(matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock));
        assert!(client.revision().is_err());
        worker.join().unwrap();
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
        let result = client.first_box().unwrap();
        assert_eq!(result["document_id"], "new-tab");
        assert_eq!(result["measurement"], expected_measurement);
        for key in ["new_ms", "blank_ms", "box_ms", "measure_ms", "total_ms"] {
            assert!(result[key].as_f64().is_some_and(|value| value >= 0.0));
        }
        drop(client);
        worker.join().unwrap();
    }

}
