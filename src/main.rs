mod cli;
mod connection;
mod gui;
mod model_run;
mod verification;

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argument = std::env::args().nth(1);
    if argument.as_deref() == Some("--hello") {
        println!("Hello, world!");
        return Ok(());
    }

    if argument.as_deref() == Some("--run-model") {
        let mut args = std::env::args().skip(2);
        let port: u16 = args.next().ok_or("Missing control port")?.parse()?;
        let token_file = args.next().ok_or("Missing token file")?.into();
        let python = args.next().ok_or("Missing CPython executable")?.into();
        let cbpf_source = args.next().ok_or("Missing CBPF checkout")?.into();
        let model_file = args.next().ok_or("Missing model file")?.into();
        if args.next().is_some() { return Err("Unexpected model-run argument".into()); }
        let value = cli::run_model_once(connection::Config { port, token_file },
            model_run::ModelInput { python, cbpf_source, model_file })?;
        println!("{value}");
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

    let (client, worker) = connection::Worker::start()?;
    let result = gui::run(client, argument.as_deref() == Some("--gui-smoke"));
    // The application, not the GUI, owns the worker and joins it after the event loop.
    let stopped = worker.shutdown();
    result?;
    stopped?;
    Ok(())
}
