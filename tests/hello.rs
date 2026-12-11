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
        (vec!["--internal-model"], "Native model execution is not available"),
        (vec!["--run-model"], "Missing control port"),
        (vec!["--run-model", "1234"], "Missing token file"),
        (vec!["--run-model", "1234", "token"], "Missing model file"),
        (vec!["--run-model", "1234", "token", "model.py", "extra"], "Unexpected model-run argument"),
        (vec!["--gui-model-smoke"], "Missing model file"),
        (vec!["--gui-model-smoke", "model.py", "extra"], "Unexpected model-run argument"),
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

#[cfg(windows)]
#[test]
fn executable_uses_windows_gui_subsystem() {
    let bytes = std::fs::read(env!("CARGO_BIN_EXE_cbpf-remote")).unwrap();
    assert_eq!(&bytes[..2], b"MZ");
    let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&bytes[pe..pe + 4], b"PE\0\0");
    let subsystem = pe + 24 + 68;
    assert_eq!(u16::from_le_bytes(bytes[subsystem..subsystem + 2].try_into().unwrap()), 2,
               "Windows GUI subsystem required for double-click launch");
}
