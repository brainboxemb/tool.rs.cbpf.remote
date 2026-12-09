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
    pub(super) notice: String,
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

    pub(super) fn open_path(&mut self, path: &str) -> Result<(), String> {
        self.require_clean()?;
        if path.trim().is_empty() { return Err("Choose a Python file first".into()); }
        let text = read_source_file(&PathBuf::from(path))
            .map_err(|error| format!("{path}: {error}"))?;
        self.path = path.into();
        self.saved = text.clone();
        self.text = text;
        Ok(())
    }

    pub(super) fn save(&mut self) -> Result<(), String> {
        if self.path.trim().is_empty() {
            return Err("Enter a model filename".into());
        }
        self.save_path(&self.path.clone())
    }

    pub(super) fn save_path(&mut self, path: &str) -> Result<(), String> {
        if path.trim().is_empty() { return Err("Choose a model filename".into()); }
        validate_source(&self.text)?;
        std::fs::write(path, &self.text).map_err(|error| format!("Save {path}: {error}"))?;
        self.path = path.into();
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

    pub(super) fn draw_source(&mut self, ui: &mut egui::Ui) {
        let title = if self.path.is_empty() { "Untitled" } else { &self.path };
        ui.horizontal(|ui| {
            ui.label(format!("{title}{}", if self.dirty() { " *" } else { "" }));
            if !self.notice.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &self.notice);
            }
        });
        ui.separator();
        egui::ScrollArea::both().id_salt("model-source-scroll").show(ui, |ui| {
            let height = ui.available_height().max(240.0);
            let width = ui.available_width().max(200.0);
            ui.add_sized([width, height], egui::TextEdit::multiline(&mut self.text)
                .code_editor().desired_width(f32::INFINITY).desired_rows(20));
        });
    }
}
