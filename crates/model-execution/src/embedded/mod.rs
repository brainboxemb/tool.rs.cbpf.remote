//! Direct RustPython compatibility proof; no GUI, transport or legacy Runtime.
//! Not yet a product runner: callback limits and cancellation require a separate qualification.

use rustpython_vm::{Interpreter, Settings, compiler::Mode};
use serde_json::Value;
use std::path::Path;
use std::time::Instant;

pub fn load_ir(root: &Path, filename: &str, source: &str) -> Result<Value, String> {
    let stdlib = rustpython_pylib::LIB_PATH.to_owned();
    let cbpf = root.join("src").to_str().ok_or("Non-UTF8 CBPF path")?.to_owned();
    let start = Instant::now();
    let interp = interpreter(vec![stdlib, cbpf], vec![]);
    interp.enter(|vm| {
        let scope = vm.new_scope_with_builtins();
        for (name, value) in [("model_source", source), ("model_filename", filename)] {
            scope.globals.set_item(name, vm.ctx.new_str(value).into(), vm)
                .map_err(|_| format!("Cannot set {name}"))?;
        }
        let script = "import encodings\nimport json\nfrom cbpf.forge import Forge\nresult = json.dumps(Forge().load_model(model_source, filename=model_filename).to_dict())";
        let code = vm.compile(script, Mode::Exec, "<cbpf-embedded-proof>")
            .map_err(|error| format!("Compile: {error:?}"))?;
        vm.run_code_obj(code, scope.clone()).map_err(|error| {
            let mut diagnostic = String::new();
            let _ = vm.write_exception(&mut diagnostic, &error);
            diagnostic
        })?;
        let result = scope.globals.get_item("result", vm).map_err(|_| "Missing IR result")?;
        let result = result.str(vm).map_err(|_| "Invalid IR result")?;
        let value: Value = serde_json::from_str(result.to_str().ok_or("Invalid UTF-8 IR")?)
            .map_err(|error| error.to_string())?;
        println!("RUSTPYTHON_LOAD_MS {}", start.elapsed().as_secs_f64()*1000.0);
        Ok(value)
    })
}

fn interpreter(paths: Vec<String>, argv: Vec<String>) -> Interpreter {
    // Fresh interpreter per request. Explicit source paths; never consult a system Python.
    let mut settings = Settings::default();
    settings.isolated = true;
    settings.ignore_environment = true;
    settings.install_signal_handlers = false;
    settings.import_site = false;
    settings.user_site_directory = false;
    settings.write_bytecode = false;
    // The source-path proof needs RustPython's filesystem importer. It is
    // trusted code; this is not a permission or isolation guarantee.
    settings.allow_external_library = true;
    settings.path_list = paths;
    settings.argv = argv;
    let builder = Interpreter::builder(settings);
    let native = rustpython_stdlib::stdlib_module_defs(&builder.ctx);
    builder.add_native_modules(&native).build()
}

/// Internal worker entry. The parent owns framing, timeouts and native commands.
pub fn callback_worker(stdlib: String, source: String) -> u32 {
    let script = include_str!("../python/callback.py");
    let interp = interpreter(vec![stdlib], vec!["cbpf-model-worker".into(), source]);
    interp.run(|vm| {
        let scope = vm.new_scope_with_builtins();
        let code = vm.compile(script, Mode::Exec, "<model-worker>")
            .map_err(|error| error.into_pyexception(vm, Some(script)))?;
        vm.run_code_obj(code, scope)?;
        Ok(())
    })
}
