//! One-shot cancellation of a specific trusted host request.
use super::{Connection, ExchangeFailure, TIMEOUT, invalid};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::io;
use std::time::{Duration, Instant};

/// Backend acknowledgement, not evidence of rollback or staging cleanup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CancellationOutcome {
    Removed,
    Stopped,
    Already,
}

/// Opaque, consuming side-channel handle for one request.
/// Deliberately neither Clone nor Debug: it contains the connection credential.
pub struct CancelRequest {
    port: u16,
    token: String,
    owner: String,
    request_id: u64,
}

impl CancelRequest {
    /// Cancel only the recorded request. Every failure leaves its outcome uncertain.
    pub fn cancel(self) -> io::Result<CancellationOutcome> {
        let deadline = Instant::now() + TIMEOUT;
        let uncertain = || invalid("Cancellation outcome uncertain");
        let mut connection = Connection::connect_with_timeout(self.port, self.token, TIMEOUT)
            .map_err(|_| uncertain())?;
        let remaining = deadline.checked_duration_since(Instant::now())
            .filter(|value| !value.is_zero()).ok_or_else(uncertain)?;
        let result = connection.exchange("control.cancel", json!({"owner": self.owner}), remaining)
            .map_err(|_| uncertain())?;
        acknowledgement(&result, self.request_id).ok_or_else(uncertain)
    }
}

fn acknowledgement(value: &Value, id: u64) -> Option<CancellationOutcome> {
    if value["cancelled"].as_u64() != Some(id) || value["method"] != "engine.execute" {
        return None;
    }
    match value["outcome"].as_str()? {
        "removed" => Some(CancellationOutcome::Removed),
        "stopped" => Some(CancellationOutcome::Stopped),
        "already" => Some(CancellationOutcome::Already),
        _ => None,
    }
}

impl Connection {
    /// Dispatch one admitted scoped command and register its cancellation handle.
    /// The trusted registration callback must not block. A racing early cancellation
    /// can be uncertain; neither the command nor cancellation is retried.
    pub fn execute_scoped_cancellable(
        &mut self, command: &str, params: Value, document: &str, timeout: Duration,
        register: impl FnOnce(CancelRequest),
    ) -> Result<Value, ExchangeFailure> {
        let deadline = Instant::now().checked_add(timeout)
            .ok_or_else(|| ExchangeFailure::before(invalid("Invalid command timeout")))?;
        let request = self.scoped_parameters(command, params, document)?;
        if self.stream.is_none() || self.next_id == u64::MAX || timeout.is_zero() {
            return Err(ExchangeFailure::before(invalid("Command not dispatchable")));
        }
        let mut random = [0_u8; 16];
        getrandom::fill(&mut random)
            .map_err(|_| ExchangeFailure::before(invalid("Request correlation unavailable")))?;
        let mut owner = String::with_capacity(32);
        for byte in random {
            write!(&mut owner, "{byte:02x}").expect("String formatting");
        }
        register(CancelRequest {
            port: self.port, token: self.token.clone(), owner: owner.clone(),
            request_id: self.next_id,
        });
        let remaining = deadline.checked_duration_since(Instant::now())
            .filter(|value| !value.is_zero())
            .ok_or_else(|| ExchangeFailure::before(invalid("Command deadline expired before dispatch")))?;
        self.exchange_with_owner("engine.execute", request, remaining, Some(&owner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::sync::mpsc;
    use std::thread;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn read(stream: &mut BufReader<TcpStream>) -> Value {
        let mut line = String::new();
        stream.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn reply(stream: &mut BufReader<TcpStream>, value: Value) {
        writeln!(stream.get_mut(), "{value}").unwrap();
    }

    #[test]
    fn exact_owner_on_separate_connection() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (ready, wait) = mpsc::channel();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut original = BufReader::new(socket);
            let hello = read(&mut original);
            assert_eq!(hello["id"], 1);
            reply(&mut original, json!({"id":1,"ok":true,"result":{}}));
            let command = read(&mut original);
            let owner = command["owner"].as_str().unwrap();
            assert_eq!(owner.len(), 32);
            assert!(owner.bytes().all(|byte| byte.is_ascii_hexdigit()));
            assert_eq!(command, json!({
                "id":2,"method":"engine.execute","owner":owner,
                "params":{"command":"solid.box","params":{},"document":"stage",
                    "allow_paths":[],"design_folders":[],"allow_open_design":false}
            }));
            ready.send(()).unwrap();
            let (side, _) = listener.accept().unwrap();
            side.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut side = BufReader::new(side);
            assert_eq!(read(&mut side), json!({
                "id":1,"token":TOKEN,"method":"control.cancel","params":{"owner":owner}
            }));
            reply(&mut side, json!({"id":1,"ok":true,"result":{
                "cancelled":2,"method":"engine.execute","outcome":"removed","note":"not returned"
            }}));
            reply(&mut original, json!({"id":2,"ok":false,"error":"cancelled"}));
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        client.request("fixture.read", json!({})).unwrap();
        let (send, receive) = mpsc::channel::<CancelRequest>();
        let cancelling = thread::spawn(move || {
            let handle = receive.recv_timeout(TIMEOUT).unwrap();
            wait.recv_timeout(TIMEOUT).unwrap();
            assert_eq!(handle.cancel().unwrap(), CancellationOutcome::Removed);
        });
        assert!(client.execute_scoped_cancellable("solid.box", json!({}), "stage",
            TIMEOUT, |handle| send.send(handle).unwrap()).is_err());
        cancelling.join().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn only_matching_acknowledgements_are_accepted() {
        for (text, expected) in [
            ("removed", CancellationOutcome::Removed),
            ("stopped", CancellationOutcome::Stopped),
            ("already", CancellationOutcome::Already),
        ] {
            assert_eq!(acknowledgement(&json!({"cancelled":3,"method":"engine.execute","outcome":text}), 3),
                Some(expected));
        }
        for value in [
            json!({"cancelled":null}), json!({}),
            json!({"cancelled":4,"method":"engine.execute","outcome":"removed"}),
            json!({"cancelled":"3","method":"engine.execute","outcome":"removed"}),
            json!({"cancelled":3,"method":"file.save","outcome":"removed"}),
            json!({"cancelled":3,"method":"engine.execute","outcome":"finished"}),
            json!({"cancelled":3,"method":"engine.execute"}),
        ] {
            assert_eq!(acknowledgement(&value, 3), None);
        }
    }

    #[test]
    fn side_channel_failure_is_uncertain_without_retry() {
        // These are actual exchanges, not only tests of the reply classifier.
        for response in [
            Some(json!({"id":1,"ok":true,"result":{"cancelled":null}})),
            Some(json!({"id":1,"ok":true,"result":{"cancelled":99,"method":"engine.execute","outcome":"removed"}})),
            Some(json!({"id":1,"ok":true,"result":{"cancelled":2,"method":"file.save","outcome":"removed"}})),
            Some(json!({"id":1,"ok":false,"cancellable":false,"error":"not cancellable"})),
            Some(json!({"id":2,"ok":true,"result":{"cancelled":2,"method":"engine.execute","outcome":"removed"}})),
            Some(json!("malformed envelope")),
            None,
        ] {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(TIMEOUT)).unwrap();
                let mut stream = BufReader::new(socket);
                assert_eq!(read(&mut stream), json!({
                    "id":1,"token":TOKEN,"method":"control.cancel","params":{"owner":"owned-request"}
                }));
                if let Some(response) = response {
                    reply(&mut stream, response);
                    let mut line = String::new();
                    assert_eq!(stream.read_line(&mut line).unwrap(), 0, "unexpected retry");
                }
            });
            let handle = CancelRequest {
                port, token: TOKEN.into(), owner: "owned-request".into(), request_id: 2,
            };
            assert_eq!(handle.cancel().unwrap_err().to_string(), "Cancellation outcome uncertain");
            server.join().unwrap();
        }
    }

    #[test]
    fn side_channel_timeout_is_uncertain() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut stream = BufReader::new(socket);
            assert_eq!(read(&mut stream)["params"], json!({"owner":"owned-request"}));
            // The server deliberately gives no cancellation acknowledgement.
            thread::sleep(TIMEOUT + Duration::from_millis(100));
        });
        let handle = CancelRequest {
            port, token: TOKEN.into(), owner: "owned-request".into(), request_id: 2,
        };
        let started = Instant::now();
        assert_eq!(handle.cancel().unwrap_err().to_string(), "Cancellation outcome uncertain");
        assert!(started.elapsed() < TIMEOUT + Duration::from_secs(2));
        server.join().unwrap();
    }

    #[test]
    fn invalid_scope_never_registers_and_fresh_owners_are_used() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut stream = BufReader::new(socket);
            let first = read(&mut stream);
            assert_eq!(first["id"], 1);
            reply(&mut stream, json!({"id":1,"ok":true,"result":{}}));
            let second = read(&mut stream);
            assert_eq!(second["id"], 2);
            assert_ne!(first["owner"], second["owner"]);
            reply(&mut stream, json!({"id":2,"ok":true,"result":{}}));
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        assert!(client.execute_scoped_cancellable("solid.box", json!({"owner":"guest"}), "stage",
            TIMEOUT, |_| panic!("invalid scope registered")).is_err());
        for _ in 0..2 {
            client.execute_scoped_cancellable("solid.box", json!({}), "stage", TIMEOUT, |_| {}).unwrap();
        }
        server.join().unwrap();
    }
}
