//! Fixed I011 consumer experiment; no arbitrary source and no real CAD transport.
use forge_runtime::{CallContext, CommandHandler, CommandRequest, GuestIdentity, HandlerError,
                    NoEvents, RunRequest, RunStatus, Runtime, RuntimeConfig, UNIFIED_ABI};
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::mpsc::{self, Sender}, thread, time::Instant};

const REV: &str = "dbab968bc8585b8cf6a42dfb6933fabbd8b1f797";
const CBPF: &str = "ff4778db8c7898c5bb766b2ff242d473e50cf3be";
const SOURCE: &str = "from cbpf import Box\nmodel = Box(20, 30, 40, name='FixtureBody')\n";

struct Fixture {
    next: usize,
    deny: bool,
    length: f64,
    seen: Sender<String>,
}

impl CommandHandler for Fixture {
    fn call(&mut self, request: CommandRequest, context: CallContext) -> Result<Value, HandlerError> {
        if context.remaining().is_zero() {
            return Err(HandlerError::Timeout);
        }
        let _ = self.seen.send(request.command.clone());
        if self.deny {
            return Err(HandlerError::Denied("Fixture deliberately denies CAD".into()));
        }
        let result = match (self.next, request.command.as_str()) {
            (0, "solid.box") if request.params["length"].as_f64() == Some(self.length)
                && request.params["width"].as_f64() == Some(30.0)
                && request.params["height"].as_f64() == Some(40.0)
                && request.params["body_name"] == "FixtureBody"
                && request.params["operation"] == "new"
                && request.params["corner"].as_array().is_some_and(|p| p.len() == 3
                    && p.iter().zip([-self.length/2.0,-15.0,-20.0]).all(|(v,n)| v.as_f64() == Some(n))) => json!({
                    "created_bodies": ["FixtureBody"], "changed_bodies": [],
                    "removed_bodies": [], "bodies": ["FixtureBody"]
                }),
            (1, "inspect.measure") if request.params.as_object().is_some_and(|p| p.is_empty()) => json!({
                "body_count": 1, "bodies": [{"name": "FixtureBody", "closed": true,
                    "volume_mm3": self.length*30.0*40.0, "bbox": {"min": [-self.length/2.0,-15.0,-20.0], "max": [self.length/2.0,15.0,20.0]}}]
            }),
            _ => return Err(HandlerError::Denied("Unexpected fixture command or parameters".into())),
        };
        self.next += 1;
        Ok(result)
    }
}

fn one(runtime: &mut Runtime, deny: bool, length: f64) -> Value {
    let source = if length == 20.0 { SOURCE.to_owned() } else {
        format!("from cbpf import Box\nmodel = Box({length}, 30, 40, name='FixtureBody')\n")
    };
    let (sender, receiver) = mpsc::channel();
    let report = runtime.run(RunRequest { source: &source, correlation_id: Some("i011-fixed-box") },
        Fixture { next: 0, deny, length, seen: sender }, NoEvents);
    let commands: Vec<String> = receiver.try_iter().collect();
    if deny {
        assert_eq!(report.status, RunStatus::Denied, "{report:?}");
        assert_eq!(commands, ["solid.box"]);
        assert_eq!(report.metrics.delivered, 0);
    } else {
        assert!(report.completed(), "{report:?}");
        assert_eq!(commands, ["solid.box", "inspect.measure"]);
        assert_eq!(report.metrics.delivered, 2);
        assert_eq!(report.guest.as_ref().unwrap()["volumes_mm3"][0].as_f64(), Some(length*30.0*40.0));
    }
    json!({"status": report.status.as_str(), "commands": commands,
        "duration_ms": report.duration.as_secs_f64()*1000.0,
        "dispatched": report.metrics.dispatched, "delivered": report.metrics.delivered,
        "length_mm": length, "volume_mm3": report.guest.as_ref().and_then(|v| v["volumes_mm3"][0].as_f64())})
}

fn experiment(dir: PathBuf, hash: String) {
    let manifest: Value = serde_json::from_slice(&fs::read(dir.join("unified-guest.json")).unwrap()).unwrap();
    assert_eq!(manifest["schema"], 1);
    assert_eq!(manifest["guest"], "forge_unified.wasm");
    assert_eq!(manifest["identity"]["runtime_revision"], REV);
    assert_eq!(manifest["identity"]["forge_revision"], CBPF);
    assert_eq!(manifest["identity"]["abi"], UNIFIED_ABI);
    assert_eq!(manifest["identity"]["sha256"], hash);
    assert_eq!(manifest["lock_sha256"], "fdcfb1b41c33fd0250868f42e3d8a3e67e20a362bf865e13c9c251fc80e29aa2");
    let path = dir.join("forge_unified.wasm");
    assert!(fs::metadata(&path).unwrap().len() <= 64 * 1024 * 1024);
    let bytes = fs::read(path).unwrap();
    let started = Instant::now();
    let mut runtime = Runtime::load(&bytes, RuntimeConfig::new(GuestIdentity {
        runtime_revision: REV.into(), forge_revision: CBPF.into(), sha256: hash, abi: UNIFIED_ABI,
    })).unwrap();
    let load_ms = started.elapsed().as_secs_f64()*1000.0;
    let first = one(&mut runtime, false, 20.0);
    let repeated: Vec<Value> = (0..3).map(|_| one(&mut runtime, false, 20.0)).collect();
    let denial = one(&mut runtime, true, 20.0);
    let changed = one(&mut runtime, false, 25.0);
    let (sender, receiver) = mpsc::channel();
    let invalid = runtime.run(RunRequest { source:"model = (", correlation_id:Some("invalid-source") },
        Fixture { next:0, deny:false, length:20.0, seen:sender }, NoEvents);
    assert!(!invalid.completed());
    assert_eq!(invalid.metrics.delivered,0);
    assert!(receiver.try_iter().next().is_none());
    let (sender, receiver) = mpsc::channel();
    let unsupported = runtime.run(RunRequest { source:"from cbpf import Cylinder\nmodel = Cylinder(r=10, h=20, name='Unsupported')\n", correlation_id:Some("unsupported-model") },
        Fixture { next:0, deny:false, length:20.0, seen:sender }, NoEvents);
    assert_eq!(unsupported.status,RunStatus::Denied,"{unsupported:?}");
    assert_eq!(unsupported.metrics.delivered,0);
    assert_eq!(receiver.try_iter().collect::<Vec<_>>(),["solid.cylinder"]);
    let recovery = one(&mut runtime, false, 20.0);
    println!("I011_RUNTIME_REFERENCE {}", json!({"load_ms": load_ms, "first": first,
        "repeated": repeated, "denial": denial, "recovery": recovery,
        "changed":changed, "invalid":invalid.status.as_str(), "unsupported":unsupported.status.as_str(),
        "guest_bytes": bytes.len(), "geometry": "synthetic fixture only"}));
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().expect("Use --compile-check or --guest-dir DIR --sha256 HASH");
    if mode == "--compile-check" {
        assert!(args.next().is_none());
        println!("I011 direct Runtime consumer linked; guest execution not performed");
        return;
    }
    assert_eq!(mode, "--guest-dir");
    let dir = PathBuf::from(args.next().expect("guest directory"));
    assert_eq!(args.next().as_deref(), Some(std::ffi::OsStr::new("--sha256")));
    let hash = args.next().expect("verified guest SHA-256").into_string().unwrap();
    assert!(args.next().is_none());
    thread::Builder::new().name("i011-model-experiment".into()).stack_size(32*1024*1024)
        .spawn(move || experiment(dir, hash)).unwrap().join().unwrap();
}
