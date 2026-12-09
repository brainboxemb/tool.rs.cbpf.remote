//! Application coordination. Owns the CAD worker and model command policy.

pub mod connection;
mod solidcraft;
#[cfg(feature = "model-runtime")]
mod model_request;
#[cfg(feature = "model-runtime")]
use cbpf_remote_model_execution as model_runtime;

pub use cbpf_remote_model_execution::{FIXED_SOURCE, MAX_SOURCE_BYTES};
pub use solidcraft::Disposition;
