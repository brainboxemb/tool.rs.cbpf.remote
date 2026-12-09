//! Connection controls and observed model results.

use super::editor::Editor;
use crate::connection::{BoxResult, Client, Command, Config, Event, Outcome, Snapshot, State};
use crate::model_run::ModelResult;
use eframe::egui;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct View {
    pub(super) port: String,
    pub(super) token_file: String,
    pub(super) message: String,
    pub(super) snapshot: Option<Snapshot>,
    pub(super) box_result: Option<BoxResult>,
    pub(super) model_result: Option<ModelResult>,
    pub(super) editor: Editor,
    pub(super) manual_connection: bool,
    settings_open: bool,
    close_prompt: bool,
    close_approved: bool,
    #[cfg(not(windows))]
    path_prompt: Option<(bool, String)>,
}

impl View {
    pub(super) fn config(&self) -> Result<Config, &'static str> {
        let port = self.port.trim().parse::<u16>().ok().filter(|port| *port != 0)
            .ok_or("Enter a port between 1 and 65535")?;
        if self.token_file.trim().is_empty() {
            return Err("Enter the token-file path");
        }
        Ok(Config { port, token_file: PathBuf::from(&self.token_file) })
    }

    pub(super) fn configure_bundled_runtime(&mut self) {
        if let Ok(root) = super::portable::root() {
            if let Some((python, cbpf)) = super::portable::runtime_at(&root) {
                self.editor.python = python.to_string_lossy().into_owned();
                self.editor.cbpf_source = cbpf.to_string_lossy().into_owned();
            }
        }
    }

    pub(super) fn connect(&mut self, client: &mut Client) {
        let config = if self.manual_connection { self.config().map_err(str::to_owned) }
            else { super::portable::discover() };
        match config {
            Ok(config) => {
                self.snapshot = None;
                self.box_result = None;
                self.model_result = None;
                self.submit(client, Command::Connect(config));
            }
            Err(error) => self.message = error.into(),
        }
    }

    pub(super) fn submit(&mut self, client: &mut Client, command: Command) {
        self.message = match client.submit(command) {
            Ok(_) => String::new(),
            Err(error) => error.to_string(),
        };
    }

    pub(super) fn create_box(&mut self, client: &mut Client) {
        if client.state() == State::Connected {
            self.box_result = None;
            self.model_result = None;
            self.submit(client, Command::CreateBox);
        }
    }

    pub(super) fn run_model(&mut self, client: &mut Client) {
        if client.state() != State::Connected { return; }
        match self.editor.input() {
            Ok(input) => {
                self.box_result = None;
                self.model_result = None;
                self.submit(client, Command::RunModel(input));
            }
            Err(error) => self.message = error,
        }
    }

    pub(super) fn apply(&mut self, event: Event) {
        self.model_result = None;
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
            Outcome::ModelExecuted(result) => {
                self.snapshot = None;
                self.box_result = None;
                self.model_result = Some(result);
                self.message.clear();
            }
            Outcome::BoxFailed(error) => {
                self.snapshot = None;
                self.box_result = None;
                self.message = error.to_string();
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

    fn file_action(&mut self, save: bool) {
        if !save && self.editor.dirty() {
            self.editor.notice = "Save or discard unsaved changes first".into();
            return;
        }
        #[cfg(windows)]
        {
            match super::windows::choose_model(save, &self.editor.path) {
                Ok(Some(path)) => self.use_path(save, &path),
                Ok(None) => {},
                Err(error) => self.editor.notice = error,
            }
        }
        #[cfg(not(windows))]
        {
            self.path_prompt = Some((save, self.editor.path.clone()));
        }
    }

    fn use_path(&mut self, save: bool, path: &str) {
        self.editor.notice = if save { self.editor.save_path(path) }
            else { self.editor.open_path(path) }.err().unwrap_or_default();
    }

    fn save(&mut self) {
        if self.editor.path.is_empty() {
            self.file_action(true);
        } else {
            self.editor.notice = self.editor.save().err().unwrap_or_default();
        }
    }

    fn new_file(&mut self) {
        self.editor.notice = self.editor.new_buffer().err().unwrap_or_default();
    }

    pub(super) fn draw(&mut self, root: &mut egui::Ui, client: &mut Client, checking: bool) {
        let ctx = root.ctx().clone();
        if !checking && !self.close_approved && ctx.input(|i| i.viewport().close_requested())
            && (self.editor.dirty() || client.pending()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_prompt = true;
        }

        if !self.close_prompt && !self.settings_open && !client.pending() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) { self.new_file(); }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) { self.file_action(false); }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) { self.save(); }
        }

        egui::Panel::top("workbench-toolbar").resizable(false).show(root, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New     Ctrl+N").clicked() { ui.close(); self.new_file(); }
                    if ui.button("Open…     Ctrl+O").clicked() { ui.close(); self.file_action(false); }
                    if ui.button("Save     Ctrl+S").clicked() { ui.close(); self.save(); }
                    if ui.button("Save As…").clicked() { ui.close(); self.file_action(true); }
                    if ui.add_enabled(self.editor.dirty(), egui::Button::new("Discard changes")).clicked() {
                        self.editor.discard(); self.editor.notice.clear(); ui.close();
                    }
                    if ui.button("Exit").clicked() { ui.close(); ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                });
                ui.menu_button("Tools", |ui| {
                    if ui.button("Connection and execution settings…").clicked() {
                        self.settings_open = true; ui.close();
                    }
                });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button("New").clicked() { self.new_file(); }
                if ui.button("Open…").clicked() { self.file_action(false); }
                if ui.button("Save").clicked() { self.save(); }
                ui.separator();
                let state = client.state();
                if ui.add_enabled(matches!(state, State::Disconnected | State::Failed), egui::Button::new("Connect")).clicked() {
                    self.connect(client);
                }
                if ui.add_enabled(matches!(state, State::Connected | State::Failed), egui::Button::new("Disconnect")).clicked() {
                    self.submit(client, Command::Disconnect);
                }
                if ui.add_enabled(state == State::Connected && !self.editor.text.trim().is_empty(),
                    egui::Button::new("Run")).clicked() {
                    if self.editor.python.trim().is_empty() || self.editor.cbpf_source.trim().is_empty() {
                        self.settings_open = true;
                    } else { self.run_model(client); }
                }
                if ui.button("Settings…").clicked() { self.settings_open = true; }
            });
        });

        egui::Panel::bottom("workbench-output").resizable(true).default_size(150.0).show(root, |ui| {
            ui.heading("Run output");
            egui::ScrollArea::vertical().id_salt("run-output-scroll").show(ui, |ui| {
                self.draw_output(ui, client);
            });
        });
        egui::CentralPanel::default().show(root, |ui| self.editor.draw_source(ui));

        if self.settings_open {
            let mut open = true;
            egui::Window::new("Connection and execution settings").id(egui::Id::new("remote-settings"))
                .open(&mut open).collapsible(false).show(&ctx, |ui| {
                    self.draw_connection(ui, client);
                    ui.separator();
                    ui.heading("Model runtime");
                    let bundled = super::portable::root().ok()
                        .and_then(|root| super::portable::runtime_at(&root));
                    if bundled.as_ref().is_some_and(|(python, cbpf)| {
                        python.to_string_lossy() == self.editor.python && cbpf.to_string_lossy() == self.editor.cbpf_source
                    }) {
                        ui.label("Included CPython and CBPF — ready");
                    } else {
                        ui.label("Use the complete portable preview, or configure a local runtime below.");
                    }
                    ui.collapsing("Advanced runtime override", |ui| {
                        ui.label("CPython executable");
                        ui.text_edit_singleline(&mut self.editor.python);
                        ui.label("CBPF source");
                        ui.text_edit_singleline(&mut self.editor.cbpf_source);
                        if ui.button("Use included runtime").clicked() { self.configure_bundled_runtime(); }
                    });
                    ui.label("Trusted local source — not a sandbox");
                });
            self.settings_open = open;
        }
        #[cfg(not(windows))]
        if let Some((save, mut path)) = self.path_prompt.take() {
            let mut open = true;
            let mut accepted = false;
            egui::Window::new(if save { "Save model as" } else { "Open model" })
                .id(egui::Id::new("model-path-dialog")).open(&mut open).collapsible(false)
                .show(&ctx, |ui| {
                    ui.label("Enter the full Python filename");
                    ui.text_edit_singleline(&mut path);
                    accepted = ui.add_enabled(!path.trim().is_empty(), egui::Button::new(if save { "Save" } else { "Open" })).clicked();
                });
            if accepted {
                if save && PathBuf::from(&path).exists() && path != self.editor.path {
                    self.editor.notice = "Choose a new filename; use Save for the current file".into();
                } else { self.use_path(save, &path); }
            } else if open { self.path_prompt = Some((save, path)); }
        }
        if self.close_prompt {
            egui::Window::new("Close CBPF Remote?").collapsible(false).resizable(false)
                .show(&ctx, |ui| {
                    if client.pending() {
                        ui.label("A CAD operation is running. Wait for it to finish before closing.");
                    } else {
                        let dirty = self.editor.dirty();
                        ui.label(if dirty { "There are unsaved source changes." } else { "The CAD operation has finished." });
                        if ui.button(if dirty { "Discard and close" } else { "Close" }).clicked() {
                            self.close_approved = true;
                            self.close_prompt = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    if ui.button("Cancel").clicked() { self.close_prompt = false; }
                });
        }
    }

    fn draw_connection(&mut self, ui: &mut egui::Ui, client: &mut Client) {
        ui.heading("SolidCraft connection");
        let state = client.state();
        let editable = matches!(state, State::Disconnected | State::Failed);
        ui.label("Connect to your running SolidCraft desktop.");
        ui.add_enabled_ui(editable, |ui| {
            ui.checkbox(&mut self.manual_connection, "Manual connection (advanced)");
            if self.manual_connection {
                ui.label("Control port");
                ui.text_edit_singleline(&mut self.port);
                ui.label("Token-file path");
                ui.text_edit_singleline(&mut self.token_file);
            } else {
                ui.label("Automatic local session discovery");
            }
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
    }

    fn draw_output(&self, ui: &mut egui::Ui, client: &Client) {
        let status = match client.state() {
            State::Disconnected => "Disconnected",
            State::Connecting => "Connecting",
            State::Connected => "Connected (last check succeeded)",
            State::Checking => "Checking",
            State::Modeling => "Executing CAD command",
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
            let [x, y, z] = result.dimensions_mm();
            ui.label(format!("Measured box: {x:.3} × {y:.3} × {z:.3} mm"));
            ui.label(format!("Volume: {:.3} mm³", result.volume_mm3()));
            ui.label("The new tab is open and unsaved. Check to refresh document state.");
        }
        if let Some(result) = &self.model_result {
            ui.label(format!("Created document: {}", result.document_id));
            ui.label(format!("Bodies: {}", result.execution.value["bodies"]));
            ui.label(format!("Measured bodies: {}", result.measurement["body_count"]));
            ui.label(format!("Model run: {:.0} ms", result.elapsed.as_secs_f64() * 1000.0));
            if !result.execution.diagnostic.is_empty() {
                ui.label(&result.execution.diagnostic);
            }
            ui.label("The new tab is open and unsaved.");
        }
    }
}
