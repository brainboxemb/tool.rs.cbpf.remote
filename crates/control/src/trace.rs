//! Bounded exchange metadata. Never store request or response data.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const LIMIT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExchangeStatus { Success, NotSent, PossiblySent, Refused }

impl ExchangeStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Success => "Success",
            Self::NotSent => "Not sent",
            Self::PossiblySent => "Outcome uncertain",
            Self::Refused => "Refused",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Exchange {
    pub action_id: u64,
    pub request_id: u64,
    pub operation: &'static str,
    pub status: ExchangeStatus,
    pub elapsed: Duration,
}

#[derive(Clone, Debug, Default)]
pub struct TraceSnapshot {
    pub rows: Vec<Exchange>,
    pub omitted: usize,
}

#[derive(Default)]
struct Buffer {
    rows: VecDeque<Exchange>,
    omitted: usize,
}

#[derive(Clone, Default)]
pub struct Trace(Arc<Mutex<Buffer>>);

impl Trace {
    pub(crate) fn record(&self, row: Exchange) {
        let Ok(mut buffer) = self.0.lock() else { return };
        if buffer.rows.len() == LIMIT {
            buffer.rows.pop_front();
            buffer.omitted = buffer.omitted.saturating_add(1);
        }
        buffer.rows.push_back(row);
    }

    /// The UI never waits for the connection thread.
    pub fn snapshot(&self) -> Option<TraceSnapshot> {
        let buffer = self.0.try_lock().ok()?;
        Some(TraceSnapshot { rows: buffer.rows.iter().cloned().collect(), omitted: buffer.omitted })
    }

    pub fn clear(&self) -> bool {
        let Ok(mut buffer) = self.0.try_lock() else { return false };
        *buffer = Buffer::default();
        true
    }
}

/// Only fixed, known operation names enter the trace, never arbitrary strings.
pub(crate) fn operation(method: &str, command: Option<&str>) -> &'static str {
    match (method, command) {
        ("document.revision", _) => "document.revision",
        ("engine.execute", Some("document.list")) => "document.list",
        ("engine.execute", Some("document.revision")) => "document.revision",
        ("engine.execute", Some("parameters.list")) => "parameters.list",
        ("engine.execute", Some("parameters.change")) => "parameters.change",
        ("engine.execute", Some("file.new")) => "file.new",
        ("engine.execute", Some("inspect.measure")) => "inspect.measure",
        ("engine.execute", Some("solid.box")) => "solid.box",
        ("engine.execute", Some("solid.sphere")) => "solid.sphere",
        ("engine.execute", Some("solid.cylinder")) => "solid.cylinder",
        ("engine.execute", Some("document.activate")) => "document.activate",
        ("engine.execute", _) => "engine.execute (other)",
        _ => "Other method",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_clearable() {
        let trace = Trace::default();
        for id in 1..=300 {
            trace.record(Exchange { action_id: 1, request_id: id, operation: "solid.box",
                status: ExchangeStatus::Success, elapsed: Duration::ZERO });
        }
        let snapshot = trace.snapshot().unwrap();
        assert_eq!(snapshot.rows.len(), LIMIT);
        assert_eq!(snapshot.omitted, 44);
        assert_eq!(snapshot.rows[0].request_id, 45);
        assert!(trace.clear());
        assert!(trace.snapshot().unwrap().rows.is_empty());
    }
    #[test]
    fn arbitrary_names_are_not_logged() {
        assert_eq!(operation("secret", Some("token")), "Other method");
        assert_eq!(operation("engine.execute", Some("token")), "engine.execute (other)");
        assert_eq!(operation("engine.execute", Some("solid.box")), "solid.box");
    }
}
