//! Fixed test fixtures over the generic command transport. No CAD policy.
use super::{Execution,ExecutionResult,ValidationFailure};
use serde_json::{Value,json};
use std::sync::{Arc,Mutex};
#[cfg(feature="wasm-cad-fixture")]
use std::time::Duration;

#[cfg(feature="wasm-cad-fixture")]
type LiveFixture=Box<dyn FnOnce(&str,Value,Duration)->Result<Value,String>+Send>;

enum Reply {
    Synthetic(Value),
    #[cfg(feature="wasm-cad-fixture")]
    Live(Option<LiveFixture>),
}

pub struct ExecutionProbe(Execution);
pub type ProbeExecution=ExecutionResult;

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
        Ok(Self(Execution::new(guest)?))
    }

    /// Retain the immutable compiled module for subsequent fixture groups.
    /// Evaluation creates a new Store and callback state for every call.
    #[cfg(feature="wasm-cad-fixture")]
    pub fn into_execution(self)->Execution{self.0}

    pub fn execute(&mut self,source:&str,expected:Value,response:Value,refuse:bool)->ProbeObservation{
        self.run(source,expected,Reply::Synthetic(response),refuse)
    }

    /// The disposable CAD verification desktop only. The wrapper checks one
    /// expected fixture command; the underlying runtime has no such policy.
    #[cfg(feature="wasm-cad-fixture")]
    pub fn execute_with_fixture(&mut self,source:&str,expected:Value,
        handler:impl FnOnce(&str,Value,Duration)->Result<Value,String>+Send+'static)->ProbeObservation{
        self.run(source,expected,Reply::Live(Some(Box::new(handler))),false)
    }

    fn run(&mut self,source:&str,expected:Value,mut response:Reply,refuse:bool)->ProbeObservation{
        let observed=Arc::new(Mutex::new(None));
        let capture=observed.clone();
        let mut called=false;
        let report=self.0.run(source,move|command,params,_left|{
            if called{return Err("Unexpected repeated fixture command".into());}
            called=true;
            let request=json!({"command":command,"params":params});
            *capture.lock().expect("fixture observation")=Some(request.clone());
            if !equal(&request,&expected){return Err("Unexpected fixture command".into());}
            if refuse{return Err("Synthetic host refusal".into());}
            match &mut response{
                Reply::Synthetic(response)=>Ok(response.clone()),
                #[cfg(feature="wasm-cad-fixture")]
                Reply::Live(handler)=>{
                    let handler=handler.take().ok_or("Live fixture already used")?;
                    handler(command,request["params"].clone(),_left)
                },
            }
        });
        let result=report.result.and_then(|result|{
            if report.accepted!=1{
                return Err(ValidationFailure::boundary("Expected exactly one accepted fixture command"));
            }
            Ok(result)
        });
        let observed=observed.lock().expect("fixture observation").clone();
        ProbeObservation{result,attempts:report.attempts,accepted:report.accepted,
            observed,denial:report.denial}
    }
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

