//! Typed execution failures and bounded diagnostics.

use crate::output::bounded_text;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    InvalidInput,
    Start,
    Io,
    Timeout,
    OutputLimit(Stream),
    Syntax,
    Runtime,
    InvalidResult,
    Protocol,
    CallbackRejected,
    UnexpectedExit,
}

#[derive(Debug)]
pub struct Failure {
    pub kind: FailureKind,
    pub diagnostic: String,
    pub elapsed: Duration,
}

pub(crate) fn failure(kind: FailureKind, diagnostic: impl Into<String>, start: Instant) -> Failure {
    Failure {
        kind,
        diagnostic: bounded_text(diagnostic.into()),
        elapsed: start.elapsed(),
    }
}

