//! Independent trusted-fixture Python experiment. Not a sandbox or product runner.
//! Fixtures must not start descendants or retain the output pipes.

mod callback;
mod error;
mod output;
mod process;

pub use callback::run_callback_fixture;
pub use error::{Failure, FailureKind, Stream};
pub use process::{RunResult, run_fixture};

#[cfg(test)]
mod tests;
