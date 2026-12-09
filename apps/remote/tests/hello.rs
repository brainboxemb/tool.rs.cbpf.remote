use std::process::Command;

#[test]
fn executable_prints_hello_world() {
    let output = Command::new(env!("CARGO_BIN_EXE_cbpf-remote"))
        .arg("--hello")
        .output()
        .expect("start Hello World executable");

    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert!(output.stdout == b"Hello, world!\n" || output.stdout == b"Hello, world!\r\n");
}
