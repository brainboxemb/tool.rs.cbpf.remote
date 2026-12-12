//! The one connection and one stage owned during synchronous model evaluation.
use super::{document::{NewDocument,scoped_callback},operations::validate_callback};
use cbpf_remote_control::Connection;
use serde_json::Value;
use std::sync::atomic::{AtomicBool,Ordering};
use std::time::{Duration,Instant};

pub(super) struct CadRun{
    pub(super) client:Connection,
    pub(super) target:Option<NewDocument>,
    pub(super) creation_attempted:bool,
    pub(super) native_calls:usize,
    pub(super) native_duration:Duration,
}

impl CadRun{
    pub(super) fn new(client:Connection)->Self{
        Self{client,target:None,creation_attempted:false,native_calls:0,native_duration:Duration::ZERO}
    }

    pub(super) fn dispatch(&mut self,name:&str,params:&Value,left:Duration,deadline:Instant,
                           stop:&AtomicBool)->Result<Value,String>{
        if stop.load(Ordering::Acquire){return Err("Worker stopping".into());}
        validate_callback(name,params)?;
        let callback_deadline=deadline.min(Instant::now()+left);
        if self.target.is_none(){
            self.creation_attempted=true;
            self.target=Some(NewDocument::create(&mut self.client,callback_deadline,stop)?);
        }
        let document=&self.target.as_ref().unwrap().id;
        let clock=Instant::now();
        let reply=scoped_callback(&mut self.client,name,params.clone(),document,callback_deadline,stop)?;
        self.native_duration+=clock.elapsed();
        self.native_calls+=1;
        Ok(reply)
    }
}
