//! SolidCraft control protocol: TCP, authentication, request/reply framing and deadlines.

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
        self.error.fmt(f)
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
    token: String,
    authenticated: bool,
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
            token,
            authenticated: false,
            next_id: 1,
            timeout,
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

    fn exchange(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, ExchangeFailure> {
        // A failed exchange closes the socket. Never resend a request automatically.
        let mut stream = self.stream.take().ok_or_else(|| ExchangeFailure::before(invalid("Connection closed")))?;
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or_else(|| ExchangeFailure::before(invalid("Request ID exhausted")))?;
        let mut request = json!({"id": id, "method": method, "params": params});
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
        assert!(matches!(error.error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock));
        assert!(client.request("fixture.read", json!({})).is_err());
        worker.join().unwrap();
    }
    #[test]
    fn diagnostic_redaction_removes_controls_before_matching_secret() {
        let mixed = format!("{}\n{}", &TOKEN[..16], TOKEN[16..].to_uppercase());
        assert_eq!(safe_text(&mixed, TOKEN), "[redacted]");
    }

}
