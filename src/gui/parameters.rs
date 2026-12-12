//! Parameter dock: render confirmed observations and local draft values.
use crate::parameters::{Draft, Snapshot};
use eframe::egui;

#[derive(Default)]
pub(super) struct Filter {
    dimensions: bool,
    favorites: bool,
    search: String,
}

pub(super) fn draw(ui: &mut egui::Ui, snapshot: &Snapshot, draft: &mut Draft,
                   filter: &mut Filter, enabled: bool, busy: bool) -> (usize, bool) {
    ui.label(format!("Observed document {} · revision {}", snapshot.document_id, snapshot.revision));
    if !enabled { ui.label("Source or connection changed; Run again before editing."); }
    let mut apply = false;
    ui.horizontal_wrapped(|ui| {
        let named = snapshot.rows.iter().filter(|r| r.named).count();
        ui.selectable_value(&mut filter.dimensions, false, format!("Named ({named})"));
        ui.selectable_value(&mut filter.dimensions, true, format!("Dimensions ({})", snapshot.rows.len()-named));
        ui.checkbox(&mut filter.favorites, "Key");
        ui.add(egui::TextEdit::singleline(&mut filter.search).hint_text("Filter").desired_width(120.0));
        apply = ui.add_enabled(enabled && draft.dirty(), egui::Button::new("Apply to new CAD tab")).clicked();
        if ui.add_enabled(!busy && draft.dirty(), egui::Button::new("Revert pending")).clicked() { draft.revert(); }
        ui.label("Apply leaves the Python source and earlier CAD tabs unchanged.");
    });
    let query = filter.search.trim().to_lowercase();
    let mut rendered = 0;
    egui::Grid::new("confirmed-parameters").striped(true).show(ui, |ui| {
        for title in ["Name", "Expression", "Value", "Unit", "New value", "Comment", "Used by"] { ui.strong(title); }
        ui.end_row();
        for row in &snapshot.rows {
            if row.named == filter.dimensions || (filter.favorites && !row.favorite)
                || (!query.is_empty() && ![&row.name,&row.expression,&row.comment,&row.unit,&row.used_by]
                    .iter().any(|field| field.to_lowercase().contains(&query))) { continue; }
            rendered += 1;
            ui.label(if row.favorite { format!("★ {}", row.name) } else { row.name.clone() });
            ui.label(&row.expression);
            ui.label(&row.value);
            ui.label(&row.unit);
            if let Some(confirmed) = row.editable_value {
                let mut value = draft.pending().get(&row.name).copied().unwrap_or(confirmed);
                ui.horizontal(|ui| {
                    if ui.push_id(&row.name, |ui| ui.add_enabled(enabled, egui::DragValue::new(&mut value).speed(0.1))).inner.changed() {
                        if let Err(error) = draft.set(snapshot, &row.name, value) { ui.colored_label(ui.visuals().error_fg_color, error); }
                    }
                    if draft.pending().contains_key(&row.name) { ui.label("Pending"); }
                });
            } else { ui.label("Read-only"); }
            ui.label(&row.comment);
            ui.label(&row.used_by);
            ui.end_row();
        }
    });
    if rendered == 0 { ui.label("No matching parameters."); }
    (rendered, apply)
}
