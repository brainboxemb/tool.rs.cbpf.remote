//! Independent local source tabs. No rendering, CAD or file dialog dependencies.

use crate::model_run::{ModelInput, ModelSource, read_source_file, validate_source};
use std::path::{Path, PathBuf};

pub(super) struct Tab {
    pub(super) id: u64,
    pub(super) path: String,
    identity: Option<PathBuf>,
    pub(super) text: String,
    saved: String,
}

impl Tab {
    fn blank(id: u64) -> Self {
        Self { id, path: String::new(), identity: None, text: String::new(), saved: String::new() }
    }

    pub(super) fn dirty(&self) -> bool { self.text != self.saved }

    pub(super) fn label(&self) -> String {
        if self.path.is_empty() {
            format!("Untitled {}", self.id)
        } else {
            Path::new(&self.path).file_name().and_then(|name| name.to_str())
                .unwrap_or(&self.path).to_owned()
        }
    }

    fn pristine_blank(&self) -> bool { self.path.is_empty() && self.text.is_empty() && !self.dirty() }
}

/// Captured source metadata, not a reference to mutable editor text.
pub(in crate::gui) struct RunSource {
    id: u64,
    label: String,
    path: String,
    text: String,
}

impl RunSource {
    pub(in crate::gui) fn tab_id(&self) -> u64 { self.id }
    pub(in crate::gui) fn text(&self) -> &str { &self.text }
}

pub(in crate::gui) struct Editor {
    pub(super) tabs: Vec<Tab>,
    pub(super) active: usize,
    next_id: u64,
    pub(in crate::gui) notice: String,
}

impl Default for Editor {
    fn default() -> Self {
        Self { tabs: vec![Tab::blank(1)], active: 0, next_id: 2, notice: String::new() }
    }
}

fn existing_identity(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize().map_err(|error| format!("{}: {error}", path.display()))
}

fn save_identity(path: &Path) -> Result<PathBuf, String> {
    match path.canonicalize() {
        Ok(identity) => Ok(identity),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let name = path.file_name().ok_or("Choose a model filename")?;
            Ok(existing_identity(parent)?.join(name))
        }
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

impl Editor {
    fn current(&self) -> &Tab { &self.tabs[self.active] }
    fn current_mut(&mut self) -> &mut Tab { &mut self.tabs[self.active] }

    pub(in crate::gui) fn path(&self) -> &str { &self.current().path }
    pub(in crate::gui) fn identity(&self) -> Option<&Path> { self.current().identity.as_deref() }
    pub(in crate::gui) fn text(&self) -> &str { &self.current().text }
    pub(in crate::gui) fn set_text(&mut self, text: String) { self.current_mut().text = text; }
    pub(in crate::gui) fn dirty(&self) -> bool { self.current().dirty() }
    pub(in crate::gui) fn dirty_count(&self) -> usize { self.tabs.iter().filter(|tab| tab.dirty()).count() }
    pub(in crate::gui) fn any_dirty(&self) -> bool { self.dirty_count() != 0 }
    pub(in crate::gui) fn tab_count(&self) -> usize { self.tabs.len() }
    pub(in crate::gui) fn contains_dirty_source(&self, text: &str) -> bool {
        self.tabs.iter().any(|tab| tab.dirty() && tab.text == text)
    }

    fn allocate(&mut self) -> Result<u64, String> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or("Editor tab identifiers exhausted")?;
        Ok(id)
    }

    fn append(&mut self, tab: Tab) {
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
    }

    pub(in crate::gui) fn select(&mut self, id: u64) -> Result<(), String> {
        self.active = self.tabs.iter().position(|tab| tab.id == id).ok_or("Unknown source tab")?;
        self.notice.clear();
        Ok(())
    }

    pub(in crate::gui) fn new_buffer(&mut self) -> Result<(), String> {
        let id = self.allocate()?;
        self.append(Tab::blank(id));
        Ok(())
    }

    pub(in crate::gui) fn open_path(&mut self, path: &str) -> Result<(), String> {
        if path.trim().is_empty() { return Err("Choose a Python file first".into()); }
        let file = Path::new(path);
        let identity = existing_identity(file)?;
        if let Some(id) = self.tabs.iter().find(|tab| tab.identity.as_ref() == Some(&identity)).map(|tab| tab.id) {
            return self.select(id);
        }
        let text = read_source_file(file).map_err(|error| format!("{path}: {error}"))?;
        let reuse = self.tabs.len() == 1 && self.current().pristine_blank();
        let id = if reuse { self.current().id } else { self.allocate()? };
        let tab = Tab { id, path: path.into(), identity: Some(identity), saved: text.clone(), text };
        if reuse { self.tabs[self.active] = tab; } else { self.append(tab); }
        Ok(())
    }

    pub(in crate::gui) fn save(&mut self) -> Result<(), String> {
        if self.path().trim().is_empty() { return Err("Enter a model filename".into()); }
        self.save_path(&self.path().to_owned())
    }

    pub(in crate::gui) fn save_path(&mut self, path: &str) -> Result<(), String> {
        if path.trim().is_empty() { return Err("Choose a model filename".into()); }
        validate_source(self.text())?;
        let file = Path::new(path);
        let identity = save_identity(file)?;
        if self.tabs.iter().any(|tab| tab.id != self.current().id && tab.identity.as_ref() == Some(&identity)) {
            return Err("That file is already open in another tab".into());
        }
        std::fs::write(file, self.text()).map_err(|error| format!("Save {path}: {error}"))?;
        let tab = self.current_mut();
        tab.path = path.into();
        tab.identity = Some(identity);
        tab.saved = tab.text.clone();
        Ok(())
    }

    pub(in crate::gui) fn discard(&mut self) {
        let tab = self.current_mut();
        tab.text = tab.saved.clone();
    }

    pub(in crate::gui) fn active_id(&self) -> u64 { self.current().id }

    pub(in crate::gui) fn tab_details(&self, id: u64) -> Option<(String, String, bool)> {
        self.tabs.iter().find(|tab| tab.id == id)
            .map(|tab| (tab.label(), tab.path.clone(), tab.dirty()))
    }

    /// Save a specific tab without changing the selected source.
    pub(in crate::gui) fn save_tab(&mut self, id: u64, path: &str) -> Result<(), String> {
        let active = self.active;
        let index = self.tabs.iter().position(|tab| tab.id == id).ok_or("Unknown source tab")?;
        self.active = index;
        let result = self.save_path(path);
        self.active = active;
        result
    }

    pub(in crate::gui) fn close_tab(&mut self, id: u64, discard: bool) -> Result<(), String> {
        let index = self.tabs.iter().position(|tab| tab.id == id).ok_or("Unknown source tab")?;
        if self.tabs[index].dirty() && !discard {
            return Err("Save or discard changes before closing this tab".into());
        }
        if self.tabs.len() == 1 {
            let id = self.allocate()?;
            self.tabs[0] = Tab::blank(id);
        } else {
            self.tabs.remove(index);
            if index < self.active { self.active -= 1; }
            self.active = self.active.min(self.tabs.len() - 1);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::gui) fn close_active(&mut self) -> Result<(), String> {
        self.close_tab(self.active_id(), false)
    }

    /// Capture the editor identity and exact text, without requiring runnable Python.
    pub(in crate::gui) fn capture_source(&self) -> RunSource {
        let tab = self.current();
        let label = if tab.path.is_empty() { tab.label() } else { tab.path.clone() };
        RunSource { id: tab.id, label, path: tab.path.clone(), text: tab.text.clone() }
    }

    pub(in crate::gui) fn capture_run(&self) -> Result<(ModelInput, RunSource), String> {
        let tab = self.current();
        if tab.text.trim().is_empty() { return Err("Enter model source".into()); }
        validate_source(&tab.text)?;
        let input = ModelInput { source: ModelSource::Text {
            filename: if tab.path.is_empty() { format!("<editor-{}>", tab.id) } else { tab.path.clone() },
            text: tab.text.clone(),
        }};
        Ok((input, self.capture_source()))
    }

    pub(in crate::gui) fn matches_run(&self, source: &RunSource) -> bool {
        let tab = self.current();
        tab.id == source.id && tab.path == source.path && tab.text == source.text
    }

    pub(in crate::gui) fn run_description(&self, source: &RunSource) -> String {
        let suffix = match self.tabs.iter().find(|tab| tab.id == source.id) {
            None => " (source tab closed)",
            Some(tab) if tab.text != source.text || tab.path != source.path => " (source changed since Run)",
            Some(tab) if tab.id != self.current().id => " (another tab active)",
            Some(_) => "",
        };
        format!("Run source: {}{suffix}", source.label)
    }
}

#[cfg(test)]
mod tests;
