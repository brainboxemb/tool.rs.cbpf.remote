#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod assistant;
mod cli;
mod connection;
mod document;
mod gui;
mod explorer;
mod project;
mod model_run;
mod parameters;
mod reference;
mod verification;

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argument = std::env::args().nth(1);
    // Internal mode is the same executable, with redirected streams and no GUI.
    // The parent application retains the CAD connection and supervises this run.
    if argument.as_deref() == Some("--internal-model") {
        if std::env::args().nth(2).is_some() { std::process::exit(2); }
        let source = match cbpf_remote_model_execution::read_worker_source(std::io::stdin().lock()) {
            Ok(source) => source,
            Err(error) => { eprintln!("Initial model source: {error}"); std::process::exit(2); }
        };
        let thread = std::thread::Builder::new().stack_size(32 * 1024 * 1024)
            .spawn(move || cbpf_remote_model_execution::embedded::frozen_worker(source));
        let code = thread.and_then(|worker| worker.join().map_err(|_| std::io::Error::other("Interpreter thread failed")))
            .unwrap_or(1);
        std::process::exit(code as i32);
    }
    if argument.as_deref() == Some("--solidcraft-discover-check") {
        if std::env::args().nth(2).is_some() { return Err("Unexpected discovery argument".into()); }
        println!("{}", cli::check_once(connection::discover()?)?);
        return Ok(());
    }
    if argument.as_deref() == Some("--validate-model") {
        let path = PathBuf::from(std::env::args_os().nth(2).ok_or("Missing model file")?);
        if std::env::args_os().nth(3).is_some() { return Err("Unexpected validation argument".into()); }
        let result = match model_run::read_source_file(&path) {
            Ok(source) => match cbpf_remote_model_execution::wasm::Execution::embedded() {
                Ok(mut execution) => execution.validate_model(&source),
                Err(message) => cbpf_remote_model_execution::ModelValidation::Unavailable(message).bounded(),
            },
            Err(message) => cbpf_remote_model_execution::ModelValidation::Unavailable(message).bounded(),
        };
        use cbpf_remote_model_execution::ModelValidation;
        let (status, diagnostic, exit) = match result {
            ModelValidation::Valid => ("valid", None, 0),
            ModelValidation::Invalid(message) => ("invalid", Some(message), 1),
            ModelValidation::Unavailable(message) => ("unavailable", Some(message), 2),
        };
        println!("{}", serde_json::json!({"status":status,"diagnostic":diagnostic,"cad_executed":false}));
        if exit != 0 { std::process::exit(exit); }
        return Ok(());
    }
    if argument.as_deref() == Some("--hello") {
        println!("Hello, world!");
        return Ok(());
    }

    #[cfg(any(target_os="linux",windows))]
    if matches!(argument.as_deref(), Some("--gui-assistant-smoke" | "--gui-assistant-model-smoke")) {
        let mut args = std::env::args().skip(2);
        let python = PathBuf::from(args.next().ok_or("Missing fixture Python")?);
        let root = PathBuf::from(args.next().ok_or("Missing Assistant fixture folder")?);
        if args.next().is_some() { return Err("Unexpected Assistant smoke argument".into()); }
        let run_model = argument.as_deref() == Some("--gui-assistant-model-smoke");
        return run_gui(gui::Mode::AssistantSmoke { python, root, run_model });
    }
    if argument.as_deref() == Some("--gui-project-smoke") {
        let mut args = std::env::args().skip(2);
        let root = PathBuf::from(args.next().ok_or("Missing project fixture folder")?);
        if args.next().is_some() { return Err("Unexpected project smoke argument".into()); }
        return run_gui(gui::Mode::ProjectSmoke { root });
    }
    if argument.as_deref() == Some("--gui-model-smoke") {
        let input = model_source_arg(std::env::args().skip(2))?;
        return run_gui(gui::Mode::ModelSmoke { input });
    }
    if argument.as_deref() == Some("--run-model") {
        let (config, input) = model_args()?;
        println!("{}", cli::run_model_once(config, input)?);
        return Ok(());
    }

    if matches!(argument.as_deref(), Some("--solidcraft-check" | "--solidcraft-box")) {
        let mut args = std::env::args().skip(2);
        let port: u16 = args.next().ok_or("Missing control port")?.parse()?;
        let path = args.next().ok_or("Missing token file")?;
        if args.next().is_some() {
            return Err("Unexpected control argument".into());
        }
        if argument.as_deref() == Some("--solidcraft-check") {
            let result = cli::check_once(connection::Config {
                port, token_file: PathBuf::from(path),
            })?;
            println!("{result}");
            return Ok(());
        }
        match cli::box_once(connection::Config {
            port, token_file: PathBuf::from(path),
        }) {
            Ok(result) => println!("{result}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    run_gui(if argument.as_deref() == Some("--gui-smoke") {
        gui::Mode::ConnectionSmoke
    } else { gui::Mode::Normal })
}

fn model_args() -> Result<(connection::Config, model_run::ModelInput), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(2);
    let port: u16 = args.next().ok_or("Missing control port")?.parse()?;
    let token_file = args.next().ok_or("Missing token file")?.into();
    Ok((connection::Config { port, token_file }, model_source_arg(args)?))
}

fn model_source_arg(mut args: impl Iterator<Item = String>) -> Result<model_run::ModelInput, Box<dyn std::error::Error>> {
    let model_file = args.next().ok_or("Missing model file")?.into();
    if args.next().is_some() { return Err("Unexpected model-run argument".into()); }
    Ok(model_run::ModelInput { source: model_run::ModelSource::File(model_file) })
}

fn run_gui(mode: gui::Mode) -> Result<(), Box<dyn std::error::Error>> {
    let (client, worker) = connection::Worker::start()?;
    let result = gui::run(client, mode);
    // The application owns the worker and joins it after the event loop.
    let stopped = worker.shutdown();
    result?;
    stopped?;
    Ok(())
}
