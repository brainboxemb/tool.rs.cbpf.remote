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
