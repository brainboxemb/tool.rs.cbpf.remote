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

    pub(super) fn connect(&mut self, client: &mut Client) {
        match self.config() {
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

    pub(super) fn draw(&mut self, ui: &mut egui::Ui, client: &mut Client) {
        ui.columns(2, |columns| {
            egui::ScrollArea::vertical().show(&mut columns[0], |ui| {
                self.draw_connection(ui, client);
            });
            egui::ScrollArea::vertical().show(&mut columns[1], |ui| {
                if self.editor.draw(ui, client.state() == State::Connected) {
                    self.run_model(client);
                }
            });
        });
    }

    fn draw_connection(&mut self, ui: &mut egui::Ui, client: &mut Client) {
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
        if ui.add_enabled(client.state() == State::Connected, egui::Button::new("Diagnostic: create test box")).clicked() {
            self.create_box(client);
        }
        ui.separator();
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
        if ui.button("Close").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
