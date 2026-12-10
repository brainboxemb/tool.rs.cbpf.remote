//! Read-only API browser, adapted from the previous Remote reference window.
use crate::reference::{Catalog, Entry};
use eframe::egui;
use serde_json::Value;

#[derive(Default)]
pub(super) struct Browser {
    open: bool,
    query: String,
    category: Option<String>,
    selected: Option<String>,
    pub(super) rendered: Option<String>,
}

impl Browser {
    pub(super) fn open(&mut self) { self.open = true; }

    pub(super) fn search(&mut self, query: &str) { self.query = query.to_owned(); }

    pub(super) fn select(&mut self, id: &str) -> bool {
        if !Catalog::load().is_ok_and(|c| c.search(&self.query, self.category.as_deref())
            .iter().any(|e| e.id == id)) { return false; }
        self.selected = Some(id.to_owned());
        true
    }

    pub(super) fn signature(&self) -> Option<&'static str> {
        Catalog::load().ok()?.detail(self.selected.as_deref()?).map(|e| e.syntax.as_str())
    }

    pub(super) fn copy_signature(&self, ctx: &egui::Context) -> bool {
        if let Some(signature) = self.signature() { ctx.copy_text(signature.to_owned()); true } else { false }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context, assistant_ready: bool) -> Option<String> {
        if !self.open { return None; }
        let mut open = self.open;
        let mut close = false;
        let mut addition = None;
        egui::Window::new("CBPF API reference").open(&mut open)
            .default_width(680.0).default_height(530.0).resizable(true).show(ctx, |ui| {
                addition = self.content(ui, assistant_ready);
                ui.separator();
                close = ui.button("Close reference").clicked();
            });
        self.open = open && !close;
        addition
    }

    fn content(&mut self, ui: &mut egui::Ui, assistant_ready: bool) -> Option<String> {
        let catalog = match Catalog::load() {
            Ok(c) => c,
            Err(error) => { ui.colored_label(ui.visuals().error_fg_color, error); return None; }
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(&catalog.step);
            ui.label("Matches verified embedded CBPF");
            ui.small(&catalog.revision);
        });
        ui.small("Modeling API only. Browsing does not execute source.");
        ui.horizontal_wrapped(|ui| {
            ui.label("Search");
            ui.add(egui::TextEdit::singleline(&mut self.query).char_limit(128).desired_width(230.0)
                .hint_text("Name, signature or operation ID"));
            let selected_title = catalog.categories().find(|(id,_)| Some(*id)==self.category.as_deref())
                .map(|(_,title)| title).unwrap_or("All categories");
            egui::ComboBox::from_id_salt("reference-category").selected_text(selected_title).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.category, None, "All categories");
                for (id,title) in catalog.categories() {
                    ui.selectable_value(&mut self.category, Some(id.to_owned()), title);
                }
            });
        });
        let rows = catalog.search(&self.query, self.category.as_deref());
        ui.small(format!("{} matching entries", rows.len()));
        let mut chosen = None;
        egui::ScrollArea::vertical().id_salt("reference-list").max_height(130.0).show(ui, |ui| {
            for row in rows {
                if ui.selectable_label(self.selected.as_deref()==Some(row.id.as_str()),
                    format!("{} · {}",row.name,row.id)).clicked() { chosen=Some(row.id.clone()); }
            }
        });
        if let Some(id) = chosen { self.select(&id); }
        ui.separator();
        let height = (ui.ctx().content_rect().height()-340.0).clamp(110.0,300.0);
        let entry = self.selected.as_deref().and_then(|id| catalog.detail(id));
        self.rendered = entry.map(|e| e.id.clone());
        let mut addition = None;
        egui::ScrollArea::vertical().id_salt("reference-detail").max_height(height).show(ui, |ui| {
            if let Some(entry) = entry {
                ui.heading(&entry.name);
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(&entry.syntax);
                    if ui.button("Copy signature").clicked() { self.copy_signature(ui.ctx()); }
                    if ui.add_enabled(assistant_ready, egui::Button::new("Add to Assistant")).clicked() {
                        addition = Some(entry.id.clone());
                    }
                });
                show_detail(ui, entry);
            } else { ui.label("Select an operation or geometry type."); }
        });
        addition
    }
}

fn prose(ui: &mut egui::Ui, value: &Value) {
    if let Some(text) = value.as_str() { ui.label(text); }
}

fn show_detail(ui: &mut egui::Ui, entry: &Entry) {
    let detail = &entry.detail;
    prose(ui, &detail["description"]);
    if entry.geometry {
        for key in ["fields", "members", "values"] {
            if let Some(rows) = detail[key].as_array() {
                ui.strong(key);
                for row in rows {
                    if let Some(name) = row.as_str().or_else(||row["signature"].as_str()).or_else(||row["name"].as_str()) {
                        ui.label(name);
                    }
                    prose(ui, &row["description"]);
                }
            }
        }
    } else {
        if let Some(rows) = detail["parameters"].as_array() {
            ui.strong("Parameters");
            for row in rows {
                ui.label(format!("{}: {}",row["name"].as_str().unwrap_or("?"),row["type"].as_str().unwrap_or("")));
                prose(ui, &row["description"]);
                if let Some(unit) = row["unit"].as_str() { ui.small(format!("Unit: {unit}")); }
                if let Some(constraint) = row["constraint"].as_str() { ui.small(constraint); }
            }
        }
        if let Some(returns) = detail["returns"].as_str() { ui.strong(format!("Returns: {returns}")); }
        prose(ui, &detail["return_description"]);
    }
    for key in ["usage", "examples"] {
        if let Some(rows) = detail[key].as_array() {
            ui.strong(if key=="usage" {"Usage"} else {"Examples"});
            for row in rows {
                prose(ui, &row["description"]);
                prose(ui, &row["name"]);
                if let Some(code) = row["code"].as_str() {
                    ui.add(egui::Label::new(egui::RichText::new(code).monospace()).selectable(true));
                    if ui.button("Copy example").clicked() { ui.ctx().copy_text(code.to_owned()); }
                }
            }
        }
    }
}
