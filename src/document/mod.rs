//! Application document state. No rendering, CAD or file dialog dependencies.

use crate::model_run::{ModelInput, ModelSource, read_source_file, validate_source};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceOrigin { Unknown, Agent }

pub(crate) struct Tab {
    id: u64,
    revision: u64,
    origin: SourceOrigin,
    name: Option<String>,
    path: String,
    identity: Option<PathBuf>,
    text: String,
    saved: String,
}

impl Tab {
    fn blank(id: u64) -> Self {
        Self { id, revision: 0, origin: SourceOrigin::Unknown, name: None, path: String::new(), identity: None, text: String::new(), saved: String::new() }
    }

    pub(crate) fn id(&self) -> u64 { self.id }
    pub(crate) fn path(&self) -> &str { &self.path }
    pub(crate) fn text(&self) -> &str { &self.text }

    /// The trusted editor reports whether its text operation changed the buffer.
    /// No source copy is required during ordinary rendering.
    pub(crate) fn edit_text<R>(&mut self, edit: impl FnOnce(&mut String) -> (R, bool)) -> R {
        let (result, changed) = edit(&mut self.text);
        if changed { self.advance_revision(); }
        result
    }

    fn set_text(&mut self, text: String) {
        if self.text != text {
            self.text = text;
            self.advance_revision();
        }
    }

    fn set_agent_text(&mut self, text: String) {
        if self.origin != SourceOrigin::Agent || self.text != text {
            self.origin = SourceOrigin::Agent;
            self.text = text;
            self.advance_revision();
        }
    }

    fn advance_revision(&mut self) {
        // MAX is an exhausted, non-matchable revision, never a reusable identity.
        self.revision = self.revision.saturating_add(1);
    }

    fn matches_source(&self, source: &RunSource) -> bool {
        self.revision != u64::MAX && self.id == source.id && self.revision == source.revision
            && self.origin == source.origin && self.path == source.path && self.text == source.text
    }

    pub(crate) fn dirty(&self) -> bool { self.text != self.saved }

    pub(crate) fn label(&self) -> String {
        if self.path.is_empty() {
            self.name.clone().unwrap_or_else(|| format!("Untitled {}", self.id))
        } else {
            Path::new(&self.path).file_name().and_then(|name| name.to_str())
                .unwrap_or(&self.path).to_owned()
        }
    }

    fn pristine_blank(&self) -> bool { self.name.is_none() && self.path.is_empty() && self.text.is_empty() && !self.dirty() }
}

/// Captured source metadata, not a reference to mutable editor text.
pub(crate) struct RunSource {
    id: u64,
    revision: u64,
    origin: SourceOrigin,
    label: String,
    path: String,
    text: String,
}

impl RunSource {
    pub(crate) fn tab_id(&self) -> u64 { self.id }
    pub(crate) fn text(&self) -> &str { &self.text }
    #[cfg(test)]
    pub(crate) fn is_agent_origin(&self) -> bool { self.origin == SourceOrigin::Agent }
}

pub(crate) struct Editor {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    pub(crate) notice: String,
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

    pub(crate) fn path(&self) -> &str { &self.current().path }
    pub(crate) fn is_model(&self) -> bool { self.path().is_empty() || Path::new(self.path()).extension().and_then(|e| e.to_str()) == Some("py") }
    pub(crate) fn dirty_file(&self, path: &Path) -> bool {
        self.tabs.iter().any(|tab| tab.identity.as_deref() == Some(path) && tab.dirty())
    }
    pub(crate) fn refresh_clean_file(&mut self, path: &Path, text: &str) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.identity.as_deref() == Some(path) && !tab.dirty()) {
            tab.set_text(text.to_owned());
            tab.saved = text.to_owned();
        }
    }
    pub(crate) fn identity(&self) -> Option<&Path> { self.current().identity.as_deref() }
    pub(crate) fn text(&self) -> &str { &self.current().text }
    pub(crate) fn set_text(&mut self, text: String) { self.current_mut().set_text(text); }
    /// Accepting a proposal records its origin, not permission to execute it.
    pub(crate) fn accept_agent_source(&mut self, capture: &RunSource, replacement: String) -> Result<(), String> {
        if !self.is_model() { return Err("Select a Python model before accepting model source".into()); }
        if !self.matches_run(capture) { return Err("The active source changed before approval.".into()); }
        validate_source(&replacement)?;
        self.current_mut().set_agent_text(replacement);
        Ok(())
    }
    pub(crate) fn tabs(&self) -> &[Tab] { &self.tabs }
    pub(crate) fn active_tab_mut(&mut self) -> &mut Tab { self.current_mut() }
    pub(crate) fn dirty(&self) -> bool { self.current().dirty() }
    pub(crate) fn dirty_count(&self) -> usize { self.tabs.iter().filter(|tab| tab.dirty()).count() }
    pub(crate) fn any_dirty(&self) -> bool { self.dirty_count() != 0 }
    pub(crate) fn tab_count(&self) -> usize { self.tabs.len() }
    pub(crate) fn contains_dirty_source(&self, text: &str) -> bool {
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

    pub(crate) fn select(&mut self, id: u64) -> Result<(), String> {
        self.active = self.tabs.iter().position(|tab| tab.id == id).ok_or("Unknown source tab")?;
        self.notice.clear();
        Ok(())
    }

    pub(crate) fn new_buffer(&mut self) -> Result<(), String> {
        let id = self.allocate()?;
        self.append(Tab::blank(id));
        Ok(())
    }

    pub(crate) fn open_path(&mut self, path: &str) -> Result<(), String> {
        if path.trim().is_empty() { return Err("Choose a Python file first".into()); }
        let file = Path::new(path);
        let identity = existing_identity(file)?;
        if let Some(id) = self.tabs.iter().find(|tab| tab.identity.as_ref() == Some(&identity)).map(|tab| tab.id) {
            // An explicit reopen refreshes a clean YAML tab, not an unsaved draft.
            if matches!(file.extension().and_then(|e| e.to_str()), Some("yml" | "yaml"))
                && !self.dirty_file(&identity) {
                let text = read_source_file(file)?;
                self.refresh_clean_file(&identity, &text);
            }
            return self.select(id);
        }
        let text = read_source_file(file).map_err(|error| format!("{path}: {error}"))?;
        let reuse = self.tabs.len() == 1 && self.current().pristine_blank();
        // A new file is a different model even when it replaces the placeholder.
        // Never allow a model grant to follow the placeholder into another file.
        let id = self.allocate()?;
        let tab = Tab { id, revision: 0, origin: SourceOrigin::Unknown, name: None, path: path.into(), identity: Some(identity), saved: text.clone(), text };
        if reuse { self.tabs[self.active] = tab; } else { self.append(tab); }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn save(&mut self) -> Result<(), String> {
        if self.path().trim().is_empty() { return Err("Enter a model filename".into()); }
        self.save_path(&self.path().to_owned())
    }

    pub(crate) fn save_path(&mut self, path: &str) -> Result<(), String> {
        if path.trim().is_empty() { return Err("Choose a model filename".into()); }
        validate_source(self.text())?;
        let file = Path::new(path);
        let identity = save_identity(file)?;
        if self.tabs.iter().any(|tab| tab.id != self.current().id && tab.identity.as_ref() == Some(&identity)) {
            return Err("That file is already open in another tab".into());
        }
        let yaml = matches!(file.extension().and_then(|e| e.to_str()), Some("yml" | "yaml"));
        if yaml {
            if self.current().identity.as_ref() == Some(&identity) {
                if read_source_file(&identity)? != self.current().saved {
                    return Err("YAML file changed on disk; copy your draft or discard it before reopening".into());
                }
            } else if identity.exists() {
                return Err("Choose a new YAML filename or open the existing file before editing".into());
            }
        }
        if file.file_name().and_then(|n| n.to_str()) == Some(crate::project::FILE_NAME) {
            crate::project::save_text_descriptor(&identity, self.text(), identity.exists())?;
        } else {
            std::fs::write(file, self.text()).map_err(|error| format!("Save {path}: {error}"))?;
        }
        let tab = self.current_mut();
        if tab.path != path || tab.identity.as_ref() != Some(&identity) { tab.advance_revision(); }
        tab.path = path.into();
        tab.identity = Some(identity);
        tab.saved = tab.text.clone();
        Ok(())
    }

    pub(crate) fn discard(&mut self) {
        let tab = self.current_mut();
        tab.set_text(tab.saved.clone());
    }

    pub(crate) fn active_id(&self) -> u64 { self.current().id }

    pub(crate) fn tab_details(&self, id: u64) -> Option<(String, String, bool)> {
        self.tabs.iter().find(|tab| tab.id == id)
            .map(|tab| (tab.label(), tab.path.clone(), tab.dirty()))
    }

    /// Save a specific tab without changing the selected source.
    pub(crate) fn save_tab(&mut self, id: u64, path: &str) -> Result<(), String> {
        let active = self.active;
        let index = self.tabs.iter().position(|tab| tab.id == id).ok_or("Unknown source tab")?;
        self.active = index;
        let result = self.save_path(path);
        self.active = active;
        result
    }

    pub(crate) fn close_tab(&mut self, id: u64, discard: bool) -> Result<(), String> {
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
    pub(crate) fn close_active(&mut self) -> Result<(), String> {
        self.close_tab(self.active_id(), false)
    }

    /// Capture the editor identity and exact text, without requiring runnable Python.
    pub(crate) fn capture_source(&self) -> RunSource {
        let tab = self.current();
        let label = if tab.path.is_empty() { tab.label() } else { tab.path.clone() };
        RunSource { id: tab.id, revision: tab.revision, origin: tab.origin, label, path: tab.path.clone(), text: tab.text.clone() }
    }

    pub(crate) fn capture_run(&self) -> Result<(ModelInput, RunSource), String> {
        if !self.is_model() { return Err("Select a Python model before Run".into()); }
        let tab = self.current();
        if tab.revision == u64::MAX { return Err("Source revision identifiers exhausted".into()); }
        if tab.text.trim().is_empty() { return Err("Enter model source".into()); }
        validate_source(&tab.text)?;
        let input = ModelInput { source: ModelSource::Text {
            filename: if tab.path.is_empty() { format!("<editor-{}>", tab.id) } else { tab.path.clone() },
            text: tab.text.clone(),
        }};
        Ok((input, self.capture_source()))
    }

    pub(crate) fn matches_run(&self, source: &RunSource) -> bool {
        self.current().matches_source(source)
    }

    pub(crate) fn run_description(&self, source: &RunSource) -> String {
        let suffix = match self.tabs.iter().find(|tab| tab.id == source.id) {
            None => " (source tab closed)",
            Some(tab) if !tab.matches_source(source) => " (source changed since Run)",
            Some(tab) if tab.id != self.current().id => " (another tab active)",
            Some(_) => "",
        };
        format!("Run source: {}{suffix}", source.label)
    }
}

// The Assistant remains disabled until its execution and provider boundaries qualify.
#[cfg(test)]
mod authoring;
#[cfg(test)]
pub(crate) mod validation;

#[cfg(test)]
mod tests;
