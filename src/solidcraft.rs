//! Read-only connection to the SolidCraft desktop control channel.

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
        // A failed exchange closes the socket. Never resend a request automatically.
        let mut stream = self.stream.take().ok_or_else(|| invalid("Connection closed"))?;
        let id = self.next_id;
        self.next_id += 1;
        let mut request = json!({"id": id, "method": method, "params": params});
        if let Some(token) = self.token.take() {
            request["token"] = json!(token);
        }
        let deadline = Instant::now() + self.timeout;
        stream.get_ref().set_write_timeout(Some(self.timeout))?;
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
}
