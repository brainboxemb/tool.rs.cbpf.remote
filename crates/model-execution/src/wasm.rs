//! Actual CBPF guest validation and bounded execution. No WASI or agent launch.
//! Each evaluation owns a fresh instance. Only the trusted build supplies WASM.
use serde_json::Value;
mod input;
use std::{sync::{mpsc,Arc,atomic::{AtomicBool,Ordering}},time::{Duration,Instant},thread};
use wasmtime::{Config,Engine,Instance,Module,Store,StoreLimits,StoreLimitsBuilder,Trap};

#[cfg(feature="wasm-execution")]
mod execution;
#[cfg(feature="wasm-execution")]
pub use execution::{Execution,ExecutionResult,ExecutionReport};
#[cfg(feature="embedded-wasm")]
mod embedded;
#[cfg(feature="wasm-execution-probe")]
mod probe;
#[cfg(feature="wasm-execution-probe")]
pub use probe::{ExecutionProbe,ProbeExecution,ProbeObservation};

enum EvaluationMode {
    Validate,
    #[cfg(feature="wasm-execution")]
    Execute(std::sync::Arc<std::sync::Mutex<execution::State>>),
    #[cfg(feature="wasm-execution")]
    ValidateExecutionGuest(std::sync::Arc<std::sync::Mutex<execution::State>>),
}

struct StoreState {
    limits:StoreLimits,
    #[cfg(feature="wasm-execution")]
    execution:Option<std::sync::Arc<std::sync::Mutex<execution::State>>>,
}

const MEMORY:usize=256*1024*1024;
const RESULT_LIMIT:usize=2*1024*1024;
const FUEL:u64=10_000_000_000;
const DEADLINE:Duration=Duration::from_secs(15);

#[derive(Debug)]
pub struct ValidationFailure{
    pub message:String,
    pub progress:u32,
    pub resource:Option<&'static str>,
    pub model_error:bool,
}
impl ValidationFailure{
    fn boundary(message:impl ToString)->Self{Self{message:message.to_string(),progress:0,resource:None,model_error:false}}
    fn cancelled(progress:u32)->Self{Self{message:"Model evaluation cancelled".into(),progress,resource:Some("Cancelled"),model_error:false}}
}
#[derive(Debug)]
pub struct Validation{
    pub ir:Value,
    pub memory_bytes:usize,
    pub fuel_used:u64,
    pub elapsed:Duration,
}

fn cancelled(flag:Option<&AtomicBool>)->bool{
    flag.is_some_and(|flag|flag.load(Ordering::Acquire))
}

// One watchdog per fresh store. Joining it before returning prevents a late
// epoch increment from interrupting the next evaluation on this engine.
fn watch_evaluation(engine:Engine,wait:mpsc::Receiver<()>,timeout:Duration,flag:Option<Arc<AtomicBool>>){
    let deadline=Instant::now()+timeout;
    loop{
        if cancelled(flag.as_deref()){
            engine.increment_epoch();
            return;
        }
        let remaining=deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero(){engine.increment_epoch();return;}
        let interval=if flag.is_some(){remaining.min(Duration::from_millis(10))}else{remaining};
        match wait.recv_timeout(interval){
            Ok(())|Err(mpsc::RecvTimeoutError::Disconnected)=>return,
            Err(mpsc::RecvTimeoutError::Timeout)=>{},
        }
    }
}

pub struct Validator{engine:Engine,module:Module}

impl Validator{
    pub fn new(guest:&[u8])->Result<Self,String>{
        Self::compile(guest,false)
    }

    fn compile(guest:&[u8],execution_probe:bool)->Result<Self,String>{
        if guest.is_empty()||guest.len()>128*1024*1024{return Err("Invalid trusted guest size".into());}
        let mut config=Config::new();
        config.consume_fuel(true).epoch_interruption(true).max_wasm_stack(16*1024*1024)
            .async_stack_size(32*1024*1024).wasm_multi_memory(false).wasm_memory64(false);
        let engine=Engine::new(&config).map_err(|e|e.to_string())?;
        let module=Module::new(&engine,guest).map_err(|e|e.to_string())?;
        if execution_probe {
            let imports:Vec<_>=module.imports().collect();
            if imports.len()!=1||imports[0].module()!="remote"||imports[0].name()!="command"{
                return Err("Execution probe requires exactly remote.command".into());
            }
            let wasmtime::ExternType::Func(signature)=imports[0].ty() else{
                return Err("Execution probe import must be a function".into());
            };
            if signature.params().count()!=4
                || !signature.params().all(|ty|matches!(ty,wasmtime::ValType::I32))
                || signature.results().count()!=1
                || !signature.results().all(|ty|matches!(ty,wasmtime::ValType::I32)){
                return Err("Invalid execution probe import signature".into());
            }
        }else if module.imports().next().is_some(){
            return Err("Guest imports are forbidden".into());
        }
        Ok(Self{engine,module})
    }

    pub fn validate(&mut self,source:&str)->Result<Validation,ValidationFailure>{
        self.validate_named("<model>",source)
    }

    pub fn validate_named(&mut self,filename:&str,source:&str)->Result<Validation,ValidationFailure>{
        self.evaluate(filename,source,FUEL,DEADLINE,EvaluationMode::Validate)
    }

    /// Actual CBPF model loading only. No raw IR or CAD access is returned.
    pub fn validate_model(&mut self,source:&str)->crate::ModelValidation{
        project_model_validation(self.validate(source))
    }

    fn evaluate(&mut self,filename:&str,source:&str,fuel:u64,timeout:Duration,mode:EvaluationMode)->Result<Validation,ValidationFailure>{
        self.evaluate_with_cancel(filename,source,fuel,timeout,mode,None)
    }

    fn evaluate_with_cancel(&mut self,filename:&str,source:&str,fuel:u64,timeout:Duration,mode:EvaluationMode,
                            flag:Option<Arc<AtomicBool>>)->Result<Validation,ValidationFailure>{
        let started=Instant::now();
        if cancelled(flag.as_deref()){return Err(ValidationFailure::cancelled(0));}
        let input=input::encode(filename,source).map_err(ValidationFailure::boundary)?;
        let limits=StoreLimitsBuilder::new().memory_size(MEMORY).table_elements(10000)
            .instances(1).tables(1).memories(1).trap_on_grow_failure(true).build();
        #[cfg(feature="wasm-execution")]
        let (execution,execute)=match mode{
            EvaluationMode::Validate=>(None,false),
            EvaluationMode::Execute(state)=>(Some(state),true),
            EvaluationMode::ValidateExecutionGuest(state)=>(Some(state),false),
        };
        #[cfg(feature="wasm-execution")]
        let link_command=execution.is_some();
        #[cfg(not(feature="wasm-execution"))]
        let execute={let _=mode; false};
        let mut store=Store::new(&self.engine,StoreState{
            limits,
            #[cfg(feature="wasm-execution")]
            execution,
        });
        store.limiter(|state|&mut state.limits);
        store.set_fuel(fuel).map_err(ValidationFailure::boundary)?;
        store.set_epoch_deadline(1);
        store.epoch_deadline_trap();
        let (done,wait)=mpsc::channel();
        let engine=self.engine.clone();
        let watchdog=thread::Builder::new().name("wasm-evaluation-watchdog".into())
            .spawn(move||watch_evaluation(engine,wait,timeout,flag))
            .map_err(ValidationFailure::boundary)?;
        let result=(||{
            // Ordinary validation always instantiates with no imports.
            // Validation of the execution guest links only a deny-only state.
            #[cfg(feature="wasm-execution")]
            let imports:Vec<wasmtime::Extern>=if link_command{
                vec![wasmtime::Func::wrap(&mut store,execution::dispatch).into()]
            }else{vec![]};
            #[cfg(not(feature="wasm-execution"))]
            let imports:Vec<wasmtime::Extern>=vec![];
            let instance=Instance::new(&mut store,&self.module,&imports).map_err(ValidationFailure::boundary)?;
            let memory=instance.get_memory(&mut store,"memory").ok_or_else(||ValidationFailure::boundary("Guest memory missing"))?;
            let reserve=instance.get_typed_func::<u32,u32>(&mut store,"reserve_source").map_err(ValidationFailure::boundary)?;
            let ptr=reserve.call(&mut store,input.len() as u32).map_err(ValidationFailure::boundary)? as usize;
            if ptr==0{return Err(ValidationFailure::boundary("Source reservation refused"));}
            memory.write(&mut store,ptr,&input).map_err(ValidationFailure::boundary)?;
            if reserve.call(&mut store,1).map_err(ValidationFailure::boundary)?!=0{
                return Err(ValidationFailure::boundary("Repeated reservation accepted"));
            }
            let progress=instance.get_typed_func::<(),u32>(&mut store,"progress_ptr").map_err(ValidationFailure::boundary)?
                .call(&mut store,()).map_err(ValidationFailure::boundary)? as usize;
            let entry=if execute{"execute_source"}else{"validate_source"};
            let run=instance.get_typed_func::<u32,u32>(&mut store,entry).map_err(ValidationFailure::boundary)?;
            let mut seed=[0;4];
            while seed==[0;4]{getrandom::fill(&mut seed).map_err(ValidationFailure::boundary)?;}
            let status=run.call(&mut store,u32::from_le_bytes(seed));
            let mut stage=[0;4];
            memory.read(&store,progress,&mut stage).map_err(ValidationFailure::boundary)?;
            let progress=u32::from_le_bytes(stage);
            let status=status.map_err(|error|{
                let resource=match error.downcast_ref::<Trap>(){
                    Some(Trap::OutOfFuel)=>Some("OutOfFuel"),
                    Some(Trap::Interrupt)=>Some("Interrupt"),
                    _=>None,
                };
                ValidationFailure{message:format!("{error:#}"),progress,resource,model_error:false}
            })?;
            let len=instance.get_typed_func::<(),u32>(&mut store,"result_len").map_err(ValidationFailure::boundary)?
                .call(&mut store,()).map_err(ValidationFailure::boundary)? as usize;
            let ptr=instance.get_typed_func::<(),u32>(&mut store,"result_ptr").map_err(ValidationFailure::boundary)?
                .call(&mut store,()).map_err(ValidationFailure::boundary)? as usize;
            if len==0||len>RESULT_LIMIT{return Err(ValidationFailure{message:format!("Guest status {status}; result unavailable or exceeds limit"),progress,resource:None,model_error:false});}
            let end=ptr.checked_add(len).filter(|end|*end<=memory.data_size(&store))
                .ok_or_else(||ValidationFailure::boundary("Guest result range invalid"))?;
            let bytes=&memory.data(&store)[ptr..end];
            if status!=0{
                return Err(ValidationFailure{message:String::from_utf8_lossy(bytes).into_owned(),progress,resource:None,model_error:status==1&&progress==2});
            }
            let ir:Value=serde_json::from_slice(bytes).map_err(ValidationFailure::boundary)?;
            let valid=if execute {
                ir["backend"]=="solidcraft"&&ir["bodies"].is_array()
            }else{
                ir["type"]=="model"&&ir["objects"].is_array()
            };
            if progress!=3||!ir.is_object()||!valid{
                return Err(ValidationFailure::boundary("Invalid guest response"));
            }
            let memory_bytes=memory.data_size(&store);
            if run.call(&mut store,1).map_err(ValidationFailure::boundary)?!=2{
                return Err(ValidationFailure::boundary("Guest accepted repeated validation"));
            }
            let fuel_used=fuel-store.get_fuel().map_err(ValidationFailure::boundary)?;
            Ok(Validation{ir,memory_bytes,fuel_used,elapsed:started.elapsed()})
        })();
        let _=done.send(());
        if watchdog.join().is_err(){return Err(ValidationFailure::boundary("Deadline worker failed"));}
        result
    }
}

fn project_model_validation(result:Result<Validation,ValidationFailure>)->crate::ModelValidation{
    use crate::ModelValidation;
    match result{
        Ok(_)=>ModelValidation::Valid,
        Err(error) if error.model_error=>ModelValidation::Invalid(error.message),
        Err(error)=>ModelValidation::Unavailable(error.message),
    }.bounded()
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    #[ignore="Requires the actual zero-import CBPF guest"]
    fn cancellation_interrupts_actual_model_and_recovers(){
        let guest=std::fs::read(std::env::var_os("CBPF_WASM_GUEST").unwrap()).unwrap();
        let mut validator=Validator::new(&guest).unwrap();
        let source="from cbpf import Cylinder\nmodel = Cylinder(d=40,h=5)";
        let first=validator.validate(source).unwrap();
        let delay=first.elapsed.saturating_mul(4).max(Duration::from_secs(2))
            .min(Duration::from_secs(5));
        let flag=Arc::new(AtomicBool::new(false));
        let signal=flag.clone();
        let cancel=thread::spawn(move||{
            thread::sleep(delay);
            signal.store(true,Ordering::Release);
        });
        let started=Instant::now();
        let result=validator.evaluate_with_cancel("<model>","from cbpf import Cylinder\nwhile True: pass",
            1_000_000_000_000,DEADLINE,EvaluationMode::Validate,Some(flag));
        cancel.join().unwrap();
        let elapsed=started.elapsed();
        let error=result.unwrap_err();
        assert_eq!(error.progress,2,"{}",error.message);
        // Inspect the actual Wasmtime trap, before the public execution API
        // projects the cancellation into its distinct result.
        assert_eq!(error.resource,Some("Interrupt"),"{}",error.message);
        assert!(elapsed<DEADLINE,"{elapsed:?}");
        let recovery=validator.validate(source).unwrap();
        assert_eq!(recovery.ir,first.ir);
        let evidence=json!({"resource":"Interrupt","progress":error.progress,
            "cancel_after_ms":delay.as_secs_f64()*1000.0,
            "elapsed_ms":elapsed.as_secs_f64()*1000.0,
            "recovery_ms":recovery.elapsed.as_secs_f64()*1000.0});
        println!("WASM_CANCEL_EVIDENCE {evidence}");
        if let Some(path)=std::env::var_os("CBPF_TEST_EVIDENCE"){
            std::fs::write(PathBuf::from(path).join("wasm-cancellation.json"),evidence.to_string()).unwrap();
        }
    }

    #[test]
    #[ignore="Requires the actual zero-import CBPF guest"]
    fn epoch_interrupts_actual_model_after_import(){
        let guest=std::fs::read(std::env::var_os("CBPF_WASM_GUEST").unwrap()).unwrap();
        let mut validator=Validator::new(&guest).unwrap();
        let source="from cbpf import Cylinder\nmodel = Cylinder(d=40,h=5)";
        let first=validator.validate(source).unwrap();
        let timeout=first.elapsed.saturating_mul(4).max(Duration::from_secs(2))
            .min(Duration::from_secs(10));
        let started=Instant::now();
        // Keep fuel well above the ordinary limit so the epoch watchdog, not
        // fuel exhaustion, must end this actual Python loop after CBPF import.
        let error=validator.evaluate("<model>","from cbpf import Cylinder\nwhile True: pass",
            1_000_000_000_000,timeout,EvaluationMode::Validate).unwrap_err();
        let elapsed=started.elapsed();
        assert_eq!(error.progress,2,"{}",error.message);
        assert_eq!(error.resource,Some("Interrupt"),"{}",error.message);
        assert!(elapsed<timeout+Duration::from_secs(3));
        let recovery=validator.validate(source).unwrap();
        assert_eq!(recovery.ir,first.ir);
        let evidence=json!({"resource":"Interrupt","progress":error.progress,
            "timeout_ms":timeout.as_secs_f64()*1000.0,
            "elapsed_ms":elapsed.as_secs_f64()*1000.0,
            "recovery_ms":recovery.elapsed.as_secs_f64()*1000.0});
        println!("WASM_EPOCH_EVIDENCE {evidence}");
        if let Some(path)=std::env::var_os("CBPF_TEST_EVIDENCE"){
            std::fs::write(PathBuf::from(path).join("wasm-epoch.json"),evidence.to_string()).unwrap();
        }
    }
}
