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
                // Use the editor's actual layout rather than estimating row height.
                // This keeps blank lines, Unicode and wrapped rows aligned.
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let digits = (tab.text.bytes().filter(|&b| b == b'\n').count() + 1)
                    .to_string().len().max(3);
                let gutter_width = ui.painter().layout_no_wrap(
                    "0".repeat(digits), font.clone(), ui.visuals().text_color()).size().x + 12.0;
                ui.horizontal_top(|ui| {
                    let (_, gutter) = ui.allocate_space(egui::vec2(gutter_width, 0.0));
                    let edit_width = (width - gutter_width - ui.spacing().item_spacing.x).max(100.0);
                    let output = egui::TextEdit::multiline(&mut tab.text)
                        .id(widget).code_editor().desired_width(f32::INFINITY).desired_rows(20)
                        .min_size(egui::vec2(edit_width, height)).show(ui);
                    let gutter = egui::Rect::from_min_max(
                        egui::pos2(gutter.left(), output.response.rect.top()),
                        egui::pos2(gutter.right(), output.response.rect.bottom()));
                    let clip = ui.clip_rect().intersect(gutter);
                    let painter = ui.painter().with_clip_rect(clip);
                    for (row, number) in output.galley.rows.iter().zip(
                        logical_line_numbers(output.galley.rows.iter().map(|row| row.ends_with_newline))) {
                        let y = output.galley_pos.y + row.rect().center().y;
                        if let Some(number) = number.filter(|_| y >= clip.top() - font.size && y <= clip.bottom() + font.size) {
                            painter.text(egui::pos2(gutter.right() - 6.0, y),
                                egui::Align2::RIGHT_CENTER, number.to_string(),
                                font.clone(), ui.visuals().weak_text_color());
                        }
                    }
                });
            });
        });
    }
}


/// Each visual row receives the logical source number only at paragraph start.
fn logical_line_numbers(rows: impl Iterator<Item = bool>) -> impl Iterator<Item = Option<usize>> {
    let mut line = 1;
    let mut start = true;
    rows.map(move |ends_with_newline| {
        let number = start.then_some(line);
        if ends_with_newline { line += 1; }
        start = ends_with_newline;
        number
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_numbers_follow_logical_lines_not_wrapped_rows() {
        let numbers = |rows: &[bool]| logical_line_numbers(rows.iter().copied()).collect::<Vec<_>>();
        assert_eq!(numbers(&[false]), vec![Some(1)]); // empty source
        assert_eq!(numbers(&[true, true, false]), vec![Some(1), Some(2), Some(3)]);
        assert_eq!(numbers(&[false, false, true, false, true, false]),
            vec![Some(1), None, None, Some(2), None, Some(3)]);
    }
}
