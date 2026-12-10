//! Resizable local folder pane. Reuses the established workbench Explorer layout.

use crate::explorer::{Entry, Scan, PROJECT_FILENAME};
use eframe::egui;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct ExplorerPane {
    pub(super) visible: bool,
    scan: Scan,
}

pub(super) enum Action {
    OpenFolder,
    Refresh,
    OpenSource(PathBuf),
    OpenProject(PathBuf),
}

impl ExplorerPane {
    pub(super) fn root(&self) -> Option<&Path> { self.scan.inventory().map(|tree| tree.root.as_path()) }
    pub(super) fn busy(&self) -> bool { self.scan.busy() }

    pub(super) fn contains_entry(&self, path: &Path) -> bool {
        fn contains(entries: &[Entry], path: &Path) -> bool {
            entries.iter().any(|entry| entry.path == path ||
                entry.children.as_ref().is_some_and(|children| contains(children, path)))
        }
        self.scan.inventory().is_some_and(|tree| contains(&tree.entries, path))
    }
    pub(super) fn poll(&mut self) -> Option<Result<(), String>> { self.scan.poll() }

    pub(super) fn start(&mut self, root: PathBuf, ctx: &egui::Context) -> Result<(), String> {
        self.visible = true;
        let wake = ctx.clone();
        self.scan.start(root, move || wake.request_repaint())
    }

    pub(super) fn source_path(&self, path: &Path) -> Result<PathBuf, String> {
        self.scan.inventory().ok_or("Explorer folder not selected".to_owned())?.source_path(path)
    }

    pub(super) fn project_path(&self, path: &Path) -> Result<PathBuf, String> {
        self.scan.inventory().ok_or("Explorer folder not selected".to_owned())?.project_path(path)
    }

    pub(super) fn draw(&mut self, root: &mut egui::Ui, active: Option<&Path>, enabled: bool) -> Option<Action> {
        if !self.visible { return None; }
        let can_open = enabled && !self.busy();
        let mut action = None;
        let mut hide = false;
        egui::Panel::left("local-explorer").resizable(true).default_size(230.0)
            .size_range(150.0..=450.0).show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Explorer");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        hide=ui.add(egui::Button::new("×").frame(false).min_size(egui::vec2(20.0,20.0)))
                            .on_hover_text("Hide Explorer").clicked();
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(can_open, egui::Button::new("Open…").frame(false)).clicked() {
                        action = Some(Action::OpenFolder);
                    }
                    if ui.add_enabled(can_open && self.root().is_some(), egui::Button::new("Refresh").frame(false)).on_hover_text("Refresh folder inventory").clicked() {
                        action = Some(Action::Refresh);
                    }
                });
                if self.busy() { ui.spinner(); }
                if let Some(tree) = self.scan.inventory() {
                    let name=tree.root.file_name().unwrap_or(tree.root.as_os_str()).to_string_lossy();
                    ui.add(egui::Label::new(egui::RichText::new(name.as_ref()).strong()).truncate())
                        .on_hover_text(tree.root.display().to_string());
                    if tree.incomplete { ui.colored_label(ui.visuals().warn_fg_color, "Some entries were skipped or the scan limit was reached."); }
                    ui.separator();
                    egui::ScrollArea::both().id_salt("explorer-tree").auto_shrink([false,false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y=2.0;
                        for entry in &tree.entries { show_entry(ui, entry, active, can_open, &mut action); }
                    });
                } else { ui.label("Open a folder to browse local CAD source."); }
            });
        if hide { self.visible = false; }
        action
    }
}

fn show_entry(ui: &mut egui::Ui, entry: &Entry, active: Option<&Path>, enabled: bool, action: &mut Option<Action>) {
    let name = entry.path.file_name().unwrap_or(entry.path.as_os_str()).to_string_lossy();
    if let Some(children) = &entry.children {
        egui::CollapsingHeader::new(name.as_ref()).id_salt(&entry.path)
            .default_open(active.is_some_and(|path| path.starts_with(&entry.path)))
            .show(ui, |ui| {
                for child in children { show_entry(ui, child, active, enabled, action); }
            });
    } else if entry.path.extension().and_then(|value| value.to_str()) == Some("py") {
        let response = ui.push_id(&entry.path, |ui| ui.add_enabled_ui(enabled, |ui|
            ui.add(egui::Button::selectable(active == Some(entry.path.as_path()),name.as_ref()).frame(false).min_size(egui::vec2(ui.available_width(),22.0))).on_hover_text(entry.path.display().to_string())).inner).inner;
        if response.double_clicked() { *action = Some(Action::OpenSource(entry.path.clone())); }
    } else if name == PROJECT_FILENAME {
        let response = ui.push_id(&entry.path, |ui| ui.add_enabled_ui(enabled, |ui|
            ui.add(egui::Button::selectable(false,name.as_ref()).frame(false).min_size(egui::vec2(ui.available_width(),22.0))).on_hover_text("Double-click to open project settings")).inner).inner;
        if response.double_clicked() { *action = Some(Action::OpenProject(entry.path.clone())); }
    } else { ui.label(egui::RichText::new(name.as_ref()).weak()).on_hover_text(entry.path.display().to_string()); }
}
