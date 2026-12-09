//! Independent SolidCraft connection and command service.

use crate::solidcraft::Connection;
pub use crate::solidcraft::{BoxFailure, BoxResult};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Disconnected,
    Connecting,
    Connected,
    Checking,
    Modeling,
    Disconnecting,
    Failed,
}

pub struct Config {
    pub port: u16,
    pub token_file: PathBuf,
}

pub enum Command {
    Connect(Config),
    Check,
    CreateBox,
    #[cfg(feature = "model-runtime")]
    RunModel { directory: PathBuf, source: String },
    Disconnect,
}

#[derive(Debug)]
pub struct Snapshot {
    before: Value,
    documents: Value,
    after: Value,
    connect_ms: Option<f64>,
    revision_ms: f64,
    documents_ms: f64,
    final_revision_ms: f64,
}

impl Snapshot {
    pub fn document_id(&self) -> &str {
        self.after["document_id"].as_str().expect("validated revision")
    }

    pub fn revision(&self) -> u64 {
        self.after["revision"].as_u64().expect("validated revision")
    }

    pub fn document_count(&self) -> usize {
        self.documents["documents"].as_array().expect("validated document list").len()
    }

    pub fn stable(&self) -> bool {
        self.before == self.after
    }

    fn cli_result(&self) -> Value {
        json!({
            "revision": self.before,
            "documents": self.documents,
            "connect_ms": self.connect_ms,
            "revision_ms": self.revision_ms,
            "documents_ms": self.documents_ms,
            "final_revision_ms": self.final_revision_ms
        })
    }
}

#[derive(Debug)]
pub enum Outcome {
    Connected(Snapshot),
    Checked(Snapshot),
    BoxCreated(BoxResult),
    #[cfg(feature = "model-runtime")]
    ModelCreated(Value),
    BoxFailed(BoxFailure),
    Disconnected,
    Failed(String),
}

#[derive(Debug)]
pub struct Event {
    pub id: u64,
    pub outcome: Outcome,
}

enum Request {
    Run(u64, Command),
    Stop,
}

/// Nonblocking command submission and polling; no socket or GUI dependency.
pub struct Client {
    commands: SyncSender<Request>,
    events: Receiver<Event>,
    state: State,
    pending: Option<u64>,
    next_id: u64,
    unavailable: bool,
    stop: Arc<AtomicBool>,
}

impl Client {
    pub fn state(&self) -> State {
        self.state
    }

    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn submit(&mut self, command: Command) -> io::Result<u64> {
        if self.unavailable || self.stop.load(Ordering::Acquire) {
            return Err(io::Error::other("Connection worker stopped"));
        }
        if self.pending() {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "Connection command pending"));
        }
        let next = match (&command, self.state) {
            (Command::Connect(_), State::Disconnected | State::Failed) => State::Connecting,
            (Command::Check, State::Connected) => State::Checking,
            (Command::CreateBox, State::Connected) => State::Modeling,
            #[cfg(feature = "model-runtime")]
            (Command::RunModel { .. }, State::Connected) => State::Modeling,
            (Command::Disconnect, State::Connected | State::Failed) => State::Disconnecting,
            _ => return Err(io::Error::other("Command not allowed in current connection state")),
        };
        let id = self.next_id;
        let following = id.checked_add(1).ok_or_else(|| io::Error::other("Request ID exhausted"))?;
        match self.commands.try_send(Request::Run(id, command)) {
            Ok(()) => {
                self.next_id = following;
                self.pending = Some(id);
                self.state = next;
                Ok(id)
            }
            Err(TrySendError::Full(_)) => Err(io::Error::new(io::ErrorKind::WouldBlock, "Connection queue full")),
            Err(TrySendError::Disconnected(_)) => {
                self.unavailable = true;
                self.state = State::Failed;
                Err(io::Error::other("Connection worker stopped"))
            }
        }
    }

    fn accept(&mut self, event: Event) -> Option<Event> {
        if self.pending != Some(event.id) {
            return None;
        }
        self.pending = None;
        self.state = match &event.outcome {
            Outcome::Connected(_) | Outcome::Checked(_) | Outcome::BoxCreated(_) => State::Connected,
            #[cfg(feature = "model-runtime")]
            Outcome::ModelCreated(_) => State::Connected,
            Outcome::Disconnected => State::Disconnected,
            Outcome::Failed(_) | Outcome::BoxFailed(_) => State::Failed,
        };
        Some(event)
    }

    fn worker_stopped(&mut self) -> Option<Event> {
        if self.unavailable {
            return None;
        }
        self.unavailable = true;
        self.state = State::Failed;
        Some(Event {
            id: self.pending.take().unwrap_or(0),
            outcome: Outcome::Failed("Connection worker stopped".into()),
        })
    }

    pub fn poll(&mut self) -> Option<Event> {
        loop {
            match self.events.try_recv() {
                Ok(event) => {
                    if let Some(event) = self.accept(event) {
                        return Some(event);
                    }
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => return self.worker_stopped(),
            }
        }
    }

    /// Blocking wait for CLI and tests only; never call from a GUI frame.
    pub fn wait(&mut self, timeout: Duration) -> io::Result<Event> {
        if !self.pending() {
            return Err(io::Error::other("No pending connection command"));
        }
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.checked_duration_since(Instant::now())
                .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "Connection result timed out"))?;
            match self.events.recv_timeout(remaining) {
                Ok(event) => {
                    if let Some(event) = self.accept(event) {
                        return Ok(event);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "Connection result timed out"));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return self.worker_stopped().ok_or_else(|| io::Error::other("Connection worker stopped"));
                }
            }
        }
    }
}

/// Application-owned worker lifecycle. Shutdown/join belongs outside the GUI event loop.
pub struct Worker {
    commands: SyncSender<Request>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start() -> io::Result<(Client, Self)> {
        let (commands, requests) = mpsc::sync_channel(1);
        let (results, events) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let thread = thread::Builder::new().name("solidcraft-connection".into())
            .spawn(move || run(requests, results, &worker_stop))?;
        let client = Client {
            commands: commands.clone(), events, state: State::Disconnected,
            pending: None, next_id: 1, unavailable: false, stop: Arc::clone(&stop),
        };
        Ok((client, Self { commands, stop, thread: Some(thread) }))
    }

    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::Release);
        // A full queue is safe: the worker checks the stop flag before using it.
        let _ = self.commands.try_send(Request::Stop);
    }

    fn finish(&mut self) -> io::Result<()> {
        self.request_stop();
        if let Some(thread) = self.thread.take() {
            thread.join().map_err(|_| io::Error::other("Connection worker panicked"))?;
        }
        Ok(())
    }

    pub fn shutdown(mut self) -> io::Result<()> {
        self.finish()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

fn running(stop: &AtomicBool) -> io::Result<()> {
    if stop.load(Ordering::Acquire) {
        Err(io::Error::new(io::ErrorKind::Interrupted, "Connection worker stopping"))
    } else {
        Ok(())
    }
}

fn token(path: &Path) -> io::Result<String> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() || metadata.len() > 256 {
        return Err(io::Error::other("Token path must be a regular file of at most 256 bytes"));
    }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Token path is not a regular file"));
    }
    let mut value = String::new();
    file.take(257).read_to_string(&mut value)?;
    if value.len() > 256 {
        return Err(io::Error::other("Token file exceeds 256 bytes"));
    }
    Ok(value.trim().to_owned())
}

fn valid_revision(value: &Value) -> bool {
    value["document_id"].as_str().is_some_and(|id| !id.is_empty())
        && value["revision"].as_u64().is_some()
}

fn snapshot(connection: &mut Connection, stop: &AtomicBool, connect_ms: Option<f64>) -> io::Result<Snapshot> {
    running(stop)?;
    let start = Instant::now();
    let before = connection.revision()?;
    let revision_ms = start.elapsed().as_secs_f64() * 1000.0;
    if !valid_revision(&before) {
        return Err(io::Error::other("Invalid SolidCraft revision response"));
    }
    running(stop)?;
    let start = Instant::now();
    let documents = connection.documents()?;
    let documents_ms = start.elapsed().as_secs_f64() * 1000.0;
    if !documents["documents"].is_array() {
        return Err(io::Error::other("Invalid SolidCraft document list"));
    }
    running(stop)?;
    let start = Instant::now();
    let after = connection.revision()?;
    let final_revision_ms = start.elapsed().as_secs_f64() * 1000.0;
    if !valid_revision(&after) {
        return Err(io::Error::other("Invalid SolidCraft revision response"));
    }
    running(stop)?;
    Ok(Snapshot { before, documents, after, connect_ms, revision_ms, documents_ms, final_revision_ms })
}

fn open(config: Config, stop: &AtomicBool) -> io::Result<(Connection, Snapshot)> {
    running(stop)?;
    if config.port == 0 {
        return Err(io::Error::other("Invalid control port"));
    }
    let value = token(&config.token_file).map_err(|error| io::Error::other(format!("Token file: {error}")))?;
    running(stop)?;
    let start = Instant::now();
    let mut connection = Connection::connect(config.port, value)?;
    let connect_ms = start.elapsed().as_secs_f64() * 1000.0;
    let result = snapshot(&mut connection, stop, Some(connect_ms))?;
    Ok((connection, result))
}

fn run(requests: Receiver<Request>, events: mpsc::Sender<Event>, stop: &AtomicBool) {
    let mut connection = None;
    #[cfg(feature = "model-runtime")]
    let mut model_worker: Option<crate::model_runtime::Worker> = None;
    while running(stop).is_ok() {
        let Ok(Request::Run(id, command)) = requests.recv() else { break };
        if running(stop).is_err() {
            break;
        }
        let outcome = match command {
            Command::Connect(config) => {
                if connection.is_some() {
                    Outcome::Failed("Connection already open".into())
                } else {
                    match open(config, stop) {
                        Ok((client, state)) => {
                            connection = Some(client);
                            Outcome::Connected(state)
                        }
                        Err(error) => Outcome::Failed(format!("Connect: {error}")),
                    }
                }
            }
            Command::Check => match connection.as_mut() {
                Some(client) => match snapshot(client, stop, None) {
                    Ok(state) => Outcome::Checked(state),
                    Err(error) => Outcome::Failed(format!("Check: {error}")),
                },
                None => Outcome::Failed("Connection is not open".into()),
            },
            Command::CreateBox => match connection.as_mut() {
                Some(client) => match client.first_box(|| stop.load(Ordering::Acquire)) {
                    Ok(result) => Outcome::BoxCreated(result),
                    Err(error) => Outcome::BoxFailed(error),
                },
                None => Outcome::Failed("Connection is not open".into()),
            },
            #[cfg(feature = "model-runtime")]
            Command::RunModel { directory, source } => {
                match connection.as_mut() {
                    Some(client) => {
                        if model_worker.is_none() {
                            match crate::model_runtime::Worker::start() {
                                Ok(worker) => model_worker = Some(worker),
                                Err(error) => {
                                    connection.take();
                                    if events.send(Event { id, outcome: Outcome::Failed(error.to_string()) }).is_err() { break; }
                                    continue;
                                }
                            }
                        }
                        match client.run_model(model_worker.as_ref().expect("model worker"), directory, source,
                            || stop.load(Ordering::Acquire)) {
                            Ok(result) => Outcome::ModelCreated(result),
                            Err(error) => Outcome::BoxFailed(error),
                        }
                    }
                    None => Outcome::Failed("Connection is not open".into()),
                }
            }
            Command::Disconnect => {
                connection.take();
                Outcome::Disconnected
            }
        };
        if matches!(&outcome, Outcome::Failed(_) | Outcome::BoxFailed(_)) {
            connection.take();
        }
        if running(stop).is_err() || events.send(Event { id, outcome }).is_err() {
            break;
        }
    }
    // Dropping connection closes the socket on this worker thread.
}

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
        Ok(state.cli_result())
    })();
    let stopped = worker.shutdown();
    result.and_then(|value| {
        stopped?;
        Ok(value)
    })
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
        Ok(result.cli_result(connect_ms))
    })();
    let stopped = worker.shutdown();
    result.and_then(|value| {
        stopped?;
        Ok(value)
    })
}

#[cfg(feature = "model-runtime")]
pub fn model_runs(config: Config, directory: PathBuf, sources: Vec<String>) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let (mut client, worker) = Worker::start()?;
    let result = (|| -> Result<Vec<Value>, Box<dyn std::error::Error>> {
        if !matches!(command_result(&mut client, Command::Connect(config))?, Outcome::Connected(_)) {
            return Err("Unexpected connect result".into());
        }
        let mut results = Vec::new();
        for source in sources {
            client.submit(Command::RunModel { directory: directory.clone(), source })?;
            let value = match client.wait(Duration::from_secs(260))?.outcome {
                Outcome::ModelCreated(value) => value,
                Outcome::BoxFailed(error) => return Err(Box::new(error)),
                Outcome::Failed(error) => return Err(error.into()),
                _ => return Err("Unexpected model result".into()),
            };
            results.push(value);
        }
        if !matches!(command_result(&mut client, Command::Disconnect)?, Outcome::Disconnected) {
            return Err("Unexpected disconnect result".into());
        }
        Ok(results)
    })();
    let stopped = worker.shutdown();
    result.and_then(|value| { stopped?; Ok(value) })
}

#[cfg(test)]
mod tests {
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
        let result = check_once(file.config(port)).unwrap();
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
        assert_eq!(result.dimensions_mm, [20.0, 30.0, 40.0]);
        assert_eq!(result.volume_mm3, 24000.0);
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
        assert_eq!(error.disposition, crate::solidcraft::Disposition::Refused);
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
        let result = box_once(file.config(port)).unwrap();
        assert_eq!(result["document_id"], "new-tab");
        assert_eq!(result["measurement"]["bodies"][0]["volume_mm3"], 24000);
        for key in ["connect_ms", "new_ms", "blank_ms", "box_ms", "measure_ms", "total_ms"] {
            assert!(result[key].is_number());
        }
        host.join().unwrap();
    }

}
