//! Local folder inventory, independent of GUI and CAD execution.
//! Adapted from the previous Remote inventory at revision 6a236ac3.
mod scan;
pub use scan::Scan;

use std::{fs, path::{Path, PathBuf}};

pub const PROJECT_FILENAME: &str = "proj.yml";
const MAX_ENTRIES: usize = 4096;
const MAX_DEPTH: usize = 24;

#[derive(Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub children: Option<Vec<Entry>>,
}

#[derive(Debug)]
pub struct Inventory {
    pub root: PathBuf,
    pub entries: Vec<Entry>,
    pub incomplete: bool,
}

impl Inventory {
    pub fn scan(root: &Path) -> Result<Self, String> {
        Self::scan_with_limits(root, MAX_ENTRIES, MAX_DEPTH)
    }

    fn scan_with_limits(root: &Path, max_entries: usize, max_depth: usize) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        if !root.is_dir() { return Err("Select an existing folder".into()); }
        let mut budget = max_entries;
        let mut incomplete = false;
        let entries = scan_dir(&root, &root, 0, max_depth, &mut budget, &mut incomplete)
            .map_err(|e| format!("Cannot read folder: {e}"))?;
        Ok(Self { root, entries, incomplete })
    }

    /// Recheck a selected editable text path before handing it to the editor.
    pub fn source_path(&self, path: &Path) -> Result<PathBuf, String> {
        if !matches!(path.extension().and_then(|s| s.to_str()), Some("py" | "yml" | "yaml")) {
            return Err("Only Python and YAML files can be opened in the editor".into());
        }
        self.checked_file(path)
    }

    pub fn project_path(&self, path: &Path) -> Result<PathBuf, String> {
        if path.file_name().and_then(|s| s.to_str()) != Some(PROJECT_FILENAME) {
            return Err("Select proj.yml".into());
        }
        self.checked_file(path)
    }

    fn checked_file(&self, path: &Path) -> Result<PathBuf, String> {
        let resolved = path.canonicalize().map_err(|e| e.to_string())?;
        if resolved != path || !resolved.starts_with(&self.root) || !resolved.is_file() {
            return Err("File moved or is outside the Explorer folder".into());
        }
        Ok(resolved)
    }
}

fn scan_dir(root: &Path, dir: &Path, depth: usize, max_depth: usize, budget: &mut usize, incomplete: &mut bool)
    -> std::io::Result<Vec<Entry>>
{
    if depth >= max_depth { *incomplete = true; return Ok(vec![]); }
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)? {
        if *budget == 0 { *incomplete = true; break; }
        *budget -= 1;
        let Ok(item) = item else { *incomplete = true; continue; };
        let name = item.file_name();
        if matches!(name.to_str(), Some(".git" | "__pycache__" | ".venv")) { continue; }
        let path = item.path();
        let Ok(kind) = item.file_type() else { *incomplete = true; continue; };
        if kind.is_symlink() { *incomplete = true; continue; }
        if !kind.is_dir() && !kind.is_file() { continue; }
        // Also refuse directory junctions / redirected entries whose canonical path differs.
        if path.canonicalize().ok().as_deref() != Some(path.as_path()) || !path.starts_with(root) {
            *incomplete = true; continue;
        }
        let children = if kind.is_dir() {
            match scan_dir(root, &path, depth + 1, max_depth, budget, incomplete) {
                Ok(children) => Some(children),
                Err(_) => { *incomplete = true; Some(vec![]) }
            }
        } else { None };
        entries.push(Entry { path, children });
    }
    entries.sort_by(|a, b| b.children.is_some().cmp(&a.children.is_some())
        .then_with(|| a.path.cmp(&b.path)));
    Ok(entries)
}

#[cfg(test)]
mod tests;
