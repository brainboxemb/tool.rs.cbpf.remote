//! Model execution thread. It never owns a CAD connection or GUI state.
mod box_request;
pub use box_request::BoxSpec;
use forge_runtime::{CallContext, CommandHandler, CommandRequest, GuestIdentity, HandlerError,
                    NoEvents, RunRequest, Runtime, RuntimeConfig, UNIFIED_ABI};
use serde_json::Value;
use std::{fs, io, path::{Path, PathBuf}, sync::mpsc::{self, Receiver, SyncSender, TrySendError},
          thread::{self, JoinHandle}, time::{Duration, Instant}};

pub const FIXED_SOURCE: &str = "from cbpf import Box\nmodel = Box(20, 30, 40, name='FixtureBody')\n";
const REV: &str = "dbab968bc8585b8cf6a42dfb6933fabbd8b1f797";
const CBPF: &str = "ff4778db8c7898c5bb766b2ff242d473e50cf3be";
const HASH: &str = "a694f9761feb34eb4ff33b3d8ea3e6b6f28b4eef450ce6e9b3763304b35a9151";
const LOCK: &str = "fdcfb1b41c33fd0250868f42e3d8a3e67e20a362bf865e13c9c251fc80e29aa2";
const MAX_GUEST: u64 = 64 * 1024 * 1024;

pub struct Callback {
    pub command: String,
    pub params: Value,
    pub run_id: String,
    pub deadline: Instant,
    pub reply: SyncSender<Result<Value, HandlerError>>,
}

pub enum Message {
    Callback(Callback),
    Finished(Result<Timing, String>),
}

#[derive(Debug)]
pub struct Timing {
    pub load_ms: f64,
    pub run_ms: f64,
    pub volume_mm3: f64,
}

struct Job {
    directory: PathBuf,
    source: String,
    messages: SyncSender<Message>,
}

struct Forwarder(SyncSender<Message>);

impl CommandHandler for Forwarder {
    fn call(&mut self, request: CommandRequest, context: CallContext) -> Result<Value, HandlerError> {
        if context.remaining().is_zero() {
            return Err(HandlerError::Timeout);
        }
        let (reply, result) = mpsc::sync_channel(1);
        let message = Message::Callback(Callback { command: request.command, params: request.params,
            run_id: context.run_id.clone(), deadline: context.deadline, reply });
        self.0.try_send(message).map_err(|error| match error {
            TrySendError::Full(_) => HandlerError::Failed("CAD callback already pending".into()),
            TrySendError::Disconnected(_) => HandlerError::Failed("CAD owner stopped".into()),
        })?;
        result.recv_timeout(context.remaining()).map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => HandlerError::Timeout,
            mpsc::RecvTimeoutError::Disconnected => HandlerError::Failed("CAD owner stopped".into()),
        })?
    }
}

fn load(directory: &Path) -> Result<Runtime, Box<dyn std::error::Error>> {
    let path = directory.join("unified-guest.json");
    if fs::metadata(&path)?.len() > 64 * 1024 {
        return Err("Guest manifest exceeds size limit".into());
    }
    let manifest: Value = serde_json::from_slice(&fs::read(path)?)?;
    let identity = &manifest["identity"];
    if manifest["schema"] != 1 || manifest["guest"] != "forge_unified.wasm"
        || manifest["lock_sha256"] != LOCK || identity["runtime_revision"] != REV
        || identity["forge_revision"] != CBPF || identity["sha256"] != HASH
        || identity["abi"] != UNIFIED_ABI {
        return Err("Guest identity does not match the qualified I011 pair".into());
    }
    let path = directory.join("forge_unified.wasm");
    if !fs::metadata(&path)?.is_file() || fs::metadata(&path)?.len() > MAX_GUEST {
        return Err("Invalid guest file".into());
    }
    let bytes = fs::read(path)?;
    if bytes.len() as u64 > MAX_GUEST {
        return Err("Guest exceeds size limit".into());
    }
    Ok(Runtime::load(&bytes, RuntimeConfig::new(GuestIdentity {
        runtime_revision: REV.into(), forge_revision: CBPF.into(), sha256: HASH.into(), abi: UNIFIED_ABI,
    }))?)
}

pub struct Worker {
    jobs: Option<SyncSender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start() -> io::Result<Self> {
        let (jobs, requests) = mpsc::sync_channel::<Job>(1);
        let thread = thread::Builder::new().name("cbpf-model-execution".into())
            .stack_size(32 * 1024 * 1024).spawn(move || {
                let mut loaded: Option<(PathBuf, Runtime)> = None;
                while let Ok(job) = requests.recv() {
                    let result = (|| {
                        let clock = Instant::now();
                        let directory = job.directory.canonicalize().map_err(|e| e.to_string())?;
                        let load_ms = if loaded.as_ref().is_some_and(|(path, _)| path == &directory) {
                            0.0
                        } else {
                            loaded = None;
                            let runtime = load(&directory).map_err(|e| e.to_string())?;
                            loaded = Some((directory, runtime));
                            clock.elapsed().as_secs_f64() * 1000.0
                        };
                        let (_, runtime) = loaded.as_mut().expect("loaded Runtime");
                        let report = runtime.run(RunRequest { source: &job.source, correlation_id: Some("i011-cad-box") },
                            Forwarder(job.messages.clone()), NoEvents);
                        if !report.completed() {
                            return Err(format!("CBPF execution {}: {}", report.status.as_str(),
                                report.error.as_deref().unwrap_or("No additional diagnostic")));
                        }
                        let volume = report.guest.as_ref().and_then(|v| v["volumes_mm3"].as_array())
                            .filter(|v| v.len() == 1).and_then(|v| v[0].as_f64())
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .ok_or("CBPF did not report one positive volume")?;
                        if report.metrics.delivered != 2 {
                            return Err("CBPF did not complete the supported two-command sequence".into());
                        }
                        Ok(Timing { load_ms, run_ms: report.duration.as_secs_f64() * 1000.0, volume_mm3: volume })
                    })();
                    let _ = job.messages.send(Message::Finished(result));
                }
            })?;
        Ok(Self { jobs: Some(jobs), thread: Some(thread) })
    }

    pub fn submit(&self, directory: PathBuf, source: String) -> io::Result<Receiver<Message>> {
        if source.len() > crate::editor::MAX_SOURCE_BYTES || source.trim().is_empty() || source.contains('\0') {
            return Err(io::Error::other("Invalid or oversized model source"));
        }
        let (messages, result) = mpsc::sync_channel(1);
        self.jobs.as_ref().ok_or_else(|| io::Error::other("Model worker stopped"))?
            .try_send(Job { directory, source, messages })
            .map_err(|_| io::Error::other("Model worker unavailable or busy"))?;
        Ok(result)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.jobs.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Validate the complete guest request before the CAD owner creates a document.
pub fn permitted(index: usize, command: &str, params: &Value) -> bool {
    match (index, command) {
        (0, "solid.box") => BoxSpec::from_request(params).is_some(),
        (1, "inspect.measure") => params.as_object().is_some_and(|v| v.is_empty()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_fixed_box_then_empty_measure_is_permitted() {
        let valid = json!({"operation":"new","body_name":"FixtureBody","length":20,"width":30,
                           "height":40,"corner":[-10,-15,-20]});
        assert!(permitted(0,"solid.box",&valid));
        assert!(permitted(1,"inspect.measure",&json!({})));
        assert!(!permitted(1,"solid.box",&valid));
        assert!(!permitted(0,"inspect.measure",&json!({})));
        for (key,value) in [("document",json!("original")),("targets",json!(["original"])),
            ("operation",json!("cut")),("corner",json!([0,0,0])),("length",json!(0))] {
            let mut invalid = valid.clone();
            invalid[key] = value;
            assert!(!permitted(0,"solid.box",&invalid), "{key}");
        }
        assert!(!permitted(0,"file.new",&json!({})));
        assert!(!permitted(1,"inspect.measure",&json!({"document":"original"})));
    }

    #[test]
    fn callback_receives_reply_and_checks_deadline() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut handler = Forwarder(tx);
        let owner = thread::spawn(move || {
            let Message::Callback(call) = rx.recv().unwrap() else { panic!("callback") };
            assert_eq!(call.run_id,"run");
            assert_eq!(call.command,"inspect.measure");
            call.reply.send(Ok(json!({"body_count":1}))).unwrap();
        });
        let context = CallContext { run_id:"run".into(), correlation_id:None, call_id:1,
            deadline: Instant::now() + Duration::from_secs(2) };
        let request = || CommandRequest { command:"inspect.measure".into(), params:json!({}) };
        assert_eq!(handler.call(request(),context.clone()).unwrap()["body_count"],1);
        owner.join().unwrap();
        let expired = CallContext { deadline:Instant::now(), ..context };
        assert!(matches!(handler.call(request(),expired), Err(HandlerError::Timeout)));
    }
}
