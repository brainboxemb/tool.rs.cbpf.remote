mod connection;
mod gui;
mod solidcraft;
#[cfg(feature = "model-runtime")]
mod model_runtime;
#[cfg(any(test, feature = "model-runtime"))]
mod editor;

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argument = std::env::args().nth(1);
    if argument.as_deref() == Some("--hello") {
        println!("Hello, world!");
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
            let result = connection::check_once(connection::Config {
                port, token_file: PathBuf::from(path),
            })?;
            println!("{result}");
            return Ok(());
        }
        match connection::box_once(connection::Config {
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

    #[cfg(feature = "model-runtime")]
    if matches!(argument.as_deref(), Some("--solidcraft-model" | "--solidcraft-models")) {
        let mut args = std::env::args_os().skip(2);
        let port = args.next().ok_or("Missing control port")?.into_string()
            .map_err(|_| "Invalid port")?.parse::<u16>()?;
        let token_file = PathBuf::from(args.next().ok_or("Missing token file")?);
        let directory = PathBuf::from(args.next().ok_or("Missing guest directory")?);
        let multiple = argument.as_deref() == Some("--solidcraft-models");
        let sources = if multiple {
            let mut editor = editor::Editor::default();
            let mut sources = Vec::new();
            for _ in 0..2 {
                let path = PathBuf::from(args.next().ok_or("Missing source file")?);
                editor.open(&path, true)?;
                sources.push(editor.snapshot()?);
            }
            sources
        } else {
            vec![model_runtime::FIXED_SOURCE.into()]
        };
        if args.next().is_some() { return Err("Unexpected model argument".into()); }
        match connection::model_runs(connection::Config { port, token_file }, directory, sources) {
            Ok(mut result) => {
                if multiple { println!("{}", serde_json::Value::Array(result)); }
                else { println!("{}", result.remove(0)); }
            },
            Err(error) => { eprintln!("{error}"); std::process::exit(1); }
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
