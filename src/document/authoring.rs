//! Model authoring uses the existing editor tabs and restrictive source origin.
use super::{Editor, Tab, validate_source};

impl Tab {
    pub(crate) fn revision(&self) -> u64 { self.revision }
}

impl Editor {
    /// Create an unsaved named model without changing the selected editor.
    pub(crate) fn create_agent_model(&mut self, name: &str, source: &str) -> Result<u64, String> {
        if name.trim().is_empty() || name.trim() != name || name.len() > 128 ||
            name.chars().any(char::is_control) {
            return Err("Model name must contain 1–128 UTF-8 bytes without control characters or surrounding whitespace".into());
        }
        validate_source(source)?;
        let id = self.allocate()?;
        let mut tab = Tab::blank(id);
        tab.name = Some(name.to_owned());
        tab.set_agent_text(source.to_owned());
        self.tabs.push(tab);
        Ok(id)
    }

    /// The caller checks the session grant; the owner checks the exact revision.
    pub(crate) fn update_agent_model(&mut self, id: u64, revision: u64, source: &str) -> Result<(), String> {
        validate_source(source)?;
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id).ok_or("Unknown model")?;
        if tab.revision == u64::MAX || tab.revision != revision { return Err("Stale model revision".into()); }
        tab.set_agent_text(source.to_owned());
        Ok(())
    }
}
