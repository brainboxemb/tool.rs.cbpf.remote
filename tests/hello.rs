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

#[test]
fn incomplete_model_invocations_fail_before_connecting() {
    // Invalid CLI input must not open the editor or contact a CAD process.
    for (arguments, expected) in [
        (vec!["--run-model"], "Missing control port"),
        (vec!["--run-model", "1234"], "Missing token file"),
        (vec!["--run-model", "1234", "token"], "Missing CPython executable"),
        (vec!["--run-model", "1234", "token", "python"], "Missing CBPF checkout"),
        (vec!["--run-model", "1234", "token", "python", "checkout"], "Missing model file"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_cbpf-remote"))
            .args(arguments)
            .output()
            .expect("start invalid model command");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(expected));
    }
}

#[test]
fn excess_model_arguments_are_refused_before_connecting() {
    for mode in ["--run-model", "--gui-model-smoke"] {
        let output = Command::new(env!("CARGO_BIN_EXE_cbpf-remote"))
            .args([mode, "1234", "token", "python", "checkout", "model.py", "extra"])
            .output()
            .expect("start invalid model command");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Unexpected model-run argument"));
    }
}
