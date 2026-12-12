use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::AtomicU64;
use std::time::{SystemTime, UNIX_EPOCH};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";
const WAIT: Duration = Duration::from_secs(5);
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

struct TokenFile(PathBuf);

impl TokenFile {
    fn new() -> Self {
        let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "cbpf-worker-test-{}-{time}-{id}.token", std::process::id()
        ));
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
        file.write_all(TOKEN.as_bytes()).unwrap();
        Self(path)
    }

    fn config(&self, port: u16) -> Config {
        Config { port, token_file: self.0.clone() }
    }
}

impl Drop for TokenFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn server(handler: impl FnOnce(TcpListener) + Send + 'static) -> (u16, JoinHandle<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    (port, thread::spawn(move || handler(listener)))
}

fn accept(listener: &TcpListener) -> BufReader<TcpStream> {
    let deadline = Instant::now() + WAIT;
    loop {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false).unwrap();
                socket.set_read_timeout(Some(WAIT)).unwrap();
                socket.set_write_timeout(Some(WAIT)).unwrap();
                return BufReader::new(socket);
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "test client did not connect");
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("test accept: {error}"),
        }
    }
}

fn request(stream: &mut BufReader<TcpStream>, id: u64, method: &str, auth: bool) -> Value {
    let mut line = String::new();
    assert_ne!(stream.read_line(&mut line).unwrap(), 0, "missing request");
    let value: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(value["id"], id);
    assert_eq!(value["method"], method);
    if auth {
        assert_eq!(value["token"], TOKEN);
    } else {
        assert!(value.get("token").is_none());
    }
    value
}

fn reply(stream: &mut BufReader<TcpStream>, id: u64, value: Value) {
    writeln!(stream.get_mut(), "{}", json!({"id": id, "ok": true, "result": value})).unwrap();
}

fn revision(number: u64) -> Value {
    json!({"document_id": "test-doc", "revision": number})
}

fn remaining_snapshot(stream: &mut BufReader<TcpStream>, id: u64, last_revision: u64) {
    let docs = request(stream, id + 1, "engine.execute", false);
    assert_eq!(docs["params"], json!({"command": "document.list", "params": {}}));
    reply(stream, id + 1, json!({
        "documents": [{"document_id": "test-doc"}], "active_document_id": "test-doc"
    }));
    request(stream, id + 2, "document.revision", false);
    reply(stream, id + 2, revision(last_revision));
}

fn serve_snapshot(stream: &mut BufReader<TcpStream>, id: u64, auth: bool, last_revision: u64) {
    request(stream, id, "document.revision", auth);
    reply(stream, id, revision(7));
    remaining_snapshot(stream, id, last_revision);
}

fn eof(stream: &mut BufReader<TcpStream>) {
    let mut line = String::new();
    assert_eq!(stream.read_line(&mut line).unwrap(), 0, "unexpected extra request");
}

fn submit(client: &mut Client, command: Command) -> Event {
    let id = client.submit(command).unwrap();
    let event = client.wait(WAIT).unwrap();
    assert_eq!(event.id, id);
    event
}

#[test]
fn connects_checks_disconnects_and_reconnects() {
    let (port, host) = server(|listener| {
        let mut first = accept(&listener);
        serve_snapshot(&mut first, 1, true, 7);
        serve_snapshot(&mut first, 4, false, 8);
        eof(&mut first);
        let mut second = accept(&listener);
        serve_snapshot(&mut second, 1, true, 7);
        eof(&mut second);
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    assert_eq!(client.state(), State::Disconnected);
    assert!(client.submit(Command::Check).is_err());
    let Outcome::Connected(state) = submit(&mut client, Command::Connect(file.config(port))).outcome else {
        panic!("expected authenticated connection");
    };
    assert_eq!(state.document_id(), "test-doc");
    assert_eq!(state.revision(), 7);
    assert_eq!(state.document_count(), 1);
    assert!(state.stable());
    assert_eq!(client.state(), State::Connected);
    let Outcome::Checked(state) = submit(&mut client, Command::Check).outcome else {
        panic!("expected check");
    };
    assert_eq!(state.revision(), 8);
    assert!(!state.stable()); // A concurrent edit does not imply a broken socket.
    assert_eq!(client.state(), State::Connected);
    assert!(matches!(submit(&mut client, Command::Disconnect).outcome, Outcome::Disconnected));
    assert_eq!(client.state(), State::Disconnected);
    assert!(matches!(submit(&mut client, Command::Connect(file.config(port))).outcome,
                     Outcome::Connected(_)));
    assert!(matches!(submit(&mut client, Command::Disconnect).outcome, Outcome::Disconnected));
    worker.shutdown().unwrap();
    host.join().unwrap();
}

#[test]
fn delayed_authentication_does_not_block_client_or_allow_second_command() {
    let (seen_tx, seen_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (port, host) = server(move |listener| {
        let mut stream = accept(&listener);
        request(&mut stream, 1, "document.revision", true);
        seen_tx.send(()).unwrap();
        release_rx.recv_timeout(WAIT).unwrap();
        reply(&mut stream, 1, revision(7));
        remaining_snapshot(&mut stream, 1, 7);
        eof(&mut stream);
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    let id = client.submit(Command::Connect(file.config(port))).unwrap();
    seen_rx.recv_timeout(WAIT).unwrap();
    assert_eq!(client.state(), State::Connecting);
    assert!(client.pending());
    assert!(client.poll().is_none());
    assert_eq!(client.submit(Command::Check).unwrap_err().kind(), io::ErrorKind::WouldBlock);
    release_tx.send(()).unwrap();
    let event = client.wait(WAIT).unwrap();
    assert_eq!(event.id, id);
    assert!(matches!(event.outcome, Outcome::Connected(_)));
    worker.shutdown().unwrap();
    host.join().unwrap();
}

#[test]
fn authentication_refusal_is_safe_and_drops_socket() {
    let (port, host) = server(|listener| {
        let mut stream = accept(&listener);
        request(&mut stream, 1, "document.revision", true);
        writeln!(stream.get_mut(), "{}", json!({
            "ok": false, "error": format!("unauthorized: {TOKEN}")
        })).unwrap();
        eof(&mut stream);
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    let Outcome::Failed(error) = submit(&mut client, Command::Connect(file.config(port))).outcome else {
        panic!("expected refusal");
    };
    assert!(error.contains("authentication refused"));
    assert!(!error.contains(TOKEN));
    assert_eq!(client.state(), State::Failed);
    assert!(matches!(submit(&mut client, Command::Disconnect).outcome, Outcome::Disconnected));
    worker.shutdown().unwrap();
    host.join().unwrap();
}

#[test]
fn invalid_config_fails_before_network() {
    let (mut client, worker) = Worker::start().unwrap();
    let config = Config { port: 1, token_file: std::env::temp_dir() };
    let Outcome::Failed(error) = submit(&mut client, Command::Connect(config)).outcome else {
        panic!("expected invalid file");
    };
    assert!(error.contains("regular file"));
    assert_eq!(client.state(), State::Failed);
    worker.shutdown().unwrap();
}

#[test]
fn remote_closure_is_reported_on_next_check() {
    let (closed_tx, closed_rx) = mpsc::channel();
    let (port, host) = server(move |listener| {
        let mut stream = accept(&listener);
        serve_snapshot(&mut stream, 1, true, 7);
        drop(stream);
        closed_tx.send(()).unwrap();
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    assert!(matches!(submit(&mut client, Command::Connect(file.config(port))).outcome,
                     Outcome::Connected(_)));
    closed_rx.recv_timeout(WAIT).unwrap();
    assert!(matches!(submit(&mut client, Command::Check).outcome, Outcome::Failed(_)));
    assert_eq!(client.state(), State::Failed);
    assert!(matches!(submit(&mut client, Command::Disconnect).outcome, Outcome::Disconnected));
    worker.shutdown().unwrap();
    host.join().unwrap();
}

#[test]
fn shutdown_stops_between_exchanges() {
    let (seen_tx, seen_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (port, host) = server(move |listener| {
        let mut stream = accept(&listener);
        request(&mut stream, 1, "document.revision", true);
        seen_tx.send(()).unwrap();
        release_rx.recv_timeout(WAIT).unwrap();
        reply(&mut stream, 1, revision(7));
        eof(&mut stream);
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    client.submit(Command::Connect(file.config(port))).unwrap();
    seen_rx.recv_timeout(WAIT).unwrap();
    worker.request_stop();
    assert_eq!(client.submit(Command::Check).unwrap_err().to_string(), "Connection worker stopped");
    release_tx.send(()).unwrap();
    worker.shutdown().unwrap();
    host.join().unwrap();
    assert!(matches!(client.poll().unwrap().outcome, Outcome::Failed(_)));
    assert!(!client.pending());
}

#[test]
fn stale_event_does_not_overwrite_pending_state() {
    let (commands, _requests) = mpsc::sync_channel(1);
    let (results, events) = mpsc::channel();
    let mut client = Client {
        commands, events, state: State::Disconnecting,
        pending: Some(2), next_id: 3, unavailable: false,
        trace: Trace::default(),
        stop: Arc::new(AtomicBool::new(false)),
    };
    results.send(Event { id: 1, outcome: Outcome::Failed("old".into()) }).unwrap();
    assert!(client.poll().is_none());
    assert_eq!(client.state(), State::Disconnecting);
    results.send(Event { id: 2, outcome: Outcome::Disconnected }).unwrap();
    assert_eq!(client.poll().unwrap().id, 2);
    assert_eq!(client.state(), State::Disconnected);
}

#[test]
fn full_command_queue_does_not_block() {
    let (commands, _requests) = mpsc::sync_channel(1);
    let (_results, events) = mpsc::channel();
    commands.try_send(Request::Stop).ok().unwrap();
    let mut client = Client {
        commands, events, state: State::Disconnected,
        pending: None, next_id: 1, unavailable: false,
        trace: Trace::default(),
        stop: Arc::new(AtomicBool::new(false)),
    };
    let file = TokenFile::new();
    assert_eq!(client.submit(Command::Connect(file.config(1))).unwrap_err().kind(),
               io::ErrorKind::WouldBlock);
    assert_eq!(client.state(), State::Disconnected);
    assert!(!client.pending());
}

#[test]
fn cli_adapter_preserves_result_and_disconnects() {
    let (port, host) = server(|listener| {
        let mut stream = accept(&listener);
        serve_snapshot(&mut stream, 1, true, 7);
        eof(&mut stream);
    });
    let file = TokenFile::new();
    let result = crate::cli::check_once(file.config(port)).unwrap();
    assert_eq!(result["revision"], revision(7));
    assert_eq!(result["documents"]["active_document_id"], "test-doc");
    for key in ["connect_ms", "revision_ms", "documents_ms", "final_revision_ms"] {
        assert!(result[key].is_number());
    }
    host.join().unwrap();
}
fn box_command(stream: &mut BufReader<TcpStream>, id: u64, params: Value) {
    assert_eq!(request(stream, id, "engine.execute", false)["params"], params);
}

fn begin_box(stream: &mut BufReader<TcpStream>) {
    box_command(stream, 4, json!({"command": "document.list", "params": {}}));
    reply(stream, 4, json!({"documents": [{"document_id": "test-doc", "path": null}]}));
    box_command(stream, 5, json!({"command": "file.new", "params": {"name": "CBPF Box", "new_tab": true}}));
    reply(stream, 5, json!({"document_id": "new-tab"}));
    box_command(stream, 6, json!({"command": "inspect.measure", "params": {}, "document": "new-tab"}));
    reply(stream, 6, json!({"body_count": 0, "bodies": []}));
    box_command(stream, 7, json!({"command": "solid.box", "params": {"length": 20, "width": 30, "height": 40},
                                 "document": "new-tab"}));
}

fn finish_box(stream: &mut BufReader<TcpStream>) {
    reply(stream, 7, json!({}));
    box_command(stream, 8, json!({"command": "inspect.measure", "params": {}, "document": "new-tab"}));
    reply(stream, 8, json!({"body_count": 1, "bodies": [{
        "closed": true, "volume_mm3": 24000, "bbox": {"min": [0,0,0], "max": [20,30,40]}
    }]}));
    box_command(stream, 9, json!({"command": "document.activate", "params": {"document_id": "new-tab"}}));
    reply(stream, 9, json!({}));
    box_command(stream, 10, json!({"command": "document.list", "params": {}}));
    reply(stream, 10, json!({"documents": [{"document_id": "test-doc", "path": null},
                                           {"document_id": "new-tab", "path": null}],
                            "active_document_id": "new-tab", "start_page": false}));
}

#[test]
fn modeling_is_nonblocking_and_reuses_authenticated_socket() {
    let (seen_tx, seen_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (port, host) = server(move |listener| {
        let mut stream = accept(&listener);
        serve_snapshot(&mut stream, 1, true, 7);
        begin_box(&mut stream);
        seen_tx.send(()).unwrap();
        release_rx.recv_timeout(WAIT).unwrap();
        finish_box(&mut stream);
        serve_snapshot(&mut stream, 11, false, 7);
        eof(&mut stream);
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    assert!(client.submit(Command::CreateBox).is_err());
    assert!(matches!(submit(&mut client, Command::Connect(file.config(port))).outcome,
                     Outcome::Connected(_)));
    let id = client.submit(Command::CreateBox).unwrap();
    seen_rx.recv_timeout(WAIT).unwrap();
    assert_eq!(client.state(), State::Modeling);
    assert!(client.poll().is_none());
    for command in [Command::CreateBox, Command::Check, Command::Disconnect] {
        assert_eq!(client.submit(command).unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }
    release_tx.send(()).unwrap();
    let event = client.wait(WAIT).unwrap();
    assert_eq!(event.id, id);
    let Outcome::BoxCreated(result) = event.outcome else { panic!("expected box"); };
    assert_eq!(result.document_id, "new-tab");
    assert_eq!(result.dimensions_mm(), [20.0, 30.0, 40.0]);
    assert_eq!(result.volume_mm3(), 24000.0);
    assert_eq!(client.state(), State::Connected);
    assert!(matches!(submit(&mut client, Command::Check).outcome, Outcome::Checked(_)));
    assert!(matches!(submit(&mut client, Command::Disconnect).outcome, Outcome::Disconnected));
    worker.shutdown().unwrap();
    host.join().unwrap();
}

#[test]
fn modeling_failure_drops_socket_and_requires_reconnect() {
    let (port, host) = server(|listener| {
        let mut stream = accept(&listener);
        serve_snapshot(&mut stream, 1, true, 7);
        begin_box(&mut stream);
        writeln!(stream.get_mut(), "{}", json!({"id": 7, "ok": false, "error": "Kernel refused"})).unwrap();
        eof(&mut stream);
        let mut second = accept(&listener);
        serve_snapshot(&mut second, 1, true, 7);
        eof(&mut second);
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    assert!(matches!(submit(&mut client, Command::Connect(file.config(port))).outcome, Outcome::Connected(_)));
    let Outcome::BoxFailed(error) = submit(&mut client, Command::CreateBox).outcome else {
        panic!("expected structured error");
    };
    assert_eq!(error.step, "solid.box");
    assert_eq!(error.document_id.as_deref(), Some("new-tab"));
    assert!(error.reason.contains("Kernel refused"));
    assert_eq!(error.disposition, crate::verification::box_fixture::Disposition::Refused);
    assert_eq!(client.state(), State::Failed);
    assert!(client.submit(Command::CreateBox).is_err());
    assert!(client.submit(Command::Check).is_err());
    assert!(matches!(submit(&mut client, Command::Connect(file.config(port))).outcome, Outcome::Connected(_)));
    assert!(matches!(submit(&mut client, Command::Disconnect).outcome, Outcome::Disconnected));
    worker.shutdown().unwrap();
    host.join().unwrap();
}

#[test]
fn box_cli_uses_same_worker_and_preserves_output_fields() {
    let (port, host) = server(|listener| {
        let mut stream = accept(&listener);
        serve_snapshot(&mut stream, 1, true, 7);
        begin_box(&mut stream);
        finish_box(&mut stream);
        eof(&mut stream);
    });
    let file = TokenFile::new();
    let result = crate::cli::box_once(file.config(port)).unwrap();
    assert_eq!(result["document_id"], "new-tab");
    assert_eq!(result["measurement"]["bodies"][0]["volume_mm3"], 24000);
    for key in ["connect_ms", "new_ms", "blank_ms", "box_ms", "measure_ms", "total_ms"] {
        assert!(result[key].is_number());
    }
    host.join().unwrap();
}

#[test]
fn trace_records_real_exchange_ids_and_refusal_without_payloads() {
    use cbpf_remote_control::ExchangeStatus;
    let (port, host) = server(|listener| {
        let mut stream = accept(&listener);
        serve_snapshot(&mut stream, 1, true, 7);
        request(&mut stream, 4, "document.revision", false);
        writeln!(stream.get_mut(), "{}", json!({"id":4,"ok":false,"error":"private reply"})).unwrap();
        eof(&mut stream);
    });
    let file = TokenFile::new();
    let (mut client, worker) = Worker::start().unwrap();
    let connected = submit(&mut client, Command::Connect(file.config(port)));
    assert!(matches!(connected.outcome, Outcome::Connected(_)));
    let failed = submit(&mut client, Command::Check);
    assert!(matches!(failed.outcome, Outcome::Failed(_)));
    let observed = client.trace().snapshot().unwrap();
    assert_eq!(observed.rows.len(), 4);
    assert_eq!(observed.rows.iter().map(|r| r.request_id).collect::<Vec<_>>(), vec![1,2,3,4]);
    assert_eq!(observed.rows[1].operation, "document.list");
    assert_eq!(observed.rows[0].action_id, connected.id);
    assert!(observed.rows[..3].iter().all(|row| row.action == TraceAction::Connect));
    assert_eq!(observed.rows[3].action_id, failed.id);
    assert_eq!(observed.rows[3].action, TraceAction::Check);
    assert_eq!(observed.rows[3].status, ExchangeStatus::Refused);
    assert!(!format!("{observed:?}").contains("private reply"));
    worker.shutdown().unwrap();
    host.join().unwrap();
}
