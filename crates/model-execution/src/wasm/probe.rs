//! Test fixture only. This module has no CAD transport or document authority.
use super::{DEADLINE,EvaluationMode,FUEL,StoreState,ValidationFailure,Validator};
use serde_json::{Value,json};
use std::sync::{Arc,Mutex};
use std::time::{Duration,Instant};
use wasmtime::{Caller,Extern};

const REQUEST_LIMIT:usize=128*1024;
const REPLY_LIMIT:usize=64*1024;

#[cfg(feature="wasm-cad-fixture")]
type LiveFixture=Box<dyn FnOnce(&str,Value,Duration)->Result<Value,String>+Send>;

enum Reply {
    Synthetic(Value),
    #[cfg(feature="wasm-cad-fixture")]
    Live(Option<LiveFixture>),
}

pub(super) struct State{
    expected:Value,
    response:Reply,
    deadline:Instant,
    refuse:bool,
    attempts:usize,
    accepted:usize,
    denial:Option<String>,
    observed:Option<Value>,
}

pub struct ExecutionProbe(Validator);

#[derive(Debug)]
pub struct ProbeExecution{
    pub value:Value,
    pub memory_bytes:usize,
    pub fuel_used:u64,
    pub elapsed:Duration,
}

#[derive(Debug)]
pub struct ProbeObservation{
    pub result:Result<ProbeExecution,ValidationFailure>,
    pub attempts:usize,
    pub accepted:usize,
    pub observed:Option<Value>,
    pub denial:Option<String>,
}

impl ExecutionProbe{
    pub fn new(guest:&[u8])->Result<Self,String>{
        Ok(Self(Validator::compile(guest,true)?))
    }

    /// The only handler is a fixed response for one expected fixture command.
    /// No arbitrary callback, socket, document or other authority is accepted.
    pub fn execute(&mut self,source:&str,expected:Value,response:Value,refuse:bool)->ProbeObservation{
        self.run(source,expected,Reply::Synthetic(response),refuse)
    }

    /// The disposable CAD verification desktop only. No product feature enables
    /// this handler. It is called at most once and only after exact fixture matching.
    #[cfg(feature="wasm-cad-fixture")]
    pub fn execute_with_fixture(&mut self,source:&str,expected:Value,
        handler:impl FnOnce(&str,Value,Duration)->Result<Value,String>+Send+'static)->ProbeObservation{
        self.run(source,expected,Reply::Live(Some(Box::new(handler))),false)
    }

    fn run(&mut self,source:&str,expected:Value,response:Reply,refuse:bool)->ProbeObservation{
        let state=Arc::new(Mutex::new(State{
            expected,response,deadline:Instant::now()+DEADLINE,refuse,
            attempts:0,accepted:0,denial:None,observed:None,
        }));
        let result=self.0.evaluate(source,FUEL,DEADLINE,EvaluationMode::Probe(state.clone()));
        let state=state.lock().unwrap();
        let result=if let Some(message)=&state.denial{
            let progress=match &result{Ok(_)=>3,Err(error)=>error.progress};
            Err(ValidationFailure{message:message.clone(),progress,resource:None,model_error:false})
        }else{
            result.and_then(|result|{
                if state.accepted!=1{
                    return Err(ValidationFailure::boundary("Expected exactly one accepted fixture command"));
                }
                Ok(ProbeExecution{value:result.ir,memory_bytes:result.memory_bytes,
                    fuel_used:result.fuel_used,elapsed:result.elapsed})
            })
        };
        ProbeObservation{result,attempts:state.attempts,accepted:state.accepted,
            observed:state.observed.clone(),denial:state.denial.clone()}
    }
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

fn equal(actual:&Value,expected:&Value)->bool{
    match (actual,expected){
        (Value::Number(a),Value::Number(b))=>a==b||a.as_f64().zip(b.as_f64())
            .is_some_and(|(x,y)|x.abs()<=1000.0&&y.abs()<=1000.0&&x==y),
        (Value::Object(a),Value::Object(b))=>a.len()==b.len()&&a.iter()
            .all(|(k,v)|b.get(k).is_some_and(|e|equal(v,e))),
        (Value::Array(a),Value::Array(b))=>a.len()==b.len()&&a.iter().zip(b)
            .all(|(v,e)|equal(v,e)),
        _=>actual==expected,
    }
}

pub(super) fn dispatch(mut caller:Caller<'_,StoreState>,offset:i32,length:i32,
                        reply:i32,capacity:i32)->i32{
    let Some(state)=caller.data().probe.clone()else{return -1;};
    let mut state=state.lock().unwrap();
    state.attempts=state.attempts.saturating_add(1);
    let response=(||->Result<usize,String>{
        if state.denial.is_some(){return Err("Previous callback refused".into());}
        if state.attempts!=1{return Err("Unexpected repeated fixture command".into());}
        if Instant::now()>=state.deadline{return Err("Host callback deadline expired".into());}
        let memory=caller.get_export("memory").and_then(Extern::into_memory)
            .ok_or("Missing callback memory")?;
        let size=memory.data_size(&caller);
        let (input,output)=checked_buffers(offset,length,reply,capacity,size)?;
        let request:Value=serde_json::from_slice(&memory.data(&caller)[input])
            .map_err(|error|format!("Invalid callback JSON: {error}"))?;
        let object=request.as_object().ok_or("Expected callback object")?;
        if object.len()!=3||!object.contains_key("during_execution")
            ||!object.contains_key("command")||!object.contains_key("arguments"){
            return Err("Invalid callback envelope".into());
        }
        if request["during_execution"]!=true{return Err("Callback refused during model load".into());}
        let command=request["command"].as_str().ok_or("Invalid callback command")?;
        let arguments=request["arguments"].as_str().ok_or("Invalid callback arguments")?;
        let params:Value=serde_json::from_str(arguments)
            .map_err(|error|format!("Invalid callback arguments: {error}"))?;
        if !params.is_object(){return Err("Expected callback arguments object".into());}
        let observed=json!({"command":command,"params":params});
        state.observed=Some(observed.clone());
        if !equal(&observed,&state.expected){return Err("Unexpected fixture command".into());}
        if state.refuse{return Err("Synthetic host refusal".into());}
        #[cfg(feature="wasm-cad-fixture")]
        let deadline=state.deadline;
        let response=match &mut state.response{
            Reply::Synthetic(response)=>response.clone(),
            #[cfg(feature="wasm-cad-fixture")]
            Reply::Live(handler)=>{
                let handler=handler.take().ok_or("Live fixture already used")?;
                let left=deadline.saturating_duration_since(Instant::now());
                if left.is_zero(){return Err("Host callback deadline expired".into());}
                handler(command,observed["params"].clone(),left)?
            }
        };
        if !response.is_object(){return Err("Invalid fixture response".into());}
        let bytes=serde_json::to_vec(&response).map_err(|error|error.to_string())?;
        if bytes.is_empty()||bytes.len()>output.len(){
            return Err("Fixture response exceeds callback buffer".into());
        }
        if Instant::now()>=state.deadline{return Err("Host callback deadline expired".into());}
        memory.write(&mut caller,output.start,&bytes).map_err(|error|error.to_string())?;
        Ok(bytes.len())
    })();
    match response{
        Ok(size)=>{state.accepted+=1;size as i32}
        Err(error)=>{if state.denial.is_none(){state.denial=Some(error);} -1}
    }
}

#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn rejects_invalid_and_overlapping_guest_buffers(){
        assert_eq!(checked_buffers(8,4,12,4,16).unwrap(),(8..12,12..16));
        for (ptr,len,reply,cap,size) in [
            (-1,4,0,4,16),(0,-1,8,4,16),(0,0,8,4,16),
            (0,4,15,2,16),(0,8,7,4,16),(8,4,0,9,16),
            (0,(REQUEST_LIMIT+1) as i32,200000,4,300000),
            (0,4,8,(REPLY_LIMIT+1) as i32,100000),
        ]{
            assert!(checked_buffers(ptr,len,reply,cap,size).is_err(),
                "unexpected valid buffers: {ptr} {len} {reply} {cap} {size}");
        }
    }
}
