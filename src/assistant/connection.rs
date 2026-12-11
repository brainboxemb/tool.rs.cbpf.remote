//! ACP protocol and supervised legacy transport.
//! The delivered application refuses external agents until containment exists.
//! The old native worker is retained only for deterministic unit tests.
// Adapted from Forge CAD Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
use super::{Completion, ConfigStatus, Error, Event, Phase, Session, wire::ConfigOption};
use super::transport::{Limits, Peer, strict_json::strict_json};
use std::{cell::RefCell,path::PathBuf};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc::{self, SyncSender, TryRecvError}};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const WRITE:Duration=Duration::from_secs(2);
const HANDSHAKE:Duration=Duration::from_secs(30);
const TURN:Duration=Duration::from_secs(180);
const CANCEL:Duration=Duration::from_secs(10);
const LIFETIME:Duration=Duration::from_secs(1800);
const MAX_TURNS:usize=8;

pub struct Launch {
    pub executable:PathBuf,
    pub arguments:Vec<String>,
    /// Empty selects the existing application executable directory; an override is explicit.
    pub directory:PathBuf,
}
pub enum Command {
    Prompt(String),
    Config(String,String),
    Cancel,
}
#[derive(Clone)]
pub struct Turn {
    /// Local accepted command ID, not an agent-supplied identifier.
    pub id:u64,
    pub user:String,
    pub events:Vec<Event>,
    pub started:Instant,
    pub finished:Option<Instant>,
    pub completion:Option<Completion>,
}
impl Turn {
    pub fn answer_text(&self)->String {
        self.events.iter().filter_map(|event|match event {
            Event::Text(text)=>Some(text.as_str()), _=>None,
        }).collect()
    }
}
#[derive(Clone,Default)]
pub struct Snapshot {
    pub phase:Phase,
    pub error:Option<String>,
    pub config:Vec<ConfigOption>,
    pub config_status:ConfigStatus,
    pub turns:Vec<Turn>,
    pub acknowledged:Option<(u64,bool)>,
    prompt_overhead:Option<usize>,
}
impl Snapshot {
    pub fn prompt_frame_size(&self,text:&str)->Option<usize>{
        let quoted=serde_json::to_string(text).ok()?;
        self.prompt_overhead?.checked_add(quoted.len().checked_sub(2)?)
    }
}
pub struct Connection {
    commands:SyncSender<(u64,Command)>,
    stop:Arc<AtomicBool>,
    snapshot:Arc<Mutex<Arc<Snapshot>>>,
    cached:RefCell<Arc<Snapshot>>,
    worker:Option<JoinHandle<()>>,
    sequence:u64,
}
pub const SANDBOX_REQUIRED:&str="Assistant unavailable: external agent sandbox is not implemented.";

pub fn require_containment()->Result<(),String>{Err(SANDBOX_REQUIRED.into())}

impl Connection {
    pub fn start(_launch:Launch)->Result<Self,String>{
        // No production path to the legacy worker, including smoke modes.
        Err(SANDBOX_REQUIRED.into())
    }

    #[cfg(test)]
    fn start_fixture(launch:Launch)->Result<Self,String>{
        if !executable_supported(&launch.executable)||!launch.executable.is_absolute()||(!launch.directory.as_os_str().is_empty()&&!launch.directory.is_absolute())||launch.arguments.len()>64
            ||launch.arguments.iter().any(|a|a.len()>4096||a.chars().any(char::is_control)){
            return Err("Select an absolute executable and, if specified, an absolute working directory.".into());
        }
        let (commands,rx)=mpsc::sync_channel(4);
        let stop=Arc::new(AtomicBool::new(false));
        let initial=Arc::new(Snapshot{phase:Phase::Initializing,..Snapshot::default()});
        let cached=RefCell::new(initial.clone());
        let snapshot=Arc::new(Mutex::new(initial));
        let shared=snapshot.clone();
        let flag=stop.clone();
        let worker=thread::Builder::new().name("assistant-acp".into()).spawn(move||{
            let mut state=Snapshot{phase:Phase::Initializing,..Snapshot::default()};
            let result=run(launch,rx,&flag,&shared,&mut state);
            flag.store(true,Ordering::Release);
            state.config.clear();
            state.prompt_overhead=None;
            match result{
                Ok(())=>{state.phase=Phase::Disconnected;state.error=None;}
                Err(error)=>{state.phase=Phase::Failed;state.error=Some(error);}
            }
            publish(&shared,&state);
        }).map_err(|_|"Could not start Assistant worker".to_owned())?;
        Ok(Self{commands,stop,snapshot,cached,worker:Some(worker),sequence:0})
    }
    /// UI reads the latest immutable view or the previous view without waiting.
    pub fn snapshot(&self)->Arc<Snapshot>{
        read_snapshot(&self.snapshot,&self.cached)
    }
    pub fn submit(&mut self,command:Command)->Result<u64,String>{
        if self.stop.load(Ordering::Acquire)||self.finished(){return Err("Agent is disconnected".into());}
        match &command {
            Command::Prompt(text) if text.len()>super::MAX_PROMPT || text.trim().is_empty()=>return Err("Prompt is empty or too long".into()),
            Command::Config(id,value) if id.len()>256 || value.len()>256=>return Err("Configuration value exceeds its limit".into()),
            _=>{}
        }
        let id=self.sequence.checked_add(1).ok_or("Assistant command limit")?;
        self.commands.try_send((id,command)).map_err(|_|"Assistant is busy".to_owned())?;
        self.sequence=id;Ok(id)
    }
    pub fn disconnect(&self){self.stop.store(true,Ordering::Release);}
    pub fn finished(&self)->bool{self.worker.as_ref().is_none_or(JoinHandle::is_finished)}
    }
impl Drop for Connection {
    fn drop(&mut self) {
        self.disconnect();
        // The UI requests Disconnect without blocking. Drop occurs after the
        // worker has finished, or during application shutdown.
        if let Some(worker)=self.worker.take(){let _=worker.join();}
    }
}

/// Windows batch wrappers are not executable profiles: no implicit cmd.exe.
pub fn executable_supported(path:&std::path::Path)->bool{
    #[cfg(windows)]
    {path.is_absolute()&&path.extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("exe"))}
    #[cfg(not(windows))]
    {path.is_absolute()}
}
#[cfg(windows)]
fn ordinary_drive_path(path:PathBuf)->Result<PathBuf,String>{
    use std::path::{Component,Prefix};
    match path.components().next(){
        Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_))=>Ok(path),
        Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::VerbatimDisk(_))=>{
            let text=path.to_str().ok_or("Working directory is not UTF-8")?;
            Ok(PathBuf::from(text.strip_prefix(r"\\?\").ok_or("Invalid drive path")?))
        }
        _=>Err("Select a local drive working directory".into()),
    }
}

fn read_snapshot(shared:&Mutex<Arc<Snapshot>>,cached:&RefCell<Arc<Snapshot>>)->Arc<Snapshot>{
    if let Ok(value)=shared.try_lock(){
        let next=Arc::clone(&value);
        drop(value);
        *cached.borrow_mut()=next;
    }
    Arc::clone(&cached.borrow())
}
fn publish(shared:&Mutex<Arc<Snapshot>>,state:&Snapshot){
    // Build the view before acquiring the lock; drop the old Arc after releasing it.
    let next=Arc::new(state.clone());
    let previous={let mut slot=shared.lock().unwrap_or_else(|e|e.into_inner());std::mem::replace(&mut *slot,next)};
    drop(previous);
}
fn sync(state:&mut Snapshot,session:&Session){
    state.phase=session.phase();
    state.prompt_overhead=session.prompt_overhead();
    state.config=session.config().to_vec();
    state.config_status=session.config_status();
    if let Some(last)=state.turns.last_mut(){
        last.events=session.events().to_vec();
        if last.finished.is_none(){
            if let Some(completion)=session.completion(){
                last.completion=Some(completion.clone());
                last.finished=Some(Instant::now());
            }
        }
    }
}
fn working_directory(override_path:&std::path::Path)->Result<PathBuf,String>{
    // ACP requires a real cwd even when the user has no filesystem project.
    // Never create a directory, use the shell's inherited cwd, or fall back to home.
    let directory=if override_path.as_os_str().is_empty(){
        let executable=std::env::current_exe().map_err(|_|"Application directory unavailable")?;
        executable.parent().ok_or("Application directory unavailable")?.to_owned()
    }else{
        if !override_path.is_absolute(){return Err("Working directory must be absolute".into());}
        override_path.to_owned()
    };
    let cwd=directory.canonicalize().map_err(|_|"Working directory is unavailable")?;
    #[cfg(windows)]
    let cwd=ordinary_drive_path(cwd)?;
    if !cwd.is_dir(){return Err("Working directory is not a directory".into());}
    Ok(cwd)
}

fn run(launch:Launch,rx:mpsc::Receiver<(u64,Command)>,stop:&AtomicBool,
    shared:&Mutex<Arc<Snapshot>>,state:&mut Snapshot)->Result<(),String>{
    let cwd=working_directory(&launch.directory)?;
    let cwd_text=cwd.to_str().ok_or("Working directory is not UTF-8")?;
    if stop.load(Ordering::Acquire){return Ok(());}
    let mut command=std::process::Command::new(&launch.executable);
    command.args(&launch.arguments).current_dir(&cwd)
        .env_remove("FORGE_REMOTE_CONTROL_TOKEN")
        .env_remove("FORGE_REMOTE_CONTROL_PORT")
        .env_remove("FORGE_REMOTE_MCP_TOKEN")
        .env_remove("SOLIDCRAFT_CONTROL_DIR");
    let limits=Limits{request:super::MAX_REQUEST,reply:64*1024,total_in:2*1024*1024,total_out:16*1024*1024,
        stderr:1024*1024,requests:512,frames:8192,call:WRITE,run:LIFETIME,cleanup:Duration::from_secs(3)};
    let mut peer=Peer::launch_streaming(command,limits).map_err(|e|format!("Agent launch failed: {e:?}"))?;
    let result=conversation(&mut peer,cwd_text,rx,stop,shared,state);
    stop.store(true,Ordering::Release);
    peer.close_group().map_err(|_|"Agent process or pipe cleanup could not be verified; restart Remote before reconnecting".to_owned())?;
    result
}
fn send(peer:&mut Peer,message:serde_json::Value)->Result<(),String>{
    peer.send_frame(message.to_string().as_bytes(),Instant::now()+WRITE)
        .map_err(|e|format!("Agent transport write failed: {e:?}"))
}
fn conversation(peer:&mut Peer,cwd:&str,rx:mpsc::Receiver<(u64,Command)>,stop:&AtomicBool,
    shared:&Mutex<Arc<Snapshot>>,state:&mut Snapshot)->Result<(),String>{
    let mut session=Session::default();
    let init=session.initialize(env!("CARGO_PKG_VERSION")).map_err(|_|"Could not initialize ACP")?;
    send(peer,init)?;
    let end=Instant::now()+LIFETIME;
    let mut deadline=Some(Instant::now()+HANDSHAKE);
    loop{
        if stop.load(Ordering::Acquire){return Ok(());}
        if Instant::now()>=end||deadline.is_some_and(|d|Instant::now()>=d){
            return Err("Agent deadline expired; reconnect explicitly".into());
        }
        match rx.try_recv(){
            Ok((id,command))=>{
                let mut accepted=true;
                let mut rejection=None;
                match command{
                    Command::Prompt(text)=>{
                        match session.prompt(&text){
                            Ok(message)=>{
                                send(peer,message)?;
                                if state.turns.len()>=MAX_TURNS{state.turns.remove(0);}
                                state.turns.push(Turn{id,user:text,events:Vec::new(),started:Instant::now(),finished:None,completion:None});
                                deadline=Some(Instant::now()+TURN);
                            }
                            Err(Error::Limit)=>{accepted=false;rejection=Some("Prompt exceeds the 16 KiB text or 32 KiB serialized request limit.");}
                            Err(_)=>{accepted=false;}
                        }
                    }
                    Command::Config(id,value)=>match session.set_config(&id,&value){
                        Ok(message)=>{send(peer,message)?;deadline=Some(Instant::now()+HANDSHAKE);}
                        Err(_)=>{accepted=false;}
                    },
                    Command::Cancel=>match session.cancel(){
                        Ok(message)=>{send(peer,message)?;deadline=Some(Instant::now()+CANCEL);}
                        Err(_)=>{accepted=false;}
                    },
                }
                state.acknowledged=Some((id,accepted));
                state.error=if accepted{None}else{Some(rejection.unwrap_or("Command not accepted in this session or exceeds its limits.").into())};
                sync(state,&session);publish(shared,state);
            }
            Err(TryRecvError::Disconnected)=>return Ok(()),
            Err(TryRecvError::Empty)=>{}
        }
        match peer.try_read().map_err(|e|format!("Agent transport ended: {e:?}"))?{
            Some(frame)=>{
                let message=strict_json(&frame).map_err(|_|"Invalid ACP JSON frame")?;
                let before=session.phase();
                if let Some(reply)=session.receive(&message).map_err(|e|format!("Agent protocol rejected: {e:?}"))?{
                    send(peer,reply)?;
                }
                if before==Phase::Initializing&&session.phase()==Phase::CreatingSession{
                    let new=session.new_session(cwd).map_err(|_|"Could not create ACP session")?;
                    send(peer,new)?;deadline=Some(Instant::now()+HANDSHAKE);
                }
                if session.phase()==Phase::Ready{deadline=None;}
                sync(state,&session);publish(shared,state);
            }
            None=>thread::sleep(Duration::from_millis(10)),
        }
    }
}

#[cfg(test)]
mod snapshot_tests{
    use super::*;
    #[test]
    fn contended_snapshot_read_returns_previous_arc_and_recovers_final_state(){
        let initial=Arc::new(Snapshot{phase:Phase::Initializing,..Snapshot::default()});
        let shared=Mutex::new(initial.clone());
        let cache=RefCell::new(initial.clone());
        let mut writer=shared.lock().unwrap();
        *writer=Arc::new(Snapshot{phase:Phase::Ready,..Snapshot::default()});
        // Holding the lock on this same thread makes any blocking read deadlock.
        assert!(Arc::ptr_eq(&read_snapshot(&shared,&cache),&initial));
        drop(writer);
        let ready=read_snapshot(&shared,&cache);
        assert_eq!(ready.phase,Phase::Ready);
        assert!(Arc::ptr_eq(&ready,&read_snapshot(&shared,&cache)));
        publish(&shared,&Snapshot{phase:Phase::Failed,error:Some("fixture".into()),..Snapshot::default()});
        let final_state=read_snapshot(&shared,&cache);
        assert_eq!(final_state.phase,Phase::Failed);
        assert_eq!(final_state.error.as_deref(),Some("fixture"));
    }
}

#[cfg(test)]
mod directory_tests{
    use super::*;
    #[test]
    fn cwd_default_is_existing_application_directory_and_override_is_explicit(){
        let exe=std::env::current_exe().unwrap();
        let default=working_directory(std::path::Path::new("")).unwrap();
        assert_eq!(default.canonicalize().unwrap(),exe.parent().unwrap().canonicalize().unwrap());
        let tmp=tempfile::tempdir().unwrap();
        let explicit=working_directory(tmp.path()).unwrap();
        assert_eq!(explicit.canonicalize().unwrap(),tmp.path().canonicalize().unwrap());
        let missing=tmp.path().join("not-created");
        assert!(working_directory(&missing).is_err());
        assert!(!missing.exists());
        assert!(working_directory(std::path::Path::new("relative")).is_err());
    }
}

#[cfg(test)]
mod process_tests {
    use super::*;
    use std::path::Path;

    fn python() -> PathBuf {
        if let Some(path)=std::env::var_os("CBPF_TEST_PYTHON") {
            return PathBuf::from(path).canonicalize().expect("Configured fixture Python");
        }
        let path=std::env::var_os("PATH").expect("Python fixture requires PATH");
        let names=if cfg!(windows){["python.exe","python3.exe"]}else{["python3","python"]};
        for dir in std::env::split_paths(&path) {
            for name in names {
                let p=dir.join(name);
                if p.is_file(){return p.canonicalize().expect("Fixture Python path");}
            }
        }
        panic!("Set CBPF_TEST_PYTHON to the absolute Python executable for the Assistant fixture");
    }

    fn wait(c:&Connection,check:impl Fn(&Snapshot)->bool)->Arc<Snapshot>{
        let deadline=Instant::now()+Duration::from_secs(65);
        loop {
            let state=c.snapshot();
            assert_ne!(state.phase,Phase::Failed,"Assistant fixture failed: {:?}",state.error);
            if check(&state){return state;}
            assert!(Instant::now()<deadline,"Assistant fixture phase timeout: {:?}",state.phase);
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[cfg(target_os="linux")]
    fn exited(pid:u32)->bool{
        // A killed orphan can briefly remain as an unreaped zombie; it cannot
        // execute or keep a pipe open. The owned leader is reaped by Peer.
        let path=format!("/proc/{pid}/stat");
        match std::fs::read_to_string(path){
            Ok(stat)=>stat.rsplit_once(") ").is_some_and(|(_,tail)|tail.starts_with("Z ")),
            Err(e)=>e.kind()==std::io::ErrorKind::NotFound,
        }
    }

    #[cfg(windows)]
    fn exited(pid:u32)->bool{
        subc_jobobject::wait_for_process_exit(pid,Duration::from_secs(5))
    }

    #[test]
    fn production_entry_refuses_valid_profile_before_starting_any_process(){
        let tmp=tempfile::tempdir().unwrap();
        let marker=tmp.path().join("launched");
        let launch=Launch{executable:python(),
            arguments:vec!["-c".into(),"import pathlib,sys; pathlib.Path(sys.argv[1]).touch()".into(),marker.to_str().unwrap().into()],
            directory:tmp.path().to_owned()};
        assert!(Connection::start(launch).is_err_and(|e|e==SANDBOX_REQUIRED));
        assert!(!marker.exists());
    }
    #[test]
    fn actual_local_peer_stream_cancel_denial_and_cleanup(){
        let tmp=tempfile::tempdir().unwrap();
        let script=tmp.path().join("peer.py");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("modules/verification/fixtures/assistant_peer.py"),&script).unwrap();
        let mut connection=Connection::start_fixture(Launch{
            executable:python(),
            // Match the GUI fixture, including Windows verbatim canonical paths.
            arguments:vec!["-u".into(),script.canonicalize().unwrap().to_str().unwrap().into()],
            directory:tmp.path().to_owned(),
        }).unwrap();
        wait(&connection,|s|s.phase==Phase::Ready);
        connection.submit(Command::Config("model".into(),"smart".into())).unwrap();
        wait(&connection,|s|s.config_status==ConfigStatus::Confirmed);
        let first_id=connection.submit(Command::Prompt("first turn".into())).unwrap();
        let first=wait(&connection,|s|s.phase==Phase::Ready&&s.turns.len()==1);
        assert_eq!(first.turns[0].id,first_id);
        assert!(first.turns[0].completion.as_ref().is_some_and(Completion::normal));
        assert_eq!(first.turns[0].events,vec![Event::Text("First response".into()),
            Event::Tool{id:"streamed-tool".into(),title:"Inspect model".into(),status:super::super::ToolStatus::Completed},Event::Ended]);
        let rejected=connection.submit(Command::Prompt(format!("x{}", "\u{0001}".repeat(super::super::MAX_PROMPT-1)))).unwrap();
        let unchanged=wait(&connection,|s|s.acknowledged==Some((rejected,false)));
        assert_eq!(unchanged.phase,Phase::Ready);
        assert_eq!(unchanged.turns.len(),1);
        assert_eq!(unchanged.turns[0].id,first_id);
        assert_eq!(unchanged.turns[0].completion,first.turns[0].completion);
        assert_eq!(unchanged.turns[0].events,first.turns[0].events);
        let second_id=connection.submit(Command::Prompt("second turn".into())).unwrap();
        wait(&connection,|s|s.phase==Phase::Prompting&&s.turns.last().is_some_and(|t|t.events.contains(&Event::PermissionDenied)));
        connection.submit(Command::Cancel).unwrap();
        let done=wait(&connection,|s|s.phase==Phase::Ready&&s.turns.len()==2);
        assert_eq!(done.turns[1].id,second_id);
        assert_eq!(done.turns[1].completion,Some(Completion{stop_reason:"cancelled".into(),locally_cancelled:true}));
        assert_eq!(done.turns[1].events,vec![Event::Text("Second response".into()),Event::PermissionDenied,Event::Ended]);
        let deadline=Instant::now()+Duration::from_secs(5);
        while !script.with_extension("complete").is_file(){
            assert!(Instant::now()<deadline,"Peer did not confirm cancellation and denial");
            thread::sleep(Duration::from_millis(10));
        }
        let pids:serde_json::Value=serde_json::from_slice(&std::fs::read(script.with_extension("launched")).unwrap()).unwrap();
        connection.disconnect();
        wait(&connection,|s|s.phase==Phase::Disconnected);
        drop(connection);
        for name in ["pid","helper"]{
            let pid=pids[name].as_u64().unwrap() as u32;
            let deadline=Instant::now()+Duration::from_secs(5);
            while !exited(pid){
                assert!(Instant::now()<deadline,"Peer process still running: {name}");
                thread::sleep(Duration::from_millis(10));
            }
        }
        assert!(!tmp.path().join("not-granted.txt").exists());
    }
}
