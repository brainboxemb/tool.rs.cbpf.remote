//! Editor rendering. Tab state is independent of egui.

mod state;
pub(super) use state::{Editor, RunSource};
use eframe::egui;

impl Editor {
    pub(super) fn widget_id(&self) -> egui::Id { egui::Id::new(("source-editor", self.tabs[self.active].id)) }

    pub(super) fn draw_source(&mut self, ui: &mut egui::Ui) {
        let selected = self.tabs[self.active].id;
        let mut requested = None;
        egui::ScrollArea::horizontal().id_salt("source-tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for tab in &self.tabs {
                    let title = format!("{}{}", tab.label(), if tab.dirty() { " *" } else { "" });
                    if ui.push_id(tab.id, |ui| ui.selectable_label(tab.id == selected, title))
                        .inner.on_hover_text(&tab.path).clicked() {
                        requested = Some(tab.id);
                    }
                }
            });
        });
        if let Some(id) = requested { let _ = self.select(id); }
        ui.separator();
        if !self.path().is_empty() { ui.label(self.path()); }
        if !self.notice.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.notice);
        }
        let widget = self.widget_id();
        let tab = &mut self.tabs[self.active];
        ui.push_id(("source-tab", tab.id), |ui| {
            egui::ScrollArea::both().id_salt("model-source-scroll").show(ui, |ui| {
                let height = ui.available_height().max(240.0);
                let width = ui.available_width().max(200.0);
                ui.add_sized([width, height], egui::TextEdit::multiline(&mut tab.text)
                    .id(widget).code_editor().desired_width(f32::INFINITY).desired_rows(20));
            });
        });
    }
}
