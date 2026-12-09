//! Single trusted source buffer and explicit local file actions.

use crate::model_run::{ModelInput, ModelSource, read_source_file, validate_source};
use eframe::egui;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Editor {
    pub(super) python: String,
    pub(super) cbpf_source: String,
    pub(super) path: String,
    pub(super) text: String,
    saved: String,
    notice: String,
}

impl Editor {
    pub(super) fn dirty(&self) -> bool {
        self.text != self.saved
    }

    fn require_clean(&self) -> Result<(), String> {
        if self.dirty() { Err("Save or discard unsaved changes first".into()) } else { Ok(()) }
    }

    pub(super) fn new_buffer(&mut self) -> Result<(), String> {
        self.require_clean()?;
        self.path.clear();
        self.text.clear();
        self.saved.clear();
        Ok(())
    }

    pub(super) fn open(&mut self) -> Result<(), String> {
        self.require_clean()?;
        let text = read_source_file(&PathBuf::from(&self.path))?;
        self.saved = text.clone();
        self.text = text;
        Ok(())
    }

    pub(super) fn save(&mut self) -> Result<(), String> {
        if self.path.trim().is_empty() {
            return Err("Enter a model filename".into());
        }
        validate_source(&self.text)?;
        std::fs::write(&self.path, &self.text).map_err(|error| format!("Save: {error}"))?;
        self.saved = self.text.clone();
        Ok(())
    }

    pub(super) fn discard(&mut self) {
        self.text = self.saved.clone();
    }

    /// Capture the current source, not a path to be read again by the worker.
    pub(super) fn input(&self) -> Result<ModelInput, String> {
        if self.python.trim().is_empty() || self.cbpf_source.trim().is_empty() {
            return Err("Enter the CPython executable and CBPF checkout".into());
        }
        if self.text.trim().is_empty() {
            return Err("Enter model source".into());
        }
        validate_source(&self.text)?;
        Ok(ModelInput {
            python: PathBuf::from(&self.python),
            cbpf_source: PathBuf::from(&self.cbpf_source),
            source: ModelSource::Text {
                filename: if self.path.is_empty() { "<editor>".into() } else { self.path.clone() },
                text: self.text.clone(),
            },
        })
    }

    /// Return true when the user requests the ordinary Run action.
    pub(super) fn draw(&mut self, ui: &mut egui::Ui, connected: bool) -> bool {
        ui.heading("CBPF model");
        ui.label("Trusted local source — not a sandbox");
        ui.label("CPython executable");
        ui.text_edit_singleline(&mut self.python);
        ui.label("CBPF checkout");
        ui.text_edit_singleline(&mut self.cbpf_source);
        ui.label("Model filename");
        ui.text_edit_singleline(&mut self.path);
        ui.horizontal_wrapped(|ui| {
            if ui.button("New").clicked() {
                self.notice = self.new_buffer().err().unwrap_or_default();
            }
            if ui.button("Open").clicked() {
                self.notice = self.open().err().unwrap_or_default();
            }
            if ui.button("Save").clicked() {
                self.notice = self.save().err().unwrap_or_default();
            }
            if ui.add_enabled(self.dirty(), egui::Button::new("Discard changes")).clicked() {
                self.discard();
                self.notice.clear();
            }
        });
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
        ui.label(if self.dirty() { "Unsaved changes" } else { "No unsaved changes" });
        ui.add(egui::TextEdit::multiline(&mut self.text).code_editor()
            .desired_rows(20).desired_width(f32::INFINITY));
        ui.add_enabled(connected && !self.text.trim().is_empty(),
            egui::Button::new("Run model")).clicked()
    }
}
