//! Independent SolidCraft connection and command service.

mod discovery;
pub use discovery::discover;

use cbpf_remote_control::{Connection, Trace, TraceAction};
pub use crate::verification::box_fixture::{BoxFailure, BoxResult};
use crate::verification::box_fixture::first_box;
use crate::model_run::{self, ModelInput, ModelResult};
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
    RunModel(ModelInput),
    ApplyParameters(ModelInput, crate::parameters::EditRequest),
    Disconnect,
}

#[derive(Debug)]
pub struct Snapshot {
    pub(crate) before: Value,
    pub(crate) documents: Value,
    after: Value,
    pub(crate) connect_ms: Option<f64>,
    pub(crate) revision_ms: f64,
    pub(crate) documents_ms: f64,
    pub(crate) final_revision_ms: f64,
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


}

#[derive(Debug)]
pub enum Outcome {
    Connected(Snapshot),
    Checked(Snapshot),
    BoxCreated(BoxResult),
    BoxFailed(BoxFailure),
    ModelExecuted(ModelResult),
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
    trace: Trace,
    stop: Arc<AtomicBool>,
}

impl Client {
    pub fn state(&self) -> State {
        self.state
    }

    pub fn trace(&self) -> &Trace { &self.trace }

    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn pending_id(&self) -> Option<u64> { self.pending }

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
            (Command::CreateBox | Command::RunModel(_) | Command::ApplyParameters(_, _), State::Connected) => State::Modeling,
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
            Outcome::ModelExecuted(result) if result.parameters.is_err() => State::Failed,
            Outcome::Connected(_) | Outcome::Checked(_) | Outcome::BoxCreated(_) | Outcome::ModelExecuted(_) => State::Connected,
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
        let trace = Trace::default();
        let worker_trace = trace.clone();
        let thread = thread::Builder::new().name("solidcraft-connection".into())
            .spawn(move || run(requests, results, &worker_stop, &worker_trace))?;
        let client = Client {
            commands: commands.clone(), events, state: State::Disconnected,
            pending: None, next_id: 1, unavailable: false, trace, stop: Arc::clone(&stop),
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
    let before = connection.request("document.revision", json!({})).map_err(|error| error.error)?;
    let revision_ms = start.elapsed().as_secs_f64() * 1000.0;
    if !valid_revision(&before) {
        return Err(io::Error::other("Invalid SolidCraft revision response"));
    }
    running(stop)?;
    let start = Instant::now();
    let documents = connection.request("engine.execute", json!({"command": "document.list", "params": {}})).map_err(|error| error.error)?;
    let documents_ms = start.elapsed().as_secs_f64() * 1000.0;
    if !documents["documents"].is_array() {
        return Err(io::Error::other("Invalid SolidCraft document list"));
    }
    running(stop)?;
    let start = Instant::now();
    let after = connection.request("document.revision", json!({})).map_err(|error| error.error)?;
    let final_revision_ms = start.elapsed().as_secs_f64() * 1000.0;
    if !valid_revision(&after) {
        return Err(io::Error::other("Invalid SolidCraft revision response"));
    }
    running(stop)?;
    Ok(Snapshot { before, documents, after, connect_ms, revision_ms, documents_ms, final_revision_ms })
}

fn open(config: Config, stop: &AtomicBool, trace: &Trace, id: u64) -> io::Result<(Connection, Snapshot)> {
    running(stop)?;
    if config.port == 0 {
        return Err(io::Error::other("Invalid control port"));
    }
    let value = token(&config.token_file).map_err(|error| io::Error::other(format!("Token file: {error}")))?;
    running(stop)?;
    let start = Instant::now();
    let mut connection = Connection::connect(config.port, value)?;
    let connect_ms = start.elapsed().as_secs_f64() * 1000.0;
    connection.set_named_trace(trace.clone(), id, TraceAction::Connect);
    let result = snapshot(&mut connection, stop, Some(connect_ms))?;
    Ok((connection, result))
}

fn run(requests: Receiver<Request>, events: mpsc::Sender<Event>, stop: &AtomicBool, trace: &Trace) {
    let mut connection: Option<Connection> = None;
    while running(stop).is_ok() {
        let Ok(Request::Run(id, command)) = requests.recv() else { break };
        if running(stop).is_err() {
            break;
        }
        let action = match &command {
            Command::Connect(_) => TraceAction::Connect,
            Command::Check => TraceAction::Check,
            Command::CreateBox => TraceAction::CreateBox,
            Command::RunModel(_) => TraceAction::Run,
            Command::ApplyParameters(_, _) => TraceAction::Apply,
            Command::Disconnect => TraceAction::Disconnect,
        };
        if let Some(client) = connection.as_mut() { client.set_named_trace(trace.clone(), id, action); }
        let outcome = match command {
            Command::Connect(config) => {
                if connection.is_some() {
                    Outcome::Failed("Connection already open".into())
                } else {
                    match open(config, stop, trace, id) {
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
                Some(client) => match first_box(client, || stop.load(Ordering::Acquire)) {
                    Ok(result) => Outcome::BoxCreated(result),
                    Err(error) => Outcome::BoxFailed(error),
                },
                None => Outcome::Failed("Connection is not open".into()),
            },
            Command::RunModel(input) => match connection.as_mut() {
                Some(client) => match model_run::execute(client, input, stop) {
                    Ok(result) => Outcome::ModelExecuted(result),
                    Err(error) => Outcome::Failed(error),
                },
                None => Outcome::Failed("Connection is not open".into()),
            },
            Command::ApplyParameters(input, edit) => match connection.as_mut() {
                Some(client) => match model_run::apply_parameters(client, input, edit, stop) {
                    Ok(result) => Outcome::ModelExecuted(result),
                    Err(error) => Outcome::Failed(error),
                },
                None => Outcome::Failed("Connection is not open".into()),
            },
            Command::Disconnect => {
                connection.take();
                Outcome::Disconnected
            }
        };
        if matches!(&outcome, Outcome::Failed(_) | Outcome::BoxFailed(_))
            || matches!(&outcome, Outcome::ModelExecuted(result) if result.parameters.is_err()) {
            connection.take();
        }
        if running(stop).is_err() || events.send(Event { id, outcome }).is_err() {
            break;
        }
    }
    // Dropping connection closes the socket on this worker thread.
}

#[cfg(test)]
mod tests;
