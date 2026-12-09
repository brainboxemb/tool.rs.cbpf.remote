//! Execute model source using the linked RustPython VM and frozen libraries.

use rustpython_vm::{Interpreter, Settings, compiler::Mode};

fn interpreter(source: String) -> Interpreter {
    let mut settings = Settings::default();
    settings.isolated = true;
    settings.ignore_environment = true;
    settings.install_signal_handlers = false;
    settings.import_site = false;
    settings.user_site_directory = false;
    settings.write_bytecode = false;
    settings.safe_path = true;
    settings.allow_external_library = true;
    settings.argv = vec!["cbpf-remote".into(), source];
    let builder = Interpreter::builder(settings);
    let native = rustpython_stdlib::stdlib_module_defs(&builder.ctx);
    builder.add_native_modules(&native)
        .add_frozen_modules(rustpython_pylib::FROZEN_STDLIB)
        .add_frozen_modules(rustpython_vm::py_freeze!(dir = "../../../../vendor/cbpf/src"))
        .build()
}

/// Internal mode of the same application executable. The parent owns CAD.
pub fn frozen_worker(source: String) -> u32 {
    let script = include_str!("../python/callback.py");
    interpreter(source).run(|vm| {
        let scope = vm.new_scope_with_builtins();
        let code = vm.compile(script, Mode::Exec, "<model-execution>")
            .map_err(|error| error.into_pyexception(vm, Some(script)))?;
        vm.run_code_obj(code, scope)?;
        Ok(())
    })
}
