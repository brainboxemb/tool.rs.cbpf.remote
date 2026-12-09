//! Model execution has no dependency on the desktop protocol or UI.

pub const MAX_SOURCE_BYTES: usize = 64 * 1024;
pub const FIXED_SOURCE: &str = "from cbpf import Box\nmodel = Box(20, 30, 40, name='FixtureBody')\n";

#[cfg(feature = "model-runtime")]
mod runtime;
#[cfg(feature = "model-runtime")]
pub use runtime::{Callback, Message, Timing, Worker};
