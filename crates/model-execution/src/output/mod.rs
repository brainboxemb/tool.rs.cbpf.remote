//! Concurrent bounded capture of each child output stream.

use std::io::{self, Read};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::thread::{self, JoinHandle};

pub(crate) const OUTPUT_LIMIT: usize = 4096;

pub(crate) struct Capture {
    pub(crate) bytes: Vec<u8>,
    pub(crate) overflow: bool,
}

pub(crate) fn bounded_text(mut text: String) -> String {
    if text.len() > OUTPUT_LIMIT {
        let mut end = OUTPUT_LIMIT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

pub(crate) fn capture(mut pipe: impl Read, stop: &AtomicBool) -> io::Result<Capture> {
    let mut bytes = Vec::with_capacity(OUTPUT_LIMIT);
    let mut buffer = [0; 1024];
    loop {
        let count = match pipe.read(&mut buffer) {
            Ok(0) => {
                return Ok(Capture {
                    bytes,
                    overflow: false,
                });
            }
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                stop.store(true, Ordering::Release);
                return Err(error);
            }
        };
        let room = OUTPUT_LIMIT - bytes.len();
        bytes.extend_from_slice(&buffer[..count.min(room)]);
        if count > room {
            stop.store(true, Ordering::Release);
            return Ok(Capture {
                bytes,
                overflow: true,
            });
        }
    }
}

pub(crate) type Reader = JoinHandle<io::Result<Capture>>;

pub(crate) fn reader(pipe: impl Read + Send + 'static, stop: Arc<AtomicBool>) -> io::Result<Reader> {
    thread::Builder::new().spawn(move || capture(pipe, &stop))
}

pub(crate) fn join_reader(reader: Reader) -> io::Result<Capture> {
    reader
        .join()
        .map_err(|_| io::Error::other("output reader panicked"))?
}

