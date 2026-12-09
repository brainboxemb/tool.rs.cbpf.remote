//! Internal RustPython model process; the UI and CAD transport are not linked here.

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(mode) = args.next() else { std::process::exit(2) };
    let Some(stdlib) = args.next() else { std::process::exit(2) };
    if mode != "--callback-stdin" || args.next().is_some() { std::process::exit(2); }
    let source = match cbpf_remote_model_execution::read_worker_source(std::io::stdin().lock()) {
        Ok(source) => source,
        Err(error) => { eprintln!("Initial worker source: {error}"); std::process::exit(2); }
    };
    let thread = std::thread::Builder::new().stack_size(32 * 1024 * 1024)
        .spawn(move || cbpf_remote_model_execution::embedded::callback_worker(stdlib, source));
    let code = thread.and_then(|worker| worker.join().map_err(|_| std::io::Error::other("Interpreter thread failed")))
        .unwrap_or(1);
    std::process::exit(code as i32);
}
