//! SolidCraft control protocol: TCP, authentication, request/reply framing and deadlines.

mod trace;
mod cancellation;
pub use cancellation::{CancelRequest, CancellationOutcome};
pub use trace::{Exchange, ExchangeStatus, Trace, TraceAction, TraceSnapshot};

use serde_json::{Value, json};
use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(2);
const MAX_REPLY: usize = 1024 * 1024;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[derive(Debug)]
pub struct ExchangeFailure {
    pub error: io::Error,
    pub state: RequestState,
}

/// What is known about delivery when an exchange fails.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestState {
    NotSent,
    PossiblySent,
    Refused,
}

impl fmt::Display for ExchangeFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.error, f)
    }
}

impl std::error::Error for ExchangeFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl ExchangeFailure {
    fn before(error: io::Error) -> Self {
        Self { error, state: RequestState::NotSent }
    }
    fn after(error: io::Error) -> Self {
        Self { error, state: RequestState::PossiblySent }
    }
    fn refusal(error: io::Error) -> Self {
        Self { error, state: RequestState::Refused }
    }
}

fn safe_text(text: &str, token: &str) -> String {
    // ASCII hexadecimal tokens are compared case-insensitively without
    // changing the byte offsets of non-ASCII text.
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let lower = text.to_ascii_lowercase();
    let secret = token.to_ascii_lowercase();
    let mut result = String::new();
    let mut from = 0;
    for (offset, _) in lower.match_indices(&secret) {
        result.push_str(&text[from..offset]);
        result.push_str("[redacted]");
        from = offset + secret.len();
    }
    result.push_str(&text[from..]);
    result.chars().take(240).collect()
}

pub struct Connection {
    stream: Option<BufReader<TcpStream>>,
    port: u16,
    token: String,
    authenticated: bool,
    next_id: u64,
    timeout: Duration,
    trace: Option<(Trace, u64, TraceAction)>,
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
            port,
            token,
            authenticated: false,
            next_id: 1,
            timeout,
            trace: None,
        })
    }

    /// Send one protocol method with the connection's read deadline.
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, ExchangeFailure> {
        self.exchange(method, params, self.timeout)
    }

    /// Send a named engine command once, optionally targeting a document.
    pub fn execute_request(&mut self, command: &str, params: Value, document: Option<&str>,
                       timeout: Duration) -> Result<Value, ExchangeFailure> {
        let mut request = json!({"command": command, "params": params});
        if let Some(id) = document {
            request["document"] = json!(id);
        }
        self.exchange("engine.execute", request, timeout)
    }

    /// Send an admitted CAD command to the host-owned document with no folder grants.
    ///
    /// The backend includes its own recovery directory. This transport mechanism
    /// does not authorize command effects or establish document ownership.
    pub fn execute_scoped_request(&mut self, command: &str, params: Value, document: &str,
                                  timeout: Duration) -> Result<Value, ExchangeFailure> {
        let request = self.scoped_parameters(command, params, document)?;
        self.exchange("engine.execute", request, timeout)
    }

    fn scoped_parameters(&self, command: &str, params: Value, document: &str) -> Result<Value, ExchangeFailure> {
        if !self.is_safe_identifier(document) {
            return Err(ExchangeFailure::before(invalid("Invalid scoped document identity")));
        }
        let args = params.as_object()
            .ok_or_else(|| ExchangeFailure::before(invalid("Scoped CAD arguments must be an object")))?;
        if ["document", "document_id", "allow_paths", "design_folders", "allow_open_design", "owner"]
            .iter().any(|key| args.contains_key(*key)) {
            return Err(ExchangeFailure::before(invalid("Scoped CAD arguments contain an authority field")));
        }
        Ok(json!({
            "command": command, "params": params, "document": document,
            "allow_paths": [], "design_folders": [], "allow_open_design": false
        }))
    }

    /// Close the connection without sending another request.
    pub fn close(&mut self) {
        self.stream.take();
    }

    pub fn read_timeout(&self) -> Duration {
        self.timeout
    }

    /// Check that a received identifier is safe to use and display.
    pub fn is_safe_identifier(&self, id: &str) -> bool {
        !id.is_empty() && id.len() <= 240 && !id.chars().any(char::is_control)
            && !id.to_ascii_lowercase().contains(&self.token.to_ascii_lowercase())
    }

    /// Associate subsequent exchanges with the current application action.
    pub fn set_trace(&mut self, trace: Trace, action_id: u64) {
        self.set_named_trace(trace, action_id, TraceAction::Action);
    }

    pub fn set_named_trace(&mut self, trace: Trace, action_id: u64, action: TraceAction) {
        self.trace = Some((trace, action_id, action));
    }

    fn exchange(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, ExchangeFailure> {
        self.exchange_with_owner(method, params, timeout, None)
    }

    fn exchange_with_owner(&mut self, method: &str, params: Value, timeout: Duration, owner: Option<&str>) -> Result<Value, ExchangeFailure> {
        let operation = trace::operation(method, params.get("command").and_then(Value::as_str), &self.token);
        let id = self.next_id;
        let started = Instant::now();
        let result = self.exchange_inner(method, params, timeout, owner);
        if let Some((trace, action_id, action)) = &self.trace {
            let status = match &result {
                Ok(_) => ExchangeStatus::Success,
                Err(error) => match error.state {
                    RequestState::NotSent => ExchangeStatus::NotSent,
                    RequestState::PossiblySent => ExchangeStatus::PossiblySent,
                    RequestState::Refused => ExchangeStatus::Refused,
                },
            };
            trace.record(Exchange { action_id: *action_id, action: *action, request_id: id, operation, status, elapsed: started.elapsed() });
        }
        result
    }

    fn exchange_inner(&mut self, method: &str, params: Value, timeout: Duration, owner: Option<&str>) -> Result<Value, ExchangeFailure> {
        // A failed exchange closes the socket. Never resend a request automatically.
        let mut stream = self.stream.take().ok_or_else(|| ExchangeFailure::before(invalid("Connection closed")))?;
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or_else(|| ExchangeFailure::before(invalid("Request ID exhausted")))?;
        let mut request = json!({"id": id, "method": method, "params": params});
        if let Some(owner) = owner { request["owner"] = json!(owner); }
        if !self.authenticated {
            request["token"] = json!(self.token);
        }
        let deadline = Instant::now() + timeout;
        stream.get_ref().set_write_timeout(Some(timeout)).map_err(ExchangeFailure::before)?;
        let mut line = serde_json::to_vec(&request).map_err(|_| ExchangeFailure::before(invalid("Invalid request")))?;
        line.push(b'\n');
        stream.get_mut().write_all(&line).map_err(ExchangeFailure::after)?;

        let mut reply = Vec::new();
        loop {
            let remaining = deadline.checked_duration_since(Instant::now())
                .filter(|duration| !duration.is_zero())
                .ok_or_else(|| ExchangeFailure::after(io::Error::new(io::ErrorKind::TimedOut, "Control reply timed out")))?;
            stream.get_ref().set_read_timeout(Some(remaining)).map_err(ExchangeFailure::after)?;
            let buffer = stream.fill_buf().map_err(ExchangeFailure::after)?;
            if buffer.is_empty() {
                return Err(ExchangeFailure::after(invalid("Control connection ended before reply")));
            }
            let end = buffer.iter().position(|byte| *byte == b'\n');
            let count = end.map_or(buffer.len(), |index| index + 1);
            if reply.len() + count > MAX_REPLY {
                return Err(ExchangeFailure::after(invalid("Control reply exceeds 1 MiB")));
            }
            reply.extend_from_slice(&buffer[..count]);
            stream.consume(count);
            if end.is_some() {
                break;
            }
        }
        let response: Value = serde_json::from_slice(&reply)
            .map_err(|_| ExchangeFailure::after(invalid("Malformed control reply")))?;
        // Authentication refusal can omit the request ID.
        if !self.authenticated && response["ok"] == false && response["error"].as_str()
            .is_some_and(|error| error.starts_with("unauthorized")) {
            return Err(ExchangeFailure::refusal(io::Error::new(io::ErrorKind::PermissionDenied, "Control authentication refused")));
        }
        if response["id"].as_u64() != Some(id) {
            return Err(ExchangeFailure::after(invalid("Unexpected control reply ID")));
        }
        // A server-side wait timeout can leave the dispatched request running.
        // Do not turn a potentially late mutation into a definitive refusal.
        if response["running"] == true {
            return Err(ExchangeFailure::after(io::Error::new(io::ErrorKind::TimedOut,
                "SolidCraft request still running; delivery outcome uncertain")));
        }
        if response["ok"] == false {
            let reason = if self.authenticated {
                let text = response["error"].as_str().unwrap_or("No error reason supplied");
                format!("SolidCraft refused the request: {}", safe_text(text, &self.token))
            } else {
                "SolidCraft refused the request".into()
            };
            return Err(ExchangeFailure::refusal(invalid(&reason)));
        }
        if response["ok"] != true {
            return Err(ExchangeFailure::after(invalid("Invalid control reply status")));
        }
        let result = response.get("result").cloned().ok_or_else(|| ExchangeFailure::after(invalid("Missing control result")))?;
        self.authenticated = true;
        self.stream = Some(stream);
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
