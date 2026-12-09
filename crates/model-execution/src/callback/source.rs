//! Initial worker input is separate from the bounded callback reply frames.

use std::io::{self, Read, Write};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};

pub(super) const FIXTURE_LIMIT: usize = 1024 * 1024;

pub(super) fn validate(source: &str) -> io::Result<()> {
    if source.is_empty() || source.len() > FIXTURE_LIMIT || source.contains('\0') {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid initial worker source"));
    }
    Ok(())
}

/// Read exactly one bounded UTF-8 source frame before entering the interpreter.
pub fn read_worker_source(mut input: impl Read) -> io::Result<String> {
    let mut header = [0; 4];
    input.read_exact(&mut header)?;
    let len = u32::from_be_bytes(header) as usize;
    if len == 0 || len > FIXTURE_LIMIT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid worker source frame length"));
    }
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes)?;
    let source = String::from_utf8(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    validate(&source)?;
    Ok(source)
}

// The writer owns stdin until the frame is complete. The supervisor must
// kill/reap the direct child before joining a potentially blocked writer.
pub(super) fn start_writer<W: Write + Send + 'static>(
    mut pipe: W, source: String,
) -> io::Result<(Receiver<io::Result<W>>, JoinHandle<()>)> {
    validate(&source)?;
    let (sender, receiver) = mpsc::sync_channel(1);
    let worker = thread::Builder::new().spawn(move || {
        let result = pipe.write_all(&(source.len() as u32).to_be_bytes())
            .and_then(|_| pipe.write_all(source.as_bytes()))
            .and_then(|_| pipe.flush())
            .map(|_| pipe);
        let _ = sender.send(result);
    })?;
    Ok((receiver, worker))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn exact_utf8_and_callback_boundary() {
        let source = "# België 🧰\n".repeat(4096);
        let (receiver, writer) = start_writer(Vec::new(), source.clone()).unwrap();
        let mut bytes = receiver.recv().unwrap().unwrap();
        writer.join().unwrap();
        bytes.extend_from_slice(b"callback\n");
        let mut input = Cursor::new(bytes);
        assert_eq!(read_worker_source(&mut input).unwrap(), source);
        let mut remaining = String::new();
        input.read_to_string(&mut remaining).unwrap();
        assert_eq!(remaining, "callback\n");
    }

    #[test]
    fn rejects_invalid_and_truncated_frames() {
        for bytes in [
            vec![0, 0],
            0_u32.to_be_bytes().to_vec(),
            ((FIXTURE_LIMIT + 1) as u32).to_be_bytes().to_vec(),
            [3_u32.to_be_bytes().as_slice(), b"ab"].concat(),
            [1_u32.to_be_bytes().as_slice(), &[0xff]].concat(),
            [1_u32.to_be_bytes().as_slice(), &[0]].concat(),
        ] {
            assert!(read_worker_source(Cursor::new(bytes)).is_err());
        }
        assert!(validate(&"x".repeat(FIXTURE_LIMIT)).is_ok());
        assert!(validate(&"x".repeat(FIXTURE_LIMIT + 1)).is_err());
        assert!(validate("").is_err());
        assert!(validate("x\0").is_err());
    }
}
