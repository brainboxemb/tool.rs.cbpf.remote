//! Independent trusted-fixture Python experiment. Not a sandbox or product runner.
//! Fixtures must not start descendants or retain the output pipes.

mod error;
mod output;
mod process;

pub use error::{Failure, FailureKind, Stream};
pub use process::{RunResult, run_fixture};

#[cfg(test)]
mod tests;
