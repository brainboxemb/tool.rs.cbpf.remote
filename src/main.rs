#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod cli;
mod connection;
mod gui;
mod model_run;
mod verification;

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argument = std::env::args().nth(1);
    if argument.as_deref() == Some("--solidcraft-discover-check") {
        if std::env::args().nth(2).is_some() { return Err("Unexpected discovery argument".into()); }
        println!("{}", cli::check_once(connection::discover()?)?);
        return Ok(());
    }
    if argument.as_deref() == Some("--hello") {
        println!("Hello, world!");
        return Ok(());
    }

    if matches!(argument.as_deref(), Some("--run-model" | "--gui-model-smoke")) {
        let (config, input) = model_args()?;
        if argument.as_deref() == Some("--gui-model-smoke") {
            return run_gui(gui::Mode::ModelSmoke { config, input });
        }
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
    let python = args.next().ok_or("Missing CPython executable")?.into();
    let cbpf_source = args.next().ok_or("Missing CBPF checkout")?.into();
    let model_file = args.next().ok_or("Missing model file")?.into();
    if args.next().is_some() { return Err("Unexpected model-run argument".into()); }
    Ok((connection::Config { port, token_file }, model_run::ModelInput {
        python, cbpf_source, source: model_run::ModelSource::File(model_file),
    }))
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
