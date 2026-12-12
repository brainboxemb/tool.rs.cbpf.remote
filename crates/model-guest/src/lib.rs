//! One-shot, capability-free CBPF validation in WebAssembly linear memory.
#[cfg(not(all(target_arch="wasm32",target_os="unknown")))]
compile_error!("Build model-guest for wasm32-unknown-unknown");

use rustpython_vm::{Interpreter,Settings,compiler::Mode};
use std::cell::{Cell,RefCell};
use std::sync::atomic::{AtomicU32,Ordering};

#[cfg(feature="execution-test")]
mod command;

mod input;
const RESULT_LIMIT:usize=2*1024*1024;
static PROGRESS:AtomicU32=AtomicU32::new(0);
thread_local!{
    static SOURCE:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
    static RESULT:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
    static RESERVED:Cell<bool>=const{Cell::new(false)};
    static USED:Cell<bool>=const{Cell::new(false)};
}

// The host checks all offsets against this instance's exported memory.
#[unsafe(no_mangle)]
pub extern "C" fn reserve_source(len:u32)->u32{
    if len==0||len as usize>input::MAX_INPUT||USED.with(Cell::get)||RESERVED.with(|r|r.replace(true)){return 0;}
    SOURCE.with(|source|{
        let mut source=source.borrow_mut();
        source.resize(len as usize,0);
        source.as_mut_ptr() as u32
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn progress_ptr()->u32{&PROGRESS as *const AtomicU32 as u32}
#[unsafe(no_mangle)]
pub extern "C" fn result_ptr()->u32{RESULT.with(|r|r.borrow().as_ptr() as u32)}
#[unsafe(no_mangle)]
pub extern "C" fn result_len()->u32{RESULT.with(|r|r.borrow().len() as u32)}

fn store(text:String,status:u32)->u32{
    if text.len()>RESULT_LIMIT{return 3;}
    RESULT.with(|r|*r.borrow_mut()=text.into_bytes());
    status
}

#[unsafe(no_mangle)]
pub extern "C" fn validate_source(seed:u32)->u32{
    evaluate(seed,false)
}

#[cfg(feature="execution-test")]
#[unsafe(no_mangle)]
pub extern "C" fn execute_source(seed:u32)->u32{
    evaluate(seed,true)
}

fn evaluate(seed:u32,execute:bool)->u32{
    if seed==0||!RESERVED.with(Cell::get)||USED.with(|u|u.replace(true)){return 2;}
    let bytes=SOURCE.with(|s|std::mem::take(&mut *s.borrow_mut()));
    let Some((filename,source))=input::decode(&bytes)else{return 2;};
    let mut settings=Settings::default();
    settings.hash_seed=Some(seed);
    settings.isolated=true;
    settings.ignore_environment=true;
    settings.install_signal_handlers=false;
    settings.import_site=false;
    settings.user_site_directory=false;
    settings.write_bytecode=false;
    settings.allow_external_library=false;
    settings.path_list.clear();
    let builder=Interpreter::builder(settings);
    #[cfg(feature="execution-test")]
    let builder={
        let module=command::_remote_command::module_def(&builder.ctx);
        builder.add_native_module(module)
    };
    let native=rustpython_stdlib::stdlib_module_defs(&builder.ctx);
    builder.add_native_modules(&native)
        .add_frozen_modules(rustpython_pylib::FROZEN_STDLIB)
        .add_frozen_modules(include!(concat!(env!("OUT_DIR"), "/portable.rs")))
        .add_frozen_modules(rustpython_vm::py_freeze!(dir="../../../vendor/cbpf/src"))
        .build().enter(|vm|{
            PROGRESS.store(1,Ordering::Relaxed);
            let scope=vm.new_scope_with_builtins();
            if scope.globals.set_item("source",vm.ctx.new_str(source.to_owned()).into(),vm).is_err(){return 2;}
            if scope.globals.set_item("filename",vm.ctx.new_str(filename.to_owned()).into(),vm).is_err(){return 2;}
            let prelude=include_str!("setup.py");
            let Ok(code)=vm.compile(prelude,Mode::Exec,"<validation setup>")else{return 2;};
            if let Err(error)=vm.run_code_obj(code,scope.clone()){
                let mut detail=String::new();
                let _=vm.write_exception(&mut detail,&error);
                return store(detail,2);
            }
            PROGRESS.store(2,Ordering::Relaxed);
            let script=if execute {
                "model = Forge().load_model(source, filename=filename)"
            }else{
                "result = json.dumps(Forge().load_model(source, filename=filename).to_dict(), allow_nan=False)"
            };
            let Ok(code)=vm.compile(script,Mode::Exec,"<model load>")else{return 2;};
            if let Err(error)=vm.run_code_obj(code,scope.clone()){
                let mut detail=String::new();
                let _=vm.write_exception(&mut detail,&error);
                return store(detail,1);
            }
            #[cfg(feature="execution-test")]
            if execute {
                let script=include_str!("execute.py");
                let Ok(code)=vm.compile(script,Mode::Exec,"<backend execution>")else{return 2;};
                // This flag describes the trusted guest wrapper's phase. It does
                // not grant a CAD capability or replace host-side checks.
                let result=command::during_execution(||vm.run_code_obj(code,scope.clone()));
                if let Err(error)=result{
                    let mut detail=String::new();
                    let _=vm.write_exception(&mut detail,&error);
                    return store(detail,1);
                }
            }
            let Ok(value)=scope.globals.get_item("result",vm)else{return 2;};
            let Ok(text)=value.str(vm)else{return 2;};
            let Some(text)=text.to_str()else{return 2;};
            PROGRESS.store(3,Ordering::Relaxed);
            store(text.to_owned(),0)
        })
}
