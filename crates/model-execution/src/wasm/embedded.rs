//! Opt-in embedded guest for the isolated build. No runtime file lookup.
use super::Execution;

impl Execution {
    pub fn embedded() -> Result<Self,String> {
        Self::new(Self::embedded_guest_bytes())
    }

    /// The exact trusted build input, for executable identity checks.
    pub fn embedded_guest_bytes() -> &'static [u8] {
        include_bytes!(env!("CBPF_EMBEDDED_WASM_GUEST"))
    }
}
