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

/// Trusted application action labels, independent of the CAD operation names.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum TraceAction { #[default] Action, Connect, Check, Run, Apply, CreateBox, Disconnect }

impl TraceAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Action => "Action",
            Self::Connect => "Connect",
            Self::Check => "Check",
            Self::Run => "Run",
            Self::Apply => "Apply",
            Self::CreateBox => "Create box",
            Self::Disconnect => "Disconnect",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Exchange {
    pub action_id: u64,
    pub action: TraceAction,
    pub request_id: u64,
    pub operation: String,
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

/// Store only a bounded command identifier, never arguments or reply data.
/// The token check is independent of command admission. Unknown syntactically
/// valid engine commands remain visible even if the server refuses them.
pub(crate) fn operation(method: &str, command: Option<&str>, token: &str) -> String {
    fn valid(name:&str,token:&str)->bool {
        name.len() <= 128 && name.contains('.')
            && name.split('.').all(|part| !part.is_empty() &&
                part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
            && (token.is_empty() || !name.to_ascii_lowercase().contains(&token.to_ascii_lowercase()))
    }
    let candidate = if method == "engine.execute" || method == "command" { command } else { Some(method) };
    candidate.filter(|name|valid(name,token)).unwrap_or("Invalid operation identifier").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_clearable() {
        let trace = Trace::default();
        for id in 1..=300 {
            trace.record(Exchange { action_id: 1, action:TraceAction::Run, request_id: id, operation: "solid.box".into(),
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
    fn actual_bounded_names_are_visible_but_credentials_and_invalid_names_are_not() {
        let token = "abcdef0123456789abcdef0123456789";
        for name in ["solid.box","sketch.create","solid.circular_pattern","parameters.add","solid.future_operation"] {
            assert_eq!(operation("engine.execute",Some(name),token),name);
        }
        assert_eq!(operation("document.revision",None,token),"document.revision");
        assert_eq!(operation("control.cancel",None,token),"control.cancel");
        let secret = format!("solid.{token}");
        let long = format!("solid.{}","a".repeat(128));
        for name in ["token","solid..box","solid.box\nprivate","solid.Box","solid.a/b",&secret,&long] {
            assert_eq!(operation("engine.execute",Some(name),token),"Invalid operation identifier");
        }
        assert_eq!(operation("secret",None,token),"Invalid operation identifier");
        assert_eq!(operation("engine.execute",None,token),"Invalid operation identifier");
    }
}
