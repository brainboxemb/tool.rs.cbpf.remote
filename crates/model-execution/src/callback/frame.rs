//! Bounded UTF-8 JSON-line framing for the trusted callback fixture.

use crate::error::{FailureKind, Stream};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};

pub(super) const FRAME_LIMIT: usize = 4096;
pub(super) const MAX_CALLS: u64 = 8;
const TOTAL_LIMIT: usize = FRAME_LIMIT * (MAX_CALLS as usize + 1);

pub(super) type Fault = (FailureKind, String);
pub(super) type Message = Result<Option<Value>, Fault>;

pub(super) fn protocol(message: impl Into<String>) -> Fault {
    (FailureKind::Protocol, message.into())
}

pub(super) fn read_frames(
    pipe: impl Read + Send + 'static,
) -> std::io::Result<(Receiver<Message>, JoinHandle<()>)> {
    let (sender, receiver) = mpsc::channel();
    let worker = thread::Builder::new().spawn(move || {
        let mut pipe = BufReader::new(pipe);
        let mut total = 0;
        loop {
            let mut line = Vec::new();
            let message = match (&mut pipe).take((FRAME_LIMIT + 1) as u64).read_until(b'\n', &mut line) {
                Ok(0) => Ok(None),
                Ok(count) if count > FRAME_LIMIT || total + count > TOTAL_LIMIT =>
                    Err((FailureKind::OutputLimit(Stream::Stdout), "callback frame output limit".into())),
                Ok(count) => {
                    total += count;
                    if line.last() != Some(&b'\n') {
                        Err(protocol("unterminated callback frame"))
                    } else {
                        serde_json::from_slice::<Value>(&line)
                            .map(Some)
                            .map_err(|error| protocol(error.to_string()))
                    }
                }
                Err(error) => Err((FailureKind::Io, error.to_string())),
            };
            let finished = !matches!(&message, Ok(Some(_)));
            if sender.send(message).is_err() || finished {
                break;
            }
        }
    })?;
    Ok((receiver, worker))
}

pub(super) fn write_frame(pipe: &mut impl Write, response: &Value) -> Result<(), Fault> {
    let mut line = serde_json::to_vec(response).map_err(|error| protocol(error.to_string()))?;
    line.push(b'\n');
    if line.len() > FRAME_LIMIT {
        return Err(protocol("callback response exceeds frame limit"));
    }
    pipe.write_all(&line).and_then(|_| pipe.flush())
        .map_err(|error| (FailureKind::Io, error.to_string()))
}
