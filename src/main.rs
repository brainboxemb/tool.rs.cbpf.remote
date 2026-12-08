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
