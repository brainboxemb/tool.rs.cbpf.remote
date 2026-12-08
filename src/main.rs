mod solidcraft;

use eframe::egui;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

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
        let token = std::fs::read_to_string(path)?;
        let started = Instant::now();
        let mut client = solidcraft::Connection::connect(port, token.trim().to_owned())?;
        let connect_ms = started.elapsed().as_secs_f64() * 1000.0;
        if argument.as_deref() == Some("--solidcraft-box") {
            let mut result = client.first_box().map_err(|error| {
                format!("Box command stopped: {error}. A partial new tab may remain.")
            })?;
            result["connect_ms"] = serde_json::json!(connect_ms);
            println!("{result}");
            return Ok(());
        }
        let started = Instant::now();
        let before = client.revision()?;
        let revision_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let documents = client.documents()?;
        let documents_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let after = client.revision()?;
        let final_revision_ms = started.elapsed().as_secs_f64() * 1000.0;
        if before != after || !before["document_id"].is_string()
            || !before["revision"].is_u64() || !documents["documents"].is_array() {
            return Err("Document state changed or invalid control response".into());
        }
        println!("{}", serde_json::json!({
            "revision": before, "documents": documents,
            "connect_ms": connect_ms, "revision_ms": revision_ms,
            "documents_ms": documents_ms, "final_revision_ms": final_revision_ms
        }));
        return Ok(());
    }

    let smoke = argument.as_deref() == Some("--gui-smoke");
    let completed = Rc::new(Cell::new(false));
    let smoke_result = Rc::clone(&completed);
    let mut first_frame: Option<Instant> = None;

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default().with_inner_size([400.0, 200.0]),
        ..Default::default()
    };

    eframe::run_ui_native("CBPF Remote", options, move |ui, _frame| {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Hello, world!");
            if ui.button("Close").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });

        if smoke {
            // Let the window draw a frame before asking it to close.
            let started = first_frame.get_or_insert_with(Instant::now);
            if started.elapsed() >= Duration::from_millis(250) {
                smoke_result.set(true);
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(250));
            }
        }
    })?;

    if smoke {
        if !completed.get() {
            return Err("Window closed before the GUI check completed".into());
        }
        println!("GUI smoke passed");
    }
    Ok(())
}
