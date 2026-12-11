//! Session-specific bounded owner bridge for the local testing MCP server.
// Adapted from the existing ModelOwner and former Remote read bridge.
use serde_json::{Value,json};
use std::{marker::PhantomData,rc::Rc,sync::{Arc,atomic::{AtomicBool,Ordering},
    mpsc::{self,Receiver,SyncSender,TryRecvError,TrySendError}},time::{Duration,Instant}};

const CAPACITY:usize=8;
const MAX_WAIT:Duration=Duration::from_secs(5);
const MAX_REPLY:usize=1024*1024;

/// This is deliberately separate from the Assistant grant. The initial local
/// test session cannot access source/files, execute a model or apply parameters.
const TOOLS:[(&str,&str,&str);7]=[
    ("connection_status","connection.status","Read current connection state and pending action ID."),
    ("connection_connect","connection.connect","Submit Connect using the endpoint selected locally."),
    ("connection_check","connection.check","Submit a read-only check of the selected connection."),
    ("connection_disconnect","connection.disconnect","Submit Disconnect."),
    ("communication_list","communication.list","Read retained communication metadata."),
    ("parameters_list","parameters.list","Read confirmed parameters of the current source result."),
    ("run_result","run.result","Read the retained model result for the current source."),
];

pub(super) fn catalogue()->Value {
    json!({"tools":TOOLS.iter().map(|(name,_,description)|json!({
        "name":name,"description":description,
        "inputSchema":{"type":"object","properties":{},"additionalProperties":false}
    })).collect::<Vec<_>>()})
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Error { Revoked, Invalid, Full, Closed, Expired, Cancelled, Refused }

type Reply=Result<Value,Error>;
enum Kind { Catalogue, Call(&'static str,Value) }
struct Request {
    kind:Kind,deadline:Instant,cancelled:Arc<AtomicBool>,reply:SyncSender<Reply>,
}

#[derive(Clone)]
pub(super) struct TestClient {
    active:Arc<AtomicBool>,
    sender:SyncSender<Request>,
}

pub(super) struct PendingCall {
    active:Arc<AtomicBool>,
    cancelled:Arc<AtomicBool>,
    deadline:Instant,
    receiver:Receiver<Reply>,
}

impl PendingCall {
    pub(super) fn try_wait(&self)->Option<Reply> {
        if !self.active.load(Ordering::Acquire) { return Some(Err(Error::Revoked)); }
        if Instant::now()>=self.deadline {return Some(Err(Error::Expired));}
        match self.receiver.try_recv() {
            Ok(reply)=>{
                if !self.active.load(Ordering::Acquire){Some(Err(Error::Revoked))}
                else if Instant::now()>=self.deadline{Some(Err(Error::Expired))}
                else{Some(reply)}
            }
            Err(TryRecvError::Empty)=>None,
            Err(TryRecvError::Disconnected)=>Some(Err(Error::Closed)),
        }
    }
}

impl Drop for PendingCall {
    fn drop(&mut self){self.cancelled.store(true,Ordering::Release);}
}

impl TestClient {
    pub(super) fn catalogue(&self,timeout:Duration)->Result<PendingCall,Error> {
        self.submit(Kind::Catalogue,timeout)
    }

    pub(super) fn call(&self,name:&str,args:Value,timeout:Duration)->Result<PendingCall,Error>{
        let (_,command,_)=TOOLS.iter().find(|(tool,_,_)|*tool==name).ok_or(Error::Invalid)?;
        if !args.as_object().is_some_and(|object|object.is_empty()) {return Err(Error::Invalid);}
        self.submit(Kind::Call(*command,args),timeout)
    }

    fn submit(&self,kind:Kind,timeout:Duration)->Result<PendingCall,Error> {
        if timeout.is_zero()||timeout>MAX_WAIT{return Err(Error::Invalid);}
        if !self.active.load(Ordering::Acquire){return Err(Error::Revoked);}
        let deadline=Instant::now()+timeout;
        let cancelled=Arc::new(AtomicBool::new(false));
        let (reply,receiver)=mpsc::sync_channel(1);
        let request=Request{kind,deadline,cancelled:cancelled.clone(),reply};
        match self.sender.try_send(request){
            Ok(())=>Ok(PendingCall{active:self.active.clone(),cancelled,deadline,receiver}),
            Err(TrySendError::Full(_))=>Err(Error::Full),
            Err(TrySendError::Disconnected(_))=>Err(Error::Closed),
        }
    }
}

/// A fresh channel per local grant prevents old handles from being re-enabled.
/// Only the workbench thread may dispatch the submitted command.
pub(super) struct TestOwner {
    active:Arc<AtomicBool>,receiver:Receiver<Request>,_owner:PhantomData<Rc<()>>,
}

impl TestOwner {
    pub(super) fn new()->(Self,TestClient){
        let (sender,receiver)=mpsc::sync_channel(CAPACITY);
        let active=Arc::new(AtomicBool::new(true));
        (Self{active:active.clone(),receiver,_owner:PhantomData},TestClient{active,sender})
    }

    pub(super) fn revoke(&mut self){
        self.active.store(false,Ordering::Release);
        for _ in 0..CAPACITY{
            let Ok(request)=self.receiver.try_recv()else{break;};
            let _=request.reply.try_send(Err(Error::Revoked));
        }
    }

    pub(super) fn poll(&mut self,mut dispatch:impl FnMut(&str,&Value)->Result<Value,String>)->bool {
        let Ok(request)=self.receiver.try_recv()else{return false;};
        let result=if !self.active.load(Ordering::Acquire){Err(Error::Revoked)}
            else if request.cancelled.load(Ordering::Acquire){Err(Error::Cancelled)}
            else if Instant::now()>=request.deadline{Err(Error::Expired)}
            else{match &request.kind{
                Kind::Catalogue=>Ok(catalogue()),
                Kind::Call(command,args)=>dispatch(command,args).map_err(|_|Error::Refused).and_then(|value|{
                    if value.to_string().len()>MAX_REPLY {Err(Error::Refused)}else{Ok(value)}
                }),
            }};
        // A command already submitted to the application worker is not rolled back
        // if its MCP client disconnects before receiving the action ID.
        let _=request.reply.try_send(result);
        true
    }
}
impl Drop for TestOwner{fn drop(&mut self){self.revoke();}}

#[cfg(test)]
mod tests{
    use super::*;
    const WAIT:Duration=Duration::from_secs(2);

    #[test]
    fn exact_tools_and_shared_command_mapping(){
        let (mut owner,client)=TestOwner::new();
        let pending=client.catalogue(WAIT).unwrap();
        assert!(owner.poll(|_,_|panic!("catalogue must not dispatch")));
        assert_eq!(pending.try_wait().unwrap().unwrap(),catalogue());
        for (tool,command,_) in TOOLS{
            let pending=client.call(tool,json!({}),WAIT).unwrap();
            assert!(pending.try_wait().is_none());
            assert!(owner.poll(|name,args|{
                assert_eq!(name,command);
                assert_eq!(args,&json!({}));
                Ok(json!({"observed":true}))
            }));
            assert_eq!(pending.try_wait(),Some(Ok(json!({"observed":true}))));
        }
        for name in ["model_run","parameters_apply","editor_open","engine_execute","connection.connect"]{
            assert!(matches!(client.call(name,json!({}),WAIT),Err(Error::Invalid)));
        }
        assert!(matches!(client.call("connection_connect",json!({"port":1234}),WAIT),Err(Error::Invalid)));
    }

    #[test]
    fn bounded_queue_cancellation_and_revocation(){
        let (mut owner,client)=TestOwner::new();
        let dropped=client.call("connection_connect",json!({}),WAIT).unwrap();
        drop(dropped);
        assert!(owner.poll(|_,_|panic!("cancelled command dispatched")));
        let mut pending=Vec::new();
        for _ in 0..CAPACITY{pending.push(client.catalogue(WAIT).unwrap());}
        assert!(matches!(client.catalogue(WAIT),Err(Error::Full)));
        owner.revoke();
        for request in pending{assert_eq!(request.try_wait(),Some(Err(Error::Revoked)));}
        assert!(matches!(client.catalogue(WAIT),Err(Error::Revoked)));
        let (_next,next_client)=TestOwner::new();
        assert!(next_client.catalogue(WAIT).is_ok());
        assert!(matches!(client.catalogue(WAIT),Err(Error::Revoked)));
    }
}
