//! CBPF model execution and independent trusted reference fixtures. Not a sandbox.
//! Fixtures must not start descendants or retain the output pipes.

mod callback;
#[cfg(feature = "embedded-python")]
pub mod embedded;
mod error;
#[cfg(feature = "wasm-validation")]
pub mod wasm;
mod model;
mod model_validation;
pub use model_validation::ModelValidation;
mod output;
mod process;
mod strict_json;
pub use strict_json::{InvalidJson, parse_bounded_json};

pub use callback::{read_worker_source, run_callback_fixture, run_self_fixture};
pub use error::{Failure, FailureKind, Stream};
pub use model::{MODEL_SOURCE_LIMIT, ProjectImports, run_model, run_linked_model, run_linked_model_with_imports};
pub use process::{RunResult, run_fixture};

#[cfg(test)]
mod tests;
