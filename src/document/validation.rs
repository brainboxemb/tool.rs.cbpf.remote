//! Revision-bound validation scheduler adapted from the previous Remote (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
// No source store, interpreter or CAD client in the document owner.
use super::Editor;
use cbpf_remote_model_execution::ModelValidation;
use serde_json::{Value,json};
use std::collections::BTreeMap;
use std::sync::mpsc::{self,Receiver,SyncSender,TryRecvError,TrySendError};
use std::thread;

const MAX_ENTRIES:usize=64;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Key{id:u64,revision:u64}
struct Job{key:Key,source:String}
struct Completion{key:Key,outcome:ModelValidation}
enum State{Pending,Checking,Finished(ModelValidation)}
struct Entry{key:Key,state:State}

pub(crate) struct ValidationService{
    entries:BTreeMap<u64,Entry>,
    in_flight:Option<Key>,
    requests:SyncSender<Job>,
    replies:Receiver<Completion>,
    available:bool,
}

impl ValidationService{
    /// The actual adapter owns the isolated validator on this worker. No
    /// caller or fallback runs native Python. Deterministic owner tests inject outcomes.
    pub(crate) fn spawn(mut validate:impl FnMut(&str)->ModelValidation+Send+'static)->Result<Self,String>{
        let (requests,jobs)=mpsc::sync_channel::<Job>(1);
        let (results,replies)=mpsc::sync_channel::<Completion>(1);
        thread::Builder::new().name("cbpf-validation".into()).stack_size(32*1024*1024)
            .spawn(move||{
                while let Ok(job)=jobs.recv(){
                    let outcome=validate(&job.source).bounded();
                    if results.send(Completion{key:job.key,outcome}).is_err(){break;}
                }
            }).map_err(|error|error.to_string())?;
        Ok(Self{entries:BTreeMap::new(),in_flight:None,requests,replies,available:true})
    }

    pub(crate) fn request(&mut self,editor:&Editor,id:u64,revision:u64)->Result<Value,String>{
        let tab=editor.tabs().iter().find(|tab|tab.id()==id).ok_or("Unknown model")?;
        if tab.revision()!=revision||revision==u64::MAX{return Err("Stale model revision".into());}
        let key=Key{id,revision};
        self.poll(editor);
        if tab.text().trim().is_empty(){return Ok(observation(key,"empty",None));}
        if !self.entries.contains_key(&id){
            if !self.available{return Ok(unavailable(id,revision));}
            if self.entries.len()>=MAX_ENTRIES{return Err("Validation entry limit reached".into());}
            self.entries.insert(id,Entry{key,state:State::Pending});
        }
        self.poll(editor);
        Ok(self.entries.get(&id).map(|entry|match &entry.state{
            State::Pending=>observation(key,"pending",None),
            State::Checking=>observation(key,"checking",None),
            State::Finished(outcome)=>observation(key,"finished",Some(outcome)),
        }).unwrap_or_else(||unavailable(id,revision)))
    }

    /// The owner never blocks. It retains only current revision observations;
    /// in-flight work may finish but a stale result is discarded.
    fn poll(&mut self,editor:&Editor){
        self.entries.retain(|id,entry|editor.tabs().iter().any(|tab|
            tab.id()==*id&&tab.revision()==entry.key.revision));
        match self.replies.try_recv(){
            Ok(reply)=>{
                if self.in_flight==Some(reply.key){
                    self.in_flight=None;
                    if let Some(entry)=self.entries.get_mut(&reply.key.id).filter(|e|e.key==reply.key){
                        entry.state=State::Finished(reply.outcome);
                    }
                }
            }
            Err(TryRecvError::Disconnected)=>self.disconnect(),
            Err(TryRecvError::Empty)=>{}
        }
        if !self.available||self.in_flight.is_some(){return;}
        let Some(key)=self.entries.values().find(|entry|matches!(entry.state,State::Pending)).map(|entry|entry.key)
            else{return;};
        let Some(tab)=editor.tabs().iter().find(|tab|tab.id()==key.id&&tab.revision()==key.revision)
            else{return;};
        match self.requests.try_send(Job{key,source:tab.text().to_owned()}){
            Ok(())=>{
                self.in_flight=Some(key);
                self.entries.get_mut(&key.id).expect("pending entry").state=State::Checking;
            }
            Err(TrySendError::Full(_))=>{}
            Err(TrySendError::Disconnected(_))=>self.disconnect(),
        }
    }

    fn disconnect(&mut self){
        self.available=false;
        self.in_flight=None;
        self.entries.retain(|_,entry|matches!(entry.state,State::Finished(_)));
    }
}

pub(crate) fn unavailable(id:u64,revision:u64)->Value{
    observation(Key{id,revision},"unavailable",None)
}

fn observation(key:Key,status:&str,outcome:Option<&ModelValidation>)->Value{
    let (status,stage,diagnostics,message)=match outcome{
        Some(ModelValidation::Valid)=>("valid",Some("model"),json!([]),None),
        Some(ModelValidation::Invalid(message))=>("invalid",Some("model"),
            json!([{"code":"MODEL_LOAD","message":message,"line":null,"column":null}]),None),
        Some(ModelValidation::Unavailable(message))=>("unavailable",Some("model"),json!([]),Some(message.as_str())),
        None=>(status,if matches!(status,"pending"|"checking"){Some("model")}else{None},json!([]),None),
    };
    json!({"model_id":format!("model-{}",key.id),"revision":key.revision,"status":status,
        "stage":stage,"diagnostics":diagnostics,"message":message,"cad_executed":false})
}

#[cfg(test)]
mod tests{
    use super::*;
    fn harness()->(ValidationService,Receiver<Job>,SyncSender<Completion>){
        let (requests,jobs)=mpsc::sync_channel(1);
        let (results,replies)=mpsc::sync_channel(1);
        (ValidationService{entries:BTreeMap::new(),in_flight:None,requests,replies,available:true},jobs,results)
    }

    #[test]
    fn exact_revision_polls_once_and_stale_completion_is_discarded(){
        let mut editor=Editor::default();
        editor.set_text("old invalid".into());
        let id=editor.active_id();
        let old=editor.tabs()[0].revision();
        let (mut service,jobs,results)=harness();
        assert_eq!(service.request(&editor,id,old).unwrap()["status"],"checking");
        let first=jobs.try_recv().unwrap();
        assert_eq!(first.source,"old invalid");
        assert_eq!(service.request(&editor,id,old).unwrap()["status"],"checking");
        assert!(jobs.try_recv().is_err());
        editor.set_text("new valid".into());
        let current=editor.tabs()[0].revision();
        assert!(service.request(&editor,id,old).is_err());
        assert_eq!(service.request(&editor,id,current).unwrap()["status"],"pending");
        results.send(Completion{key:first.key,outcome:ModelValidation::Invalid("old diagnostic".into())}).unwrap();
        assert_eq!(service.request(&editor,id,current).unwrap()["status"],"checking");
        let second=jobs.try_recv().unwrap();
        assert_eq!(second.source,"new valid");
        results.send(Completion{key:second.key,outcome:ModelValidation::Valid}).unwrap();
        let result=service.request(&editor,id,current).unwrap();
        assert_eq!(result["status"],"valid");
        assert_eq!(result["stage"],"model");
        assert_eq!(result["cad_executed"],false);
        assert!(result["diagnostics"].as_array().unwrap().is_empty());
        assert_eq!(service.request(&editor,id,current).unwrap(),result);
        assert!(jobs.try_recv().is_err());
        editor.close_tab(id,true).unwrap();
        assert!(service.request(&editor,id,current).is_err());
    }

    #[test]
    fn worker_disconnect_is_unavailable_not_valid(){
        let mut editor=Editor::default();
        let id=editor.active_id();
        let (mut service,jobs,results)=harness();
        assert_eq!(service.request(&editor,id,0).unwrap()["status"],"empty");
        editor.set_text("model = 1".into());
        let revision=editor.tabs()[0].revision();
        assert_eq!(service.request(&editor,id,revision).unwrap()["status"],"checking");
        let _job=jobs.try_recv().unwrap();
        drop(jobs);drop(results);
        assert_eq!(service.request(&editor,id,revision).unwrap()["status"],"unavailable");
        assert_eq!(service.request(&editor,id,revision).unwrap()["cad_executed"],false);
    }
}
