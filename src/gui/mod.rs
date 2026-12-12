//! Native window and UI event loop. No CAD or Python execution in a frame.

#[cfg(any(target_os="linux",windows))]
mod assistant;
mod commands;
mod incoming_mcp;
mod local_mcp;
mod local_mcp_bridge;
mod mcp_http_policy;
mod diagnostics;
mod history;
mod reference;
mod editor;
mod explorer;
mod project;
mod recent;
mod parameters;
mod theme;
mod smoke;
mod smoke_mcp;
mod smoke_capture;
mod view;
#[cfg(windows)]
mod windows;

pub use smoke::Mode;
use view::View;
use crate::connection::Client;
use eframe::egui;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

fn window_title() -> String {
    format!("CBPF Remote v{}", env!("CARGO_PKG_VERSION"))
}

pub fn run(mut client: Client, mode: Mode) -> Result<(), Box<dyn std::error::Error>> {
    let mut view = View::default();
    let completed = Rc::new(Cell::new(false));
    let mut smoke = smoke::Smoke::prepare(mode, &mut view, Rc::clone(&completed))?;
    let checking = smoke.is_some();
    if !checking { view.load_recent(); }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };

    eframe::run_ui_native(&window_title(), options, move |ui, _frame| {
        if let Some(event) = client.poll() { view.apply(event); }
        if let Some(smoke) = &mut smoke { smoke.advance(&mut view, &mut client, ui.ctx()); }
        view.draw(ui, &mut client, checking);
        if client.pending() || checking {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        }
    })?;
    if checking && !completed.get() { return Err("GUI smoke did not complete".into()); }
    Ok(())
}

#[cfg(test)]
mod tests;
