//! Test-only executable location, including relocated cross-built candidates.

use std::path::PathBuf;

pub fn app() -> PathBuf {
    std::env::var_os("CBPF_TEST_BINARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_BIN_EXE_cbpf-remote")))
}
