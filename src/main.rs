mod connection;
mod gui;
mod solidcraft;
mod verification;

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

    let (client, worker) = connection::Worker::start()?;
    let result = gui::run(client, argument.as_deref() == Some("--gui-smoke"));
    // The application, not the GUI, owns the worker and joins it after the event loop.
    let stopped = worker.shutdown();
    result?;
    stopped?;
    Ok(())
}
