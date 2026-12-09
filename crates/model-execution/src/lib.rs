//! Independent trusted-fixture Python experiment. Not a sandbox or product runner.
//! Fixtures must not start descendants or retain the output pipes.

mod callback;
#[cfg(feature = "embedded-python")]
pub mod embedded;
mod error;
mod model;
mod output;
mod process;

pub use callback::{run_callback_fixture, run_worker_fixture};
pub use error::{Failure, FailureKind, Stream};
pub use model::{run_model, run_embedded_model};
pub use process::{RunResult, run_fixture};

#[cfg(test)]
mod tests;
