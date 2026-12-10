//! Actual import-free guest validation. No CAD callbacks, WASI or agent launch.
//! Each evaluation owns a fresh instance. Only the trusted build supplies WASM.
use serde_json::Value;
use std::{sync::mpsc,time::{Duration,Instant},thread};
use wasmtime::{Config,Engine,Instance,Module,Store,StoreLimitsBuilder,Trap};

const MEMORY:usize=256*1024*1024;
const RESULT_LIMIT:usize=2*1024*1024;
const FUEL:u64=10_000_000_000;
const DEADLINE:Duration=Duration::from_secs(15);

#[derive(Debug)]
pub struct ValidationFailure{
    pub message:String,
    pub progress:u32,
    pub resource:Option<&'static str>,
}
impl ValidationFailure{
    fn boundary(message:impl ToString)->Self{Self{message:message.to_string(),progress:0,resource:None}}
}
#[derive(Debug)]
pub struct Validation{
    pub ir:Value,
    pub memory_bytes:usize,
    pub fuel_used:u64,
    pub elapsed:Duration,
}

pub struct Validator{engine:Engine,module:Module}

impl Validator{
    pub fn new(guest:&[u8])->Result<Self,String>{
        if guest.is_empty()||guest.len()>128*1024*1024{return Err("Invalid trusted guest size".into());}
        let mut config=Config::new();
        config.consume_fuel(true).epoch_interruption(true).max_wasm_stack(16*1024*1024)
            .async_stack_size(32*1024*1024).wasm_multi_memory(false).wasm_memory64(false);
        let engine=Engine::new(&config).map_err(|e|e.to_string())?;
        let module=Module::new(&engine,guest).map_err(|e|e.to_string())?;
        if module.imports().next().is_some(){return Err("Guest imports are forbidden".into());}
        Ok(Self{engine,module})
    }

    pub fn validate(&mut self,source:&str)->Result<Validation,ValidationFailure>{
        self.validate_bounded(source,FUEL,DEADLINE)
    }

    fn validate_bounded(&mut self,source:&str,fuel:u64,timeout:Duration)->Result<Validation,ValidationFailure>{
        let started=Instant::now();
        if source.is_empty()||source.len()>crate::MODEL_SOURCE_LIMIT||source.contains('\0'){
            return Err(ValidationFailure::boundary("Invalid source size or encoding"));
        }
        let limits=StoreLimitsBuilder::new().memory_size(MEMORY).table_elements(10000)
            .instances(1).tables(1).memories(1).trap_on_grow_failure(true).build();
        let mut store=Store::new(&self.engine,limits);
        store.limiter(|limits|limits);
        store.set_fuel(fuel).map_err(ValidationFailure::boundary)?;
        store.set_epoch_deadline(1);
        store.epoch_deadline_trap();
        let (done,wait)=mpsc::channel();
        let engine=self.engine.clone();
        let watchdog=thread::Builder::new().name("wasm-validation-deadline".into()).spawn(move||{
            if matches!(wait.recv_timeout(timeout),Err(mpsc::RecvTimeoutError::Timeout)){engine.increment_epoch();}
        }).map_err(ValidationFailure::boundary)?;
        let result=(||{
            // Empty imports: no host functions, memory, or ambient authority.
            let instance=Instance::new(&mut store,&self.module,&[]).map_err(ValidationFailure::boundary)?;
            let memory=instance.get_memory(&mut store,"memory").ok_or_else(||ValidationFailure::boundary("Guest memory missing"))?;
            let reserve=instance.get_typed_func::<u32,u32>(&mut store,"reserve_source").map_err(ValidationFailure::boundary)?;
            let ptr=reserve.call(&mut store,source.len() as u32).map_err(ValidationFailure::boundary)? as usize;
            if ptr==0{return Err(ValidationFailure::boundary("Source reservation refused"));}
            memory.write(&mut store,ptr,source.as_bytes()).map_err(ValidationFailure::boundary)?;
            if reserve.call(&mut store,1).map_err(ValidationFailure::boundary)?!=0{
                return Err(ValidationFailure::boundary("Repeated reservation accepted"));
            }
            let progress=instance.get_typed_func::<(),u32>(&mut store,"progress_ptr").map_err(ValidationFailure::boundary)?
                .call(&mut store,()).map_err(ValidationFailure::boundary)? as usize;
            let run=instance.get_typed_func::<u32,u32>(&mut store,"validate_source").map_err(ValidationFailure::boundary)?;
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
                ValidationFailure{message:format!("{error:#}"),progress,resource}
            })?;
            let len=instance.get_typed_func::<(),u32>(&mut store,"result_len").map_err(ValidationFailure::boundary)?
                .call(&mut store,()).map_err(ValidationFailure::boundary)? as usize;
            let ptr=instance.get_typed_func::<(),u32>(&mut store,"result_ptr").map_err(ValidationFailure::boundary)?
                .call(&mut store,()).map_err(ValidationFailure::boundary)? as usize;
            if len==0||len>RESULT_LIMIT{return Err(ValidationFailure{message:format!("Guest status {status}; result unavailable or exceeds limit"),progress,resource:None});}
            let end=ptr.checked_add(len).filter(|end|*end<=memory.data_size(&store))
                .ok_or_else(||ValidationFailure::boundary("Guest result range invalid"))?;
            let bytes=&memory.data(&store)[ptr..end];
            if status!=0{
                return Err(ValidationFailure{message:String::from_utf8_lossy(bytes).into_owned(),progress,resource:None});
            }
            let ir:Value=serde_json::from_slice(bytes).map_err(ValidationFailure::boundary)?;
            if progress!=3||!ir.is_object()||!ir["objects"].is_array(){return Err(ValidationFailure::boundary("Invalid ModelIR response"));}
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
