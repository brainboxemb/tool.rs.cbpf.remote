//! Temporary I011 dependency-resolution experiment; remove before merging.

use std::{fs, io::{self, Write}, path::PathBuf, process::{Command, Stdio}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

const ADDITION: &str = r#"
[features]
model-runtime = ["dep:forge_runtime"]

[dependencies.forge_runtime]
package = "forge-wasmtime-probe"
git = "https://github.com/brainboxemb/lib.rs.cad.forge.runtime.git"
rev = "dbab968bc8585b8cf6a42dfb6933fabbd8b1f797"
default-features = false
features = ["execution"]
optional = true
"#;

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn command(dir: &PathBuf, label: &str, args: &[&str], seconds: u64) {
    let log_path = dir.join("cargo-command.log");
    let log = fs::File::create(&log_path).unwrap();
    let start = Instant::now();
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut child = Command::new(cargo).args(args).current_dir(dir)
        .stdin(Stdio::null()).stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log)).spawn().unwrap();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() { break status; }
        if start.elapsed() >= Duration::from_secs(seconds) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{label} exceeded {seconds} seconds");
        }
        thread::sleep(Duration::from_millis(100));
    };
    let log = fs::read_to_string(&log_path).unwrap();
    writeln!(io::stdout().lock(), "I011 {label} status={status} seconds={:.3}\n{log}", start.elapsed().as_secs_f64()).unwrap();
    assert!(status.success(), "{label} failed; candidate not accepted");
}

#[test]
fn resolve_runtime_lock_candidate() {
    let dir = Temp(std::env::temp_dir().join(format!(
        "cbpf-runtime-lock-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
    fs::create_dir(&dir.0).unwrap();
    fs::create_dir(dir.0.join("src")).unwrap();
    fs::write(dir.0.join("src/main.rs"), include_str!("fixtures/i011_runtime_consumer.rs")).unwrap();
    let manifest = format!("{}\n{ADDITION}", include_str!("../Cargo.toml"));
    fs::write(dir.0.join("Cargo.toml"), &manifest).unwrap();
    fs::write(dir.0.join("Cargo.lock"), include_bytes!("../Cargo.lock")).unwrap();
    command(&dir.0, "getrandom resolution", &["update", "-p", "getrandom@0.4.4", "--precise", "0.4.3"], 180);
    for package in ["cranelift-assembler-x64", "cranelift-assembler-x64-meta",
                    "cranelift-codegen-shared", "cranelift-control", "cranelift-srcgen"] {
        command(&dir.0, package, &["update", "-p", package, "--precise", "0.135.10"], 180);
    }
    let lock = fs::read_to_string(dir.0.join("Cargo.lock")).unwrap();
    assert!(lock.contains("dbab968bc8585b8cf6a42dfb6933fabbd8b1f797"));
    let evidence = PathBuf::from("build-evidence");
    if evidence.is_dir() {
        fs::write(evidence.join("runtime-lock-candidate.toml"), &lock).unwrap();
        fs::write(evidence.join("runtime-manifest-candidate.toml"), &manifest).unwrap();
    }
    writeln!(io::stdout().lock(), "I011_LOCK_BEGIN\n{}I011_LOCK_END", lock).unwrap();

    // A separate temporary target keeps the ordinary Remote executable unchanged.
    // Compile the actual public facade; do not download or rebuild a guest here.
    command(&dir.0, "direct consumer build", &["build", "--locked", "--features", "model-runtime"], 600);
    let exe = dir.0.join("target/debug").join(if cfg!(windows) { "cbpf-remote.exe" } else { "cbpf-remote" });
    let started = Instant::now();
    let output = Command::new(&exe).arg("--compile-check").output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert!(String::from_utf8_lossy(&output.stdout).contains("guest execution not performed"));
    writeln!(io::stdout().lock(), "I011_CONSUMER_LINKED bytes={} check_ms={:.3}", fs::metadata(exe).unwrap().len(), started.elapsed().as_secs_f64()*1000.0).unwrap();
}
