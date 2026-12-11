//! Test-only CBPF command transport. The host owns the only fixture response.
use std::cell::Cell;

thread_local! {
    static EXECUTING: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn during_execution<T>(run: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) { EXECUTING.with(|state| state.set(false)); }
    }
    assert!(!EXECUTING.with(|state| state.replace(true)));
    let _reset = Reset;
    run()
}

#[rustpython_vm::pymodule]
pub(crate) mod _remote_command {
    use rustpython_vm::{PyResult, VirtualMachine};
    use serde_json::json;

    #[link(wasm_import_module = "remote")]
    unsafe extern "C" {
        #[link_name = "command"]
        fn exchange(request: u32, length: u32, reply: u32, capacity: u32) -> i32;
    }

    #[pyfunction]
    fn call(name: String, arguments: String, vm: &VirtualMachine) -> PyResult<String> {
        let request = json!({
            "during_execution": super::EXECUTING.with(std::cell::Cell::get),
            "command": name,
            "arguments": arguments,
        }).to_string();
        let mut reply = vec![0u8; 64 * 1024];
        // The two owned buffers are live and disjoint for this synchronous call.
        // The host checks both ranges and the request before returning any bytes.
        let size = unsafe {
            exchange(request.as_ptr() as u32, request.len() as u32,
                     reply.as_mut_ptr() as u32, reply.len() as u32)
        };
        if size < 0 || size as usize > reply.len() {
            return Err(vm.new_runtime_error("Host command refused"));
        }
        reply.truncate(size as usize);
        String::from_utf8(reply).map_err(|_| vm.new_runtime_error("Invalid host reply encoding"))
    }
}
