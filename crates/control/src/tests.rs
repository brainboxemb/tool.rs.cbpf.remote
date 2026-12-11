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
        assert_eq!(first, json!({"id": 1, "method": "fixture.read", "params": {}, "token": TOKEN}));
        writeln!(stream.get_mut(), "{}", json!({"id": 1, "ok": true, "result": {"revision": 7}})).unwrap();
        let second = request(&mut stream);
        assert_eq!(second, json!({"id": 2, "method": "engine.execute", "params": {"command": "fixture.list", "params": {}}}));
        writeln!(stream.get_mut(), "{}", json!({"id": 2, "ok": true, "result": {"documents": []}})).unwrap();
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    assert_eq!(client.request("fixture.read", json!({})).unwrap()["revision"], 7);
    assert_eq!(client.execute_request("fixture.list", json!({}), None, TIMEOUT).unwrap()["documents"], json!([]));
    worker.join().unwrap();
}

fn fails(reply: Vec<u8>, expected: &str) {
    let (port, worker) = server(move |mut stream| {
        request(&mut stream);
        let _ = stream.get_mut().write_all(&reply);
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let error = client.request("fixture.read", json!({})).unwrap_err().to_string();
    assert!(error.contains(expected), "{error}");
    assert!(!error.contains(TOKEN));
    assert_eq!(client.request("fixture.read", json!({})).unwrap_err().to_string(), "Connection closed");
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
fn failed_targeted_write_is_not_retried() {
    let (port, worker) = server(|mut stream| {
        let first = request(&mut stream);
        assert_eq!(first, json!({"id": 1, "method": "engine.execute", "token": TOKEN,
            "params": {"command": "fixture.command", "params": {"input": 7},
                "document": "new-tab"}}));
        writeln!(stream.get_mut(), "{}", json!({"id": 1, "ok": false, "error": "failed"})).unwrap();
        let mut line = String::new();
        assert_eq!(stream.read_line(&mut line).unwrap(), 0);
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let error = client.execute_request("fixture.command", json!({"input": 7}),
        Some("new-tab"), TIMEOUT).unwrap_err();
    assert_eq!(error.state, RequestState::Refused);
    assert!(client.request("fixture.read", json!({})).is_err());
    worker.join().unwrap();
}

#[test]
fn times_out() {
    let (port, worker) = server(|mut stream| {
        request(&mut stream);
        thread::sleep(Duration::from_millis(300));
    });
    let mut client = Connection::connect_with_timeout(port, TOKEN.into(), Duration::from_millis(100)).unwrap();
    let error = client.request("fixture.read", json!({})).unwrap_err();
    assert_eq!(error.state, RequestState::PossiblySent);
    assert!(matches!(error.error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock));
    let error = client.request("fixture.read", json!({})).unwrap_err();
    assert_eq!(error.state, RequestState::NotSent);
    worker.join().unwrap();
}
#[test]
fn diagnostic_redaction_removes_controls_before_matching_secret() {
    let mixed = format!("{}\n{}", &TOKEN[..16], TOKEN[16..].to_uppercase());
    assert_eq!(safe_text(&mixed, TOKEN), "[redacted]");
}

#[test]
fn native_decimal_measurement_roundtrips_exactly() {
    // Literal from the independent SolidCraft cylinder observation, not a
    // JSON value pre-rounded by the same parser under test.
    let (port, worker) = server(|mut stream| {
        let first = request(&mut stream);
        assert_eq!(first["params"]["command"], "inspect.measure");
        assert_eq!(first["params"]["document"], "new-tab");
        stream.get_mut().write_all(
            b"{\"id\":1,\"ok\":true,\"result\":{\"mass_g\":2.0263272615654158}}\n"
        ).unwrap();
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let result = client.execute_request("inspect.measure", json!({}), Some("new-tab"), TIMEOUT).unwrap();
    let expected = 2.0263272615654158_f64;
    assert_eq!(result["mass_g"].as_f64().unwrap().to_bits(), expected.to_bits());
    let serialized = serde_json::to_string(&result).unwrap();
    assert_eq!(serialized, "{\"mass_g\":2.0263272615654158}");
    worker.join().unwrap();
}

#[test]
fn backend_running_reply_is_uncertain_and_never_retried() {
    for authenticated in [false, true] {
        let (port, worker) = server(move |mut stream| {
            if authenticated {
                let first = request(&mut stream);
                assert_eq!(first["id"], 1);
                writeln!(stream.get_mut(), "{}", json!({"id": 1, "ok": true, "result": {}})).unwrap();
            }
            let sent = request(&mut stream);
            let id = if authenticated { 2 } else { 1 };
            assert_eq!(sent["id"], id);
            assert_eq!(sent["params"]["document"], "stage");
            writeln!(stream.get_mut(), "{}", json!({"id": id, "ok": false, "running": true,
                "error": format!("private path and {TOKEN}")})).unwrap();
            let mut line = String::new();
            assert_eq!(stream.read_line(&mut line).unwrap(), 0);
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        if authenticated {
            client.request("fixture.read", json!({})).unwrap();
        }
        let error = client.execute_request("solid.box", json!({}), Some("stage"), TIMEOUT).unwrap_err();
        assert_eq!(error.state, RequestState::PossiblySent);
        assert_eq!(error.error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(error.to_string(), "SolidCraft request still running; delivery outcome uncertain");
        assert_eq!(client.request("fixture.read", json!({})).unwrap_err().state, RequestState::NotSent);
        worker.join().unwrap();
    }
}

#[test]
fn busy_rejection_is_not_a_running_reply() {
    let (port, worker) = server(|mut stream| {
        request(&mut stream);
        writeln!(stream.get_mut(), "{}", json!({"id": 1, "ok": false,
            "busy": true, "error": "previous request is running"})).unwrap();
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    assert_eq!(client.request("fixture.read", json!({})).unwrap_err().state, RequestState::Refused);
    worker.join().unwrap();
}
