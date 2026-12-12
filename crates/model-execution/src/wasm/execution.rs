//! Bounded guest command transport. The trusted caller owns CAD authorization.
// No knowledge of model shape, command order, document identity or CAD schemas.
use super::{DEADLINE,EvaluationMode,FUEL,StoreState,Validation,ValidationFailure,Validator,cancelled,project_model_validation};
use crate::parse_bounded_json;
use serde_json::Value;
use std::panic::{catch_unwind,AssertUnwindSafe};
use std::sync::{Arc,Mutex,atomic::AtomicBool};
use std::time::{Duration,Instant};
use wasmtime::{Caller,Extern};

const REQUEST_LIMIT:usize=128*1024;
const REPLY_LIMIT:usize=64*1024;
const MAX_CALLS:usize=1024;
const MAX_EXCHANGE:usize=16*1024*1024;
const MAX_DEPTH:usize=32;
const OUTPUT_CHARS:usize=4096;
const OUTPUT_MARKER:&str="\n[output truncated]";

type Handler=Box<dyn FnMut(&str,Value,Duration)->Result<Value,String>+Send>;

pub(super) struct State{
    handler:Handler,
    cancellation:Option<Arc<AtomicBool>>,
    deadline:Instant,
    attempts:usize,
    accepted:usize,
    denial:Option<String>,
    request_bytes:usize,
    reply_bytes:usize,
}

pub struct Execution(Validator);

#[derive(Debug)]
pub struct ExecutionResult{
    pub value:Value,
    pub diagnostic:String,
    pub diagnostic_truncated:bool,
    pub memory_bytes:usize,
    pub fuel_used:u64,
    pub elapsed:Duration,
}

#[derive(Debug)]
pub struct ExecutionReport{
    pub result:Result<ExecutionResult,ValidationFailure>,
    pub attempts:usize,
    pub accepted:usize,
    pub denial:Option<String>,
    pub request_bytes:usize,
    pub reply_bytes:usize,
}

impl Execution{
    /// The caller must supply the trusted, version-matched execution guest.
    pub fn new(guest:&[u8])->Result<Self,String>{
        Ok(Self(Validator::compile(guest,true)?))
    }

    /// Trusted reference validation; no CAD handler can be supplied.
    pub fn validate_ir(&mut self,source:&str)->Result<Validation,ValidationFailure>{
        self.validate_named_ir("<model>",source)
    }

    pub fn validate_named_ir(&mut self,filename:&str,source:&str)->Result<Validation,ValidationFailure>{
        let state=Arc::new(Mutex::new(State::new(|_,_,_|Err("CAD access is forbidden during validation".into()),None)));
        let result=self.0.evaluate(filename,source,FUEL,DEADLINE,EvaluationMode::ValidateExecutionGuest(state.clone()));
        let state=state.lock().expect("callback state");
        if state.attempts!=0||state.denial.is_some(){
            return Err(ValidationFailure::boundary("CAD access is forbidden during validation"));
        }
        result
    }

    pub fn validate_model(&mut self,source:&str)->crate::ModelValidation{
        self.validate_named_model("<model>",source)
    }

    pub fn validate_named_model(&mut self,filename:&str,source:&str)->crate::ModelValidation{
        project_model_validation(self.validate_named_ir(filename,source))
    }

    /// The trusted handler must authorize every command and bound native I/O
    /// to the remaining deadline. The epoch cannot interrupt a blocking handler.
    /// No command sequence or CAD policy is encoded here.
    pub fn run(&mut self,source:&str,handler:impl FnMut(&str,Value,Duration)->Result<Value,String>+Send+'static)
        ->ExecutionReport{
        self.run_with_cancel("<model>",source,None,handler)
    }

    /// The trusted owner supplies a fresh flag for this evaluation only.
    /// Setting it interrupts guest CPU work, not a blocking host callback.
    pub fn run_cancellable(&mut self,source:&str,flag:Arc<AtomicBool>,
        handler:impl FnMut(&str,Value,Duration)->Result<Value,String>+Send+'static)->ExecutionReport{
        self.run_named_cancellable("<model>",source,flag,handler)
    }

    pub fn run_named_cancellable(&mut self,filename:&str,source:&str,flag:Arc<AtomicBool>,
        handler:impl FnMut(&str,Value,Duration)->Result<Value,String>+Send+'static)->ExecutionReport{
        self.run_with_cancel(filename,source,Some(flag),handler)
    }

    fn run_with_cancel(&mut self,filename:&str,source:&str,flag:Option<Arc<AtomicBool>>,
        handler:impl FnMut(&str,Value,Duration)->Result<Value,String>+Send+'static)->ExecutionReport{
        let state=Arc::new(Mutex::new(State::new(handler,flag.clone())));
        let result=self.0.evaluate_with_cancel(filename,source,FUEL,DEADLINE,EvaluationMode::Execute(state.clone()),flag.clone());
        let state=state.lock().expect("callback state");
        let result=if cancelled(flag.as_deref()){
            let progress=match &result{Ok(_)=>3,Err(error)=>error.progress};
            Err(ValidationFailure::cancelled(progress))
        }else if let Some(message)=&state.denial{
            let progress=match &result{Ok(_)=>3,Err(error)=>error.progress};
            Err(ValidationFailure{message:message.clone(),progress,resource:None,model_error:false})
        }else{
            result.and_then(project_execution)
        };
        ExecutionReport{result,attempts:state.attempts,accepted:state.accepted,
            denial:state.denial.clone(),request_bytes:state.request_bytes,reply_bytes:state.reply_bytes}
    }
}

fn project_execution(result:Validation)->Result<ExecutionResult,ValidationFailure>{
    let mut value=result.ir;
    let invalid=||ValidationFailure::boundary("Invalid guest diagnostic");
    let object=value.as_object_mut().ok_or_else(invalid)?;
    let diagnostic=object.remove("diagnostic").and_then(|v|match v{
        Value::String(s)=>Some(s),_=>None,
    }).ok_or_else(invalid)?;
    let diagnostic_truncated=object.remove("diagnostic_truncated")
        .and_then(|v|v.as_bool()).ok_or_else(invalid)?;
    let valid=if diagnostic_truncated{
        diagnostic.strip_suffix(OUTPUT_MARKER)
            .is_some_and(|text|text.chars().count()==OUTPUT_CHARS)
    }else{
        diagnostic.chars().count()<=OUTPUT_CHARS
    };
    if !valid{return Err(invalid());}
    Ok(ExecutionResult{value,diagnostic,diagnostic_truncated,memory_bytes:result.memory_bytes,
        fuel_used:result.fuel_used,elapsed:result.elapsed})
}

fn range(offset:i32,length:i32,limit:usize,memory:usize)->Result<std::ops::Range<usize>,String>{
    let offset=offset as u32 as usize;
    let length=length as u32 as usize;
    if length==0||length>limit{return Err("Invalid callback buffer length".into());}
    let end=offset.checked_add(length).filter(|end|*end<=memory)
        .ok_or("Callback buffer outside guest memory")?;
    Ok(offset..end)
}

fn checked_buffers(offset:i32,length:i32,reply:i32,capacity:i32,memory:usize)
    ->Result<(std::ops::Range<usize>,std::ops::Range<usize>),String>{
    let input=range(offset,length,REQUEST_LIMIT,memory)?;
    let output=range(reply,capacity,REPLY_LIMIT,memory)?;
    if input.start<output.end&&output.start<input.end{
        return Err("Overlapping callback buffers".into());
    }
    Ok((input,output))
}

fn decode_request(bytes:&[u8])->Result<(String,Value),String>{
    let request=parse_bounded_json(bytes,REQUEST_LIMIT,MAX_DEPTH)
        .map_err(|_|"Invalid callback JSON")?;
    let object=request.as_object().ok_or("Expected callback object")?;
    if object.len()!=3||!object.contains_key("during_execution")
        ||!object.contains_key("command")||!object.contains_key("arguments"){
        return Err("Invalid callback envelope".into());
    }
    if request["during_execution"]!=true{return Err("Callback refused during model load".into());}
    let command=request["command"].as_str().ok_or("Invalid callback command")?;
    if command.is_empty()||command.len()>64||
        !command.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b)){
        return Err("Invalid callback command token".into());
    }
    let arguments=request["arguments"].as_str().ok_or("Invalid callback arguments")?;
    let params=parse_bounded_json(arguments.as_bytes(),REQUEST_LIMIT,MAX_DEPTH)
        .map_err(|_|"Invalid callback arguments JSON")?;
    if !params.is_object(){return Err("Expected callback arguments object".into());}
    Ok((command.to_owned(),params))
}

impl State{
    fn new(handler:impl FnMut(&str,Value,Duration)->Result<Value,String>+Send+'static,
           cancellation:Option<Arc<AtomicBool>>)->Self{
        Self{handler:Box::new(handler),cancellation,deadline:Instant::now()+DEADLINE,
            attempts:0,accepted:0,denial:None,request_bytes:0,reply_bytes:0}
    }

    fn begin_attempt(&mut self)->Result<(),String>{
        self.attempts=self.attempts.saturating_add(1);
        if self.denial.is_some(){return Err("Previous callback refused".into());}
        self.check_cancellation()?;
        if self.attempts>MAX_CALLS{return Err("Host callback count limit exceeded".into());}
        if Instant::now()>=self.deadline{return Err("Host callback deadline expired".into());}
        Ok(())
    }

    fn check_cancellation(&self)->Result<(),String>{
        if cancelled(self.cancellation.as_deref()){Err("Model evaluation cancelled".into())}else{Ok(())}
    }

    fn charge(&mut self,bytes:usize,reply:bool)->Result<(),String>{
        if self.request_bytes.checked_add(self.reply_bytes).and_then(|n|n.checked_add(bytes))
            .is_none_or(|n|n>MAX_EXCHANGE){
            return Err("Host callback exchange limit exceeded".into());
        }
        if reply{self.reply_bytes+=bytes;}else{self.request_bytes+=bytes;}
        Ok(())
    }

    fn handle(&mut self,request:&[u8],capacity:usize)->Result<Vec<u8>,String>{
        self.charge(request.len(),false)?;
        let (command,params)=decode_request(request)?;
        let left=self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero(){return Err("Host callback deadline expired".into());}
        self.check_cancellation()?;
        let response=catch_unwind(AssertUnwindSafe(||(self.handler)(&command,params,left)));
        self.check_cancellation()?;
        let response=response.map_err(|_|"Host callback panicked".to_owned())??;
        if !response.is_object(){return Err("Invalid host response".into());}
        let bytes=serde_json::to_vec(&response).map_err(|error|error.to_string())?;
        if bytes.is_empty()||bytes.len()>capacity{
            return Err("Host response exceeds callback buffer".into());
        }
        self.charge(bytes.len(),true)?;
        if Instant::now()>=self.deadline{return Err("Host callback deadline expired".into());}
        Ok(bytes)
    }

    fn refuse(&mut self,error:String){
        if self.denial.is_none(){self.denial=Some(error);}
    }
}

pub(super) fn dispatch(mut caller:Caller<'_,StoreState>,offset:i32,length:i32,
                        reply:i32,capacity:i32)->i32{
    let Some(state)=caller.data().execution.clone()else{return -1;};
    let mut state=state.lock().expect("callback state");
    let response=(||->Result<usize,String>{
        state.begin_attempt()?;
        let memory=caller.get_export("memory").and_then(Extern::into_memory)
            .ok_or("Missing callback memory")?;
        let size=memory.data_size(&caller);
        let (input,output)=checked_buffers(offset,length,reply,capacity,size)?;
        let bytes=state.handle(&memory.data(&caller)[input],output.len())?;
        state.check_cancellation()?;
        memory.write(&mut caller,output.start,&bytes).map_err(|error|error.to_string())?;
        Ok(bytes.len())
    })();
    match response{
        Ok(size)=>{state.accepted+=1;size as i32}
        Err(error)=>{state.refuse(error);-1}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;

    fn state(handler:impl FnMut(&str,Value,Duration)->Result<Value,String>+Send+'static)->State{
        State::new(handler,None)
    }

    #[test]
    fn guest_output_is_separate_and_strictly_bounded(){
        let project=|ir|project_execution(Validation{ir,memory_bytes:0,fuel_used:0,elapsed:Duration::ZERO});
        let exact="🧰".repeat(OUTPUT_CHARS);
        for (text,truncated) in [(String::new(),false),(exact.clone(),false),
                                (exact.clone()+OUTPUT_MARKER,true)]{
            let result=project(json!({"backend":"solidcraft","bodies":[],
                "diagnostic":text,"diagnostic_truncated":truncated})).unwrap();
            assert_eq!(result.diagnostic,text);
            assert_eq!(result.diagnostic_truncated,truncated);
            assert_eq!(result.value,json!({"backend":"solidcraft","bodies":[]}));
        }
        for bad in [
            json!({"diagnostic_truncated":false}),
            json!({"diagnostic":3,"diagnostic_truncated":false}),
            json!({"diagnostic":"","diagnostic_truncated":"false"}),
            json!({"diagnostic":exact.clone()+"x","diagnostic_truncated":false}),
            json!({"diagnostic":exact.clone(),"diagnostic_truncated":true}),
            json!({"diagnostic":OUTPUT_MARKER,"diagnostic_truncated":true}),
            json!({"diagnostic":exact.clone()+"x"+OUTPUT_MARKER,"diagnostic_truncated":true}),
        ]{
            assert!(project(bad).unwrap_err().message.contains("Invalid guest diagnostic"));
        }
    }

    #[test]
    fn cancelled_callback_is_not_dispatched_or_accepted(){
        use std::sync::atomic::Ordering;
        let flag=Arc::new(AtomicBool::new(true));
        let mut s=state(|_,_,_|panic!("cancelled callback reached handler"));
        s.cancellation=Some(flag);
        assert_eq!(s.begin_attempt().unwrap_err(),"Model evaluation cancelled");

        let flag=Arc::new(AtomicBool::new(false));
        let signal=flag.clone();
        let mut s=state(move|_,_,_|{
            signal.store(true,Ordering::Release);
            Ok(json!({"ok":true}))
        });
        s.cancellation=Some(flag);
        s.begin_attempt().unwrap();
        let raw=br#"{"during_execution":true,"command":"x","arguments":"{}"}"#;
        let error=s.handle(raw,REPLY_LIMIT).unwrap_err();
        assert_eq!(error,"Model evaluation cancelled");
        s.refuse(error);
        assert_eq!(s.accepted,0);
        assert!(s.begin_attempt().is_err());
    }

    #[test]
    fn rejects_invalid_and_overlapping_guest_buffers(){
        assert_eq!(checked_buffers(8,4,12,4,16).unwrap(),(8..12,12..16));
        for (ptr,len,reply,cap,size) in [
            (-1,4,0,4,16),(0,-1,8,4,16),(0,0,8,4,16),
            (0,4,15,2,16),(0,8,7,4,16),(8,4,0,9,16),
            (0,(REQUEST_LIMIT+1) as i32,200000,4,300000),
            (0,4,8,(REPLY_LIMIT+1) as i32,100000),
        ]{
            assert!(checked_buffers(ptr,len,reply,cap,size).is_err());
        }
    }

    #[test]
    fn strict_envelope_and_inner_arguments_are_checked_before_handler(){
        for raw in [
            br#"{"during_execution":true,"command":"x","command":"y","arguments":"{}"}"#.as_slice(),
            br#"{"during_execution":true,"command":"x","arguments":"{\"a\":1,\"a\":2}"}"#,
            br#"{"during_execution":false,"command":"x","arguments":"{}"}"#,
            br#"{"during_execution":true,"command":"../ x","arguments":"{}"}"#,
            br#"{"during_execution":true,"command":"x","arguments":"[]"}"#,
        ]{
            let mut s=state(|_,_,_|panic!("invalid request reached handler"));
            s.begin_attempt().unwrap();
            let error=s.handle(raw,REPLY_LIMIT).unwrap_err();
            assert_ne!(error,"Host callback panicked","invalid request reached handler");
        }
        let mut s=state(|command,params,left|{
            assert_eq!(command,"new.command");assert_eq!(params,json!({"x":1}));
            assert!(!left.is_zero());Ok(json!({"ok":true}))
        });
        let raw=br#"{"during_execution":true,"command":"new.command","arguments":"{\"x\":1}"}"#;
        s.begin_attempt().unwrap();
        assert_eq!(s.handle(raw,REPLY_LIMIT).unwrap(),br#"{"ok":true}"#);
        assert_eq!(s.request_bytes,raw.len());
        assert_eq!(s.reply_bytes,11);
    }

    #[test]
    fn count_traffic_deadline_and_panic_are_bounded(){
        let mut s=state(|_,_,_|panic!("must not dispatch"));
        s.attempts=MAX_CALLS;
        let error=s.begin_attempt().unwrap_err();
        assert!(error.contains("count"));
        s.refuse(error.clone());
        assert!(s.begin_attempt().is_err());
        s.refuse("later failure".into());
        assert_eq!(s.denial.as_deref(),Some(error.as_str()));
        let mut s=state(|_,_,_|panic!("must not dispatch"));
        s.request_bytes=MAX_EXCHANGE;
        assert!(s.handle(b"{}",REPLY_LIMIT).unwrap_err().contains("exchange"));
        let mut s=state(|_,_,_|panic!("fixture panic"));
        s.begin_attempt().unwrap();
        let raw=br#"{"during_execution":true,"command":"x","arguments":"{}"}"#;
        assert_eq!(s.handle(raw,REPLY_LIMIT).unwrap_err(),"Host callback panicked");
        s.deadline=Instant::now();
        assert!(s.begin_attempt().unwrap_err().contains("deadline"));
    }
}
