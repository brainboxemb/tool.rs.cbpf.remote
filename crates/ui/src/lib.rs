//! GUI configuration and presentation. No transport operations in a frame.

use cbpf_remote_core::connection::{BoxResult, Client, Command, Config, Event, Outcome, Snapshot, State};
use eframe::egui;
#[cfg(any(test, feature = "model-runtime"))]
pub mod editor;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[cfg(feature = "model-runtime")]
#[derive(Clone)]
enum FileAction { New, Open(PathBuf), Save(PathBuf) }

#[derive(Default)]
struct View {
    port: String,
    token_file: String,
    message: String,
    snapshot: Option<Snapshot>,
    box_result: Option<BoxResult>,
    #[cfg(feature = "model-runtime")]
    editor: crate::editor::Editor,
    #[cfg(feature = "model-runtime")]
    file_path: String,
    #[cfg(feature = "model-runtime")]
    confirm: Option<FileAction>,
}

impl View {
    fn config(&self) -> Result<Config, &'static str> {
        let port = self.port.trim().parse::<u16>().ok().filter(|port| *port != 0)
            .ok_or("Enter a port between 1 and 65535")?;
        if self.token_file.trim().is_empty() {
            return Err("Enter the token-file path");
        }
        Ok(Config { port, token_file: PathBuf::from(&self.token_file) })
    }

    fn connect(&mut self, client: &mut Client) {
        match self.config() {
            Ok(config) => {
                self.snapshot = None;
                self.box_result = None;
                self.submit(client, Command::Connect(config));
            }
            Err(error) => self.message = error.into(),
        }
    }

    fn submit(&mut self, client: &mut Client, command: Command) {
        self.message = match client.submit(command) {
            Ok(_) => String::new(),
            Err(error) => error.to_string(),
        };
    }

    fn create_box(&mut self, client: &mut Client) {
        if client.state() == State::Connected {
            self.box_result = None;
            self.submit(client, Command::CreateBox);
        }
    }

    #[cfg(feature = "model-runtime")]
    fn run_model(&mut self, client: &mut Client) {
        if client.state() != State::Connected { return; }
        let source = match self.editor.snapshot() {
            Ok(source) => source,
            Err(error) => { self.message = error.to_string(); return; }
        };
        let directory = match std::env::var_os("CBPF_RUNTIME_GUEST_DIR") {
            Some(path) => PathBuf::from(path),
            None => match std::env::current_exe() {
                Ok(path) => path.with_file_name("runtime"),
                Err(error) => { self.message = error.to_string(); return; }
            }
        };
        self.snapshot = None;
        self.box_result = None;
        self.submit(client, Command::RunModel { directory, source });
    }

    #[cfg(feature = "model-runtime")]
    fn file_action(&mut self, action: FileAction, confirmed: bool) {
        use crate::editor::Error;
        let result = match &action {
            FileAction::New => self.editor.new_model(confirmed),
            FileAction::Open(path) => self.editor.open(path, confirmed),
            FileAction::Save(path) => self.editor.save(path, confirmed),
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.file_path = self.editor.path().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
                self.message.clear();
            }
            Err(error @ (Error::DiscardRequired | Error::OverwriteRequired)) => {
                self.message = error.to_string();
                self.confirm = Some(action);
            }
            Err(error) => { self.confirm = None; self.message = error.to_string(); }
        }
    }

    #[cfg(feature = "model-runtime")]
    fn draw_editor(&mut self, ui: &mut egui::Ui, client: &mut Client) {
        ui.separator();
        ui.heading("CBPF model");
        ui.label(if self.editor.dirty() { "Modified source" }
                 else if self.editor.path().is_none() { "New unsaved source" }
                 else { "Source saved" });
        ui.add_enabled_ui(self.confirm.is_none(), |ui| {
            ui.label("Model file path");
            ui.text_edit_singleline(&mut self.file_path);
            ui.horizontal(|ui| {
                if ui.button("New").clicked() { self.file_action(FileAction::New, false); }
                if ui.button("Open").clicked() {
                    self.file_action(FileAction::Open(PathBuf::from(&self.file_path)), false);
                }
                if ui.button("Save").clicked() {
                    self.file_action(FileAction::Save(PathBuf::from(&self.file_path)), false);
                }
            });
            ui.add(egui::TextEdit::multiline(self.editor.source_mut()).code_editor()
                .desired_rows(12).desired_width(f32::INFINITY));
            if ui.add_enabled(client.state() == State::Connected, egui::Button::new("Run")).clicked() {
                self.run_model(client);
            }
        });
        if let Some(action) = self.confirm.clone() {
            ui.horizontal(|ui| {
                if ui.button("Confirm").clicked() { self.file_action(action, true); }
                if ui.button("Cancel").clicked() { self.confirm = None; self.message.clear(); }
            });
        }
    }

    fn apply(&mut self, event: Event) {
        match event.outcome {
            Outcome::Connected(snapshot) | Outcome::Checked(snapshot) => {
                self.snapshot = Some(snapshot);
                self.box_result = None;
                self.message.clear();
            }
            Outcome::BoxCreated(result) => {
                self.snapshot = None;
                self.box_result = Some(result);
                self.message.clear();
            }
            Outcome::BoxFailed(error) => {
                self.snapshot = None;
                self.box_result = None;
                self.message = error.to_string();
            }
            #[cfg(feature = "model-runtime")]
            Outcome::ModelCreated(result) => {
                self.snapshot = None;
                self.box_result = None;
                self.message = format!("Model created: {}. Volume: {} mm³. Runtime initialization: {:.2} s, execution: {:.2} s.",
                    result["document_id"], result["volume_mm3"],
                    result["load_ms"].as_f64().unwrap_or(0.0)/1000.0,
                    result["run_ms"].as_f64().unwrap_or(0.0)/1000.0);
            }
            Outcome::Disconnected => {
                self.snapshot = None;
                self.box_result = None;
                self.message.clear();
            }
            Outcome::Failed(error) => {
                self.snapshot = None;
                self.box_result = None;
                self.message = error;
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui, client: &mut Client) {
        ui.heading("SolidCraft connection");
        let state = client.state();
        let editable = matches!(state, State::Disconnected | State::Failed);
        ui.add_enabled_ui(editable, |ui| {
            ui.label("Control port");
            ui.text_edit_singleline(&mut self.port);
            ui.label("Token-file path");
            ui.text_edit_singleline(&mut self.token_file);
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(editable, egui::Button::new("Connect")).clicked() {
                self.connect(client);
            }
            if ui.add_enabled(state == State::Connected, egui::Button::new("Check")).clicked() {
                self.submit(client, Command::Check);
            }
            if ui.add_enabled(matches!(state, State::Connected | State::Failed),
                              egui::Button::new("Disconnect")).clicked() {
                self.submit(client, Command::Disconnect);
            }
        });
        #[cfg(not(feature = "model-runtime"))]
        if ui.add_enabled(client.state() == State::Connected, egui::Button::new("Create test box")).clicked() {
            self.create_box(client);
        }
        #[cfg(feature = "model-runtime")]
        self.draw_editor(ui, client);
        ui.separator();
        let status = match client.state() {
            State::Disconnected => "Disconnected",
            State::Connecting => "Connecting",
            State::Connected => "Connected (last check succeeded)",
            State::Checking => "Checking",
            State::Modeling => if cfg!(feature = "model-runtime") { "Running model (first run initializes Runtime)" } else { "Creating test box" },
            State::Disconnecting => "Disconnecting",
            State::Failed => "Failed",
        };
        ui.label(status);
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        if let Some(snapshot) = &self.snapshot {
            ui.label(format!("Document: {}", snapshot.document_id()));
            ui.label(format!("Revision: {}", snapshot.revision()));
            ui.label(format!("Open documents: {}", snapshot.document_count()));
            if !snapshot.stable() {
                ui.label("Document changed during read");
            }
        }
        if let Some(result) = &self.box_result {
            ui.label(format!("Created document: {}", result.document_id));
            let [x, y, z] = result.dimensions_mm;
            ui.label(format!("Measured box: {x:.3} × {y:.3} × {z:.3} mm"));
            ui.label(format!("Volume: {:.3} mm³", result.volume_mm3));
            ui.label("The new tab is open and unsaved. Check to refresh document state.");
        }
        if ui.button("Close").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

pub fn run(mut client: Client, smoke: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut view = View::default();
    let completed = Rc::new(Cell::new(false));
    let smoke_result = Rc::clone(&completed);
    let mut first_frame: Option<Instant> = None;
    let mut smoke_phase = 0;
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default().with_inner_size(if cfg!(feature = "model-runtime") { [900.0, 720.0] } else { [480.0, 320.0] }),
        ..Default::default()
    };

    eframe::run_ui_native("CBPF Remote", options, move |ui, _frame| {
        if let Some(event) = client.poll() {
            view.apply(event);
        }

        if smoke {
            let started = first_frame.get_or_insert_with(Instant::now);
            match smoke_phase {
                0 => {
                    // A directory is not a token file. This exercises the real
                    // asynchronous GUI command path without a desktop dependency.
                    view.port = "1".into();
                    view.token_file = std::env::temp_dir().to_string_lossy().into_owned();
                    view.connect(&mut client);
                    smoke_phase = 1;
                }
                1 if client.state() == State::Failed && !view.message.is_empty() => {
                    view.submit(&mut client, Command::Disconnect);
                    smoke_phase = 2;
                }
                2 if client.state() == State::Disconnected => smoke_phase = 3,
                _ => {}
            }
            if smoke_phase == 3 && started.elapsed() >= Duration::from_millis(250) {
                smoke_result.set(true);
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else if started.elapsed() >= Duration::from_secs(5) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| view.draw(ui, &mut client));
        });
        if client.pending() || smoke {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        }
    })?;
    if smoke {
        if !completed.get() {
            return Err("GUI connection smoke did not complete".into());
        }
        println!("GUI smoke passed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_validates_port_and_path() {
        let mut view = View::default();
        assert!(view.config().is_err());
        view.port = "65536".into();
        view.token_file = "control.token".into();
        assert!(view.config().is_err());
        view.port = "1234".into();
        assert_eq!(view.config().unwrap().port, 1234);
        view.token_file.clear();
        assert!(view.config().is_err());
    }
    #[test]
    fn create_box_unavailable_without_connection_and_failure_displayed() {
        let (mut client, worker) = cbpf_remote_core::connection::Worker::start().unwrap();
        let mut view = View::default();
        view.create_box(&mut client);
        assert!(!client.pending());
        assert_eq!(client.state(), State::Disconnected);
        view.apply(Event { id: 1, outcome: Outcome::BoxFailed(cbpf_remote_core::connection::BoxFailure {
            step: "solid.box", document_id: Some("new-tab".into()),
            reason: "Kernel refused".into(), disposition: cbpf_remote_core::Disposition::Refused,
        }) });
        assert!(view.message.contains("solid.box"));
        assert!(view.message.contains("new-tab"));
        assert!(view.message.contains("Kernel refused"));
        assert!(view.snapshot.is_none() && view.box_result.is_none());
        worker.shutdown().unwrap();
    }

    #[cfg(feature = "model-runtime")]
    #[test]
    fn editor_run_requires_connection_and_new_confirms_dirty_source() {
        let (mut client, worker) = cbpf_remote_core::connection::Worker::start().unwrap();
        let mut view = View::default();
        view.run_model(&mut client);
        assert!(!client.pending());
        view.editor.source_mut().push_str("# edit");
        view.file_action(FileAction::New, false);
        assert!(view.confirm.is_some());
        assert!(view.editor.source().ends_with("# edit"));
        view.file_action(FileAction::New, true);
        assert_eq!(view.editor.source(), crate::editor::EXAMPLE);
        assert!(view.confirm.is_none());
        worker.shutdown().unwrap();
    }

}

// Temporary GUI-only feedback measurement; not a product change.
