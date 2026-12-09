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

#[test]
fn resolve_runtime_lock_candidate() {
    let dir = Temp(std::env::temp_dir().join(format!(
        "cbpf-runtime-lock-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
    fs::create_dir(&dir.0).unwrap();
    fs::create_dir(dir.0.join("src")).unwrap();
    fs::write(dir.0.join("src/main.rs"), "fn main() {}\n").unwrap();
    let manifest = format!("{}\n{ADDITION}", include_str!("../Cargo.toml"));
    fs::write(dir.0.join("Cargo.toml"), &manifest).unwrap();
    fs::write(dir.0.join("Cargo.lock"), include_bytes!("../Cargo.lock")).unwrap();
    let log_path = dir.0.join("cargo-update.log");
    let log = fs::File::create(&log_path).unwrap();
    let start = Instant::now();
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut child = Command::new(cargo)
        .args(["update", "-p", "getrandom@0.4.4", "--precise", "0.4.3", "--manifest-path"])
        .arg(dir.0.join("Cargo.toml"))
        .current_dir(&dir.0)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn().unwrap();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() { break status; }
        if start.elapsed() >= Duration::from_secs(180) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("Cargo dependency resolution exceeded 180 seconds");
        }
        thread::sleep(Duration::from_millis(100));
    };
    let log = fs::read_to_string(&log_path).unwrap();
    let mut out = io::stdout().lock();
    writeln!(out, "I011 cargo update status={status} seconds={:.3}\n{log}", start.elapsed().as_secs_f64()).unwrap();
    assert!(status.success(), "Dependency resolution failed; no lock is accepted");
    let lock = fs::read_to_string(dir.0.join("Cargo.lock")).unwrap();
    assert!(lock.contains("dbab968bc8585b8cf6a42dfb6933fabbd8b1f797"));
    let evidence = PathBuf::from("build-evidence");
    if evidence.is_dir() {
        fs::write(evidence.join("runtime-lock-candidate.toml"), &lock).unwrap();
        fs::write(evidence.join("runtime-manifest-candidate.toml"), &manifest).unwrap();
    }
    writeln!(out, "I011_LOCK_BEGIN\n{}I011_LOCK_END", lock).unwrap();
}
