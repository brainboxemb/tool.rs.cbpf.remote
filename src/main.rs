mod connection;
mod gui;
mod solidcraft;

use std::path::PathBuf;
use std::time::Instant;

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
        let token = std::fs::read_to_string(path)?;
        let started = Instant::now();
        let mut client = solidcraft::Connection::connect(port, token.trim().to_owned())?;
        let connect_ms = started.elapsed().as_secs_f64() * 1000.0;
        let mut result = client.first_box().map_err(|error| {
            format!("Box command stopped: {error}. A partial new tab may remain.")
        })?;
        result["connect_ms"] = serde_json::json!(connect_ms);
        println!("{result}");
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
