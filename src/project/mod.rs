//! Versioned project descriptor. This module owns configuration, not Python import resolution.
mod storage;
use storage as document_io;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub use crate::explorer::PROJECT_FILENAME as FILE_NAME;
const MAX_DESCRIPTOR: usize = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub schema: u32,
    #[serde(default,skip_serializing_if="String::is_empty")]
    pub entry: String,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub targets: Vec<Target>,
    #[serde(default)]
    pub import_paths: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub name: String,
    pub entry: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    schema: u32,
    entry: Option<String>,
    targets: Option<Vec<Target>>,
    #[serde(default)]
    import_paths: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Project {
    pub path: PathBuf,
    pub settings: Settings,
    pub source: String,
}

impl Settings {
    /// Serialize project settings using the standard YAML representation.
    pub fn to_yaml(&self) -> Result<String, String> {
        let source = serde_yaml_ng::to_string(self).map_err(|error| error.to_string())?;
        Self::parse(&source)?;
        Ok(source)
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        if source.len() > MAX_DESCRIPTOR { return Err("Project descriptor exceeds 64 KiB".into()); }
        let raw: Descriptor = serde_yaml_ng::from_str(source).map_err(|error| error.to_string())?;
        match raw.schema {
            1 if raw.entry.is_some() && raw.targets.is_none() => (),
            2 if raw.entry.is_none() && raw.targets.is_some() => (),
            _ => return Err("Expected schema 1 with entry or schema 2 with targets".into()),
        }
        let settings=Self{schema:raw.schema,entry:raw.entry.unwrap_or_default(),
            targets:raw.targets.unwrap_or_default(),import_paths:raw.import_paths};
        if settings.schema==1{validate_entry(&settings.entry)?;}
        else{
            if settings.targets.is_empty()||settings.targets.len()>128{return Err("Expected 1 to 128 project targets".into());}
            let mut names=std::collections::BTreeSet::new();
            let mut entries=std::collections::BTreeSet::new();
            for target in &settings.targets{
                if target.name.is_empty()||target.name.len()>128||target.name.trim()!=target.name
                    ||target.name.chars().any(char::is_control)||!names.insert(target.name.to_lowercase()){
                    return Err("Target names must be nonempty and unique".into());
                }
                validate_entry(&target.entry)?;
                if !entries.insert(&target.entry){return Err("Duplicate target entry".into());}
            }
        }
        if settings.import_paths.len() > 128 || settings.import_paths.iter().any(|path| !portable_relative(path)) {
            return Err("Expected at most 128 portable relative import paths".into());
        }
        Ok(settings)
    }
}

impl Project {
    /// Explicit local creation for a saved Python script. Never overwrite an existing descriptor.
    pub fn create(script: &Path) -> Result<Self, String> {
        let script = script.canonicalize().map_err(|error| error.to_string())?;
        let root = script.parent().ok_or("Script has no parent folder")?;
        let entry = script.file_name().and_then(|name| name.to_str()).ok_or("Non-UTF-8 script name")?;
        let settings = Settings { schema: 1, entry: entry.to_owned(), targets:Vec::new(), import_paths: Vec::new() };
        let source = settings.to_yaml()?;
        let path = root.join(FILE_NAME);
        let project = Self { path, settings, source };
        project.validate_entries()?;
        document_io::save(&project.path, &project.source, false)?;
        Ok(project)
    }

    /// Convert a user-selected folder to a portable path without resolving or expanding imports.
    pub fn relative_folder(&self, folder: &Path) -> Result<String, String> {
        let root = self.path.parent().ok_or("Project has no parent folder")?;
        let folder = folder.canonicalize().map_err(|error| error.to_string())?;
        if !folder.is_dir() { return Err("Select an existing directory".into()); }
        let base: Vec<_> = root.components().collect();
        let target: Vec<_> = folder.components().collect();
        let common = base.iter().zip(&target).take_while(|(a,b)| a == b).count();
        if common == 0 || !matches!(base.get(common - 1), Some(std::path::Component::RootDir | std::path::Component::Normal(_))) {
            return Err("Folder is on a different filesystem root; use a portable relative path".into());
        }
        let mut parts = vec![".."; base.len() - common];
        for part in &target[common..] {
            let std::path::Component::Normal(name) = part else { return Err("Invalid relative folder".into()); };
            let name = name.to_str().ok_or("Non-UTF-8 folder name")?;
            if name.contains(['*', '?', '[', ']']) { return Err("Folder name contains wildcard characters".into()); }
            parts.push(name);
        }
        let result = if parts.is_empty() { ".".to_owned() } else { parts.join("/") };
        if !portable_relative(&result) { return Err("Folder cannot be represented as a portable relative path".into()); }
        Ok(result)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        if path.file_name().and_then(|s| s.to_str()) != Some(FILE_NAME) {
            return Err("Select proj.yml".into());
        }
        if !std::fs::symlink_metadata(path).map_err(|error| error.to_string())?.file_type().is_file() {
            return Err("Project descriptor must be a regular file".into());
        }
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        if path.file_name().and_then(|s| s.to_str()) != Some(FILE_NAME) {
            return Err("Project descriptor points to another filename".into());
        }
        let source = document_io::read(&path)?;
        let settings = Settings::parse(&source)?;
        let project = Self { path, settings, source };
        project.validate_entries()?;
        Ok(project)
    }

    pub fn entry(&self) -> Result<PathBuf, String> { self.target_entry(0) }

    pub fn target_entry(&self,index:usize)->Result<PathBuf,String>{
        let entry=if self.settings.schema==1{
            if index!=0{return Err("Unknown project target".into());}
            &self.settings.entry
        }else{&self.settings.targets.get(index).ok_or("Unknown project target")?.entry};
        validate_entry(entry)?;
        let root = self.path.parent().ok_or("Project has no parent folder")?;
        let path = root.join(entry);
        let resolved = path.canonicalize().map_err(|error| format!("Project entry: {error}"))?;
        if !resolved.starts_with(root) || !resolved.is_file() || resolved != path {
            return Err("Project entry is not a regular file within the project".into());
        }
        Ok(resolved)
    }

    fn validate_entries(&self)->Result<(),String>{
        let count=if self.settings.schema==1{1}else{self.settings.targets.len()};
        let mut paths=std::collections::BTreeSet::new();
        for index in 0..count{
            if !paths.insert(self.target_entry(index)?){return Err("Duplicate resolved target entry".into());}
        }
        Ok(())
    }

    /// Capture the configured local workspace, not a file or execution grant.
    pub fn execution_imports(&self, explorer_root: Option<&Path>, index: usize) -> Result<crate::model_run::ProjectImports, String> {
        let directory = self.path.parent().ok_or("Project has no parent folder")?;
        let root = explorer_root.filter(|root| directory.starts_with(root)).unwrap_or(directory);
        if root.canonicalize().map_err(|error| error.to_string())? != root || !root.is_dir() {
            return Err("Invalid project workspace root".into());
        }
        self.target_entry(index)?;
        let entry = if self.settings.schema == 1 { &self.settings.entry }
            else { &self.settings.targets[index].entry };
        Ok(crate::model_run::ProjectImports {
            root: root.to_str().ok_or("Project workspace path must be UTF-8")?.to_owned(),
            directory: directory.to_str().ok_or("Project directory must be UTF-8")?.to_owned(),
            patterns: self.settings.import_paths.clone(),
            descriptor: self.source.clone(), entry: entry.clone(),
            buffers: Default::default(), restricted: Vec::new(), expected_fingerprint: None,
        })
    }

    /// Persist changed settings only, refusing to overwrite an externally edited descriptor.
    pub fn save_settings(&mut self, settings: &Settings) -> Result<(), String> {
        if self.path.canonicalize().map_err(|error| error.to_string())? != self.path
            || document_io::read(&self.path)? != self.source {
            return Err("Project descriptor changed on disk; reopen it before saving".into());
        }
        if settings == &self.settings { return Ok(()); }
        let source = settings.to_yaml()?;
        let candidate = Self { path: self.path.clone(), settings: settings.clone(), source };
        candidate.validate_entries()?;
        document_io::save(&self.path, &candidate.source, true)?;
        *self = candidate;
        Ok(())
    }
}

/// Search nearest descriptor inside the selected local Explorer root. A standalone file
/// without an Explorer root only checks its own directory. No project grants file access.
pub fn associated(script: &Path, explorer_root: Option<&Path>) -> Result<Option<PathBuf>, String> {
    let Some(parent) = script.parent() else { return Ok(None); };
    let boundary = explorer_root.filter(|root| parent.starts_with(root)).unwrap_or(parent);
    for folder in parent.ancestors() {
        let path = folder.join(FILE_NAME);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_file() => return Ok(Some(path)),
            Ok(_) => return Err(format!("Project descriptor is not a regular file: {}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(format!("Project descriptor: {error}")),
        }
        if folder == boundary { break; }
    }
    Ok(None)
}

fn validate_entry(entry:&str)->Result<(),String>{
    if !portable_relative(entry)||entry.split('/').any(|p|matches!(p,"."|".."|"")||p.contains(['*','?','[',']']))
        ||!entry.ends_with(".py"){
        return Err("Project entry must be a relative Python file inside the project".into());
    }
    Ok(())
}

fn portable_relative(path: &str) -> bool {
    !path.is_empty() && path.len() <= 4096 && path.trim() == path
        && !path.starts_with(['/', '~']) && !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control)
}

#[cfg(test)]
mod tests;
