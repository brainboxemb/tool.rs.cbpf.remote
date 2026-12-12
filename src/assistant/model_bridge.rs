//! Bounded transport-to-owner authoring bridge; no listener or process authority.
// Adapted from the previous Forge CAD Remote src/mcp_bridge.rs (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
use super::model_access::{ModelGrant,MAX_MODEL_JSON,NAMES};
use crate::document::{Editor,validation::ValidationService};
use serde_json::Value;
use std::{marker::PhantomData,rc::Rc,sync::{Arc,atomic::{AtomicBool,AtomicU64,Ordering},mpsc::{self,Receiver,SyncSender,TrySendError,TryRecvError}},time::{Duration,Instant}};

const CAPACITY:usize=8;
const MAX_TOOL_BYTES:usize=64;
const MAX_WAIT:Duration=Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeError { Disabled, Full, Expired, Closed, Invalid, Rejected, Cancelled }

pub type CallResult = Result<Value, BridgeError>;

/// Single-writer (UI owner) atomic grant state. Readers take one coherent
/// generation/flags snapshot; no cross-thread mutex is needed for revocation.
#[derive(Default)]
struct State(AtomicU64);
impl State{
    const ENABLED:u64=1;
    const CLOSED:u64=2;
    fn check(&self,generation:u64)->Result<(),BridgeError>{
        let value=self.0.load(Ordering::Acquire);
        if value&Self::CLOSED!=0{return Err(BridgeError::Closed);}
        if value&Self::ENABLED==0||value>>2!=generation{return Err(BridgeError::Disabled);}
        Ok(())
    }
    fn enable(&self)->Result<u64,BridgeError>{
        let value=self.0.load(Ordering::Acquire);
        if value&Self::CLOSED!=0{return Err(BridgeError::Closed);}
        self.0.store(value|Self::ENABLED,Ordering::Release);
        Ok(value>>2)
    }
    fn revoke(&self)->Result<(),BridgeError>{
        let value=self.0.load(Ordering::Acquire);
        if value&Self::CLOSED!=0{return Err(BridgeError::Closed);}
        let generation=value>>2;
        if generation==u64::MAX>>2{
            self.close();return Err(BridgeError::Closed);
        }
        self.0.store((generation+1)<<2,Ordering::Release);
        Ok(())
    }
    fn close(&self){
        let value=self.0.load(Ordering::Acquire);
        self.0.store((value&!Self::ENABLED)|Self::CLOSED,Ordering::Release);
    }
}

struct Request {
    generation: u64,
    deadline: Instant,
    kind: Kind,
    reply: SyncSender<CallResult>,
    cancelled: Arc<AtomicBool>,
}
enum Kind { Catalogue, Call(String, Value) }

/// A transport holds a handle for exactly one grant. It cannot renew that grant.
#[derive(Clone)]
pub struct ModelClient {
    generation: u64,
    state: Arc<State>,
    sender: SyncSender<Request>,
}

pub struct PendingCall {
    deadline: Instant,
    generation: u64,
    state: Arc<State>,
    cancelled: Arc<AtomicBool>,
    receiver: Receiver<CallResult>,
}

impl PendingCall {
    pub fn wait(self) -> CallResult {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() { return Err(BridgeError::Expired); }
        self.state.check(self.generation)?;
        match self.receiver.recv_timeout(remaining) {
            Ok(result) if Instant::now() < self.deadline => {
                self.deliver(result)
            },
            Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => Err(BridgeError::Expired),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(BridgeError::Closed),
        }
    }

    /// Nonblocking receive for an async transport. Dropping the handle cancels
    /// undispatched work; never keep a blocking worker alive after disconnect.
    pub fn try_wait(&self) -> Option<CallResult> {
        if Instant::now() >= self.deadline { return Some(Err(BridgeError::Expired)); }
        if let Err(error)=self.state.check(self.generation){return Some(Err(error));}
        match self.receiver.try_recv() {
            Ok(result) => Some(self.deliver(result)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(BridgeError::Closed)),
        }
    }

    fn deliver(&self, result: CallResult) -> CallResult {
        if Instant::now() >= self.deadline { return Err(BridgeError::Expired); }
        self.state.check(self.generation)?;
        result
    }
}

impl Drop for PendingCall {
    fn drop(&mut self) { self.cancelled.store(true, Ordering::Release); }
}

impl ModelClient {
    pub fn catalogue(&self, timeout: Duration) -> Result<PendingCall, BridgeError> {
        self.submit(Kind::Catalogue, timeout)
    }

    pub fn call(&self, name: &str, arguments: Value, timeout: Duration) -> Result<PendingCall, BridgeError> {
        if !NAMES.contains(&name) {return Err(BridgeError::Rejected);}
        if name.len() > MAX_TOOL_BYTES || arguments.to_string().len() > MAX_MODEL_JSON {
            return Err(BridgeError::Invalid);
        }
        self.submit(Kind::Call(name.to_owned(), arguments), timeout)
    }

    fn submit(&self, kind: Kind, timeout: Duration) -> Result<PendingCall, BridgeError> {
        if timeout.is_zero() || timeout > MAX_WAIT { return Err(BridgeError::Invalid); }
        let deadline = Instant::now() + timeout;
        let (reply, receiver) = mpsc::sync_channel(1);
        self.state.check(self.generation)?;
        let cancelled = Arc::new(AtomicBool::new(false));
        let request = Request { generation:self.generation, deadline, kind, reply, cancelled:cancelled.clone() };
        match self.sender.try_send(request) {
            Ok(()) => Ok(PendingCall {deadline, receiver, generation:self.generation,state:self.state.clone(),cancelled}),
            Err(TrySendError::Full(_)) => Err(BridgeError::Full),
            Err(TrySendError::Disconnected(_)) => Err(BridgeError::Closed),
        }
    }
}


/// Created and kept by the UI thread; deliberately !Send and !Sync.
pub struct ModelOwner {
    state:Arc<State>,
    sender:SyncSender<Request>,
    receiver:Receiver<Request>,
    grant:Option<ModelGrant>,
    _owner:PhantomData<Rc<()>>,
}
impl Default for ModelOwner {
    fn default()->Self{
        let (sender,receiver)=mpsc::sync_channel(CAPACITY);
        Self{state:Arc::new(State::default()),sender,receiver,grant:None,_owner:PhantomData}
    }
}
impl ModelOwner {
    /// Explicit local action only. Never called by the transport.
    pub fn enable(&mut self,editor:&Editor)->Result<ModelClient,BridgeError>{
        self.disable()?;
        let generation=self.state.enable()?;
        self.grant=Some(ModelGrant::new(editor));
        Ok(ModelClient{generation,state:self.state.clone(),sender:self.sender.clone()})
    }
    pub fn disable(&mut self)->Result<(),BridgeError>{
        if let Some(mut grant)=self.grant.take(){grant.revoke();}
        let result=self.state.revoke();
        self.reject_queued(BridgeError::Disabled);
        result
    }
    pub fn close(&mut self){
        if let Some(mut grant)=self.grant.take(){grant.revoke();}
        self.state.close();
        self.reject_queued(BridgeError::Closed);
    }
    fn reject_queued(&self,error:BridgeError){
        // A producer can race revocation. Late requests still fail the generation check.
        for _ in 0..CAPACITY{
            let Ok(request)=self.receiver.try_recv()else{break;};
            let _=request.reply.try_send(Err(error));
        }
    }

    /// Nonblocking owner dispatch. Only the trusted workbench supplies the guard
    /// and validation service. Preserve the existing editor undo/redo path.
    /// A mutation that committed before expiry or disconnect is not rolled back.
    pub fn poll(&mut self,editor:&mut Editor,ctx:&eframe::egui::Context,blocked:bool,
        validation:Option<&mut ValidationService>)->bool{
        let Ok(request)=self.receiver.try_recv()else{return false;};
        let result=(||{
            if request.cancelled.load(Ordering::Acquire){return Err(BridgeError::Cancelled);}
            if Instant::now()>=request.deadline{return Err(BridgeError::Expired);}
            self.state.check(request.generation)?;
            let grant=self.grant.as_mut().ok_or(BridgeError::Disabled)?;
            match &request.kind{
                Kind::Catalogue=>grant.catalogue().map_err(|_|BridgeError::Rejected),
                Kind::Call(name,args)=>grant.call_with_update(name,args,editor,blocked,validation,
                    |editor,id,revision,source|editor.update_agent_model_with_history(ctx,id,revision,source))
                    .map_err(|_|BridgeError::Rejected),
            }
        })();
        let _=request.reply.try_send(result);
        true
    }
}
impl Drop for ModelOwner{fn drop(&mut self){self.close();}}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    use cbpf_remote_model_execution::ModelValidation;
    const WAIT:Duration=Duration::from_secs(2);

    fn call(owner:&mut ModelOwner,client:&ModelClient,editor:&mut Editor,ctx:&eframe::egui::Context,
        name:&str,args:Value,blocked:bool,validation:Option<&mut ValidationService>)->CallResult{
        let pending=client.call(name,args,WAIT)?;
        assert!(owner.poll(editor,ctx,blocked,validation));
        pending.wait()
    }

    #[test]
    fn exact_owner_scope_and_validation(){
        let mut editor=Editor::default();
        editor.set_text("private".into());
        let private=editor.active_id();
        editor.new_buffer().unwrap();
        editor.set_text("shared".into());
        let shared=editor.active_id();
        let ctx=eframe::egui::Context::default();
        let mut owner=ModelOwner::default();
        let client=owner.enable(&editor).unwrap();
        let catalogue=client.catalogue(WAIT).unwrap();
        assert!(catalogue.try_wait().is_none());
        assert!(owner.poll(&mut editor,&ctx,false,None));
        let tools=catalogue.wait().unwrap();
        assert_eq!(tools["tools"].as_array().unwrap().len(),NAMES.len());
        let args=json!({"name":"Created","source":"model = 1","request_id":"r1"});
        let created=call(&mut owner,&client,&mut editor,&ctx,"model_create",args.clone(),false,None).unwrap();
        assert_eq!(editor.active_id(),shared);
        assert_eq!(call(&mut owner,&client,&mut editor,&ctx,"model_create",args,false,None).unwrap(),created);
        let id=created["model_id"].clone();
        let revision=created["revision"].clone();
        let update=json!({"model_id":id,"revision":revision,"source":"model = 2"});
        assert_eq!(call(&mut owner,&client,&mut editor,&ctx,"model_update",update.clone(),true,None),Err(BridgeError::Rejected));
        let updated=call(&mut owner,&client,&mut editor,&ctx,"model_update",update.clone(),false,None).unwrap();
        assert_eq!(call(&mut owner,&client,&mut editor,&ctx,"model_update",update,false,None),Err(BridgeError::Rejected));
        assert_eq!(call(&mut owner,&client,&mut editor,&ctx,"model_read",json!({"model_id":format!("model-{private}")}),false,None),Err(BridgeError::Rejected));
        let read=call(&mut owner,&client,&mut editor,&ctx,"model_read",json!({"model_id":id}),false,None).unwrap();
        assert_eq!(read["source"],"model = 2");
        assert_eq!(editor.active_id(),shared);
        let mut service=ValidationService::spawn(|source|{assert_eq!(source,"model = 2");ModelValidation::Valid}).unwrap();
        let deadline=Instant::now()+WAIT;
        loop {
            let result=call(&mut owner,&client,&mut editor,&ctx,"model_validate",json!({"model_id":id,"revision":updated["revision"]}),false,Some(&mut service)).unwrap();
            assert_eq!(result["cad_executed"],false);
            if result["status"]=="valid"{break;}
            assert!(Instant::now()<deadline,"validation did not finish: {result}");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(editor.tabs().iter().find(|t|t.id()==private).unwrap().text(),"private");
    }

    #[test]
    fn bounded_queue_expiry_and_revocation(){
        let mut editor=Editor::default();
        let ctx=eframe::egui::Context::default();
        let mut owner=ModelOwner::default();
        let client=owner.enable(&editor).unwrap();
        assert!(matches!(client.call("run",json!({}),WAIT),Err(BridgeError::Rejected)));
        assert!(matches!(client.call("model_create",json!({"source":"x".repeat(MAX_MODEL_JSON)}),WAIT),Err(BridgeError::Invalid)));
        assert!(matches!(client.catalogue(Duration::ZERO),Err(BridgeError::Invalid)));
        let pending:Vec<_>=(0..CAPACITY).map(|_|client.catalogue(WAIT).unwrap()).collect();
        assert!(matches!(client.catalogue(WAIT),Err(BridgeError::Full)));
        for p in pending{assert!(owner.poll(&mut editor,&ctx,false,None));assert!(p.wait().is_ok());}
        let args=json!({"name":"No edit","source":"x","request_id":"r1"});
        let dropped=client.call("model_create",args.clone(),WAIT).unwrap();
        drop(dropped);
        assert!(owner.poll(&mut editor,&ctx,false,None));
        let expired=client.call("model_create",args.clone(),Duration::from_millis(1)).unwrap();
        std::thread::sleep(Duration::from_millis(10));
        assert!(owner.poll(&mut editor,&ctx,false,None));
        assert_eq!(expired.wait(),Err(BridgeError::Expired));
        let queued=client.call("model_create",args.clone(),WAIT).unwrap();
        let next=owner.enable(&editor).unwrap();
        assert_eq!(queued.wait(),Err(BridgeError::Disabled));
        assert!(matches!(client.catalogue(WAIT),Err(BridgeError::Disabled)));
        // Simulate a producer delayed after admission by revocation.
        let (reply,receiver)=mpsc::sync_channel(1);
        assert!(client.sender.try_send(Request{generation:client.generation,deadline:Instant::now()+WAIT,
            kind:Kind::Call("model_create".into(),args),reply,cancelled:Arc::new(AtomicBool::new(false))}).is_ok());
        assert!(owner.poll(&mut editor,&ctx,false,None));
        assert_eq!(receiver.try_recv().unwrap(),Err(BridgeError::Disabled));
        assert_eq!(editor.tab_count(),1);
        let queued=next.catalogue(WAIT).unwrap();
        owner.close();
        assert_eq!(queued.wait(),Err(BridgeError::Closed));
        assert!(owner.enable(&editor).is_err());
    }
}
