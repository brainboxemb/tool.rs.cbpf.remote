//! Explicit model input, shared by CLI files and the editor's text snapshots.

pub use cbpf_remote_model_execution::ProjectImports;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const SOURCE_FILE_LIMIT: usize = cbpf_remote_model_execution::MODEL_SOURCE_LIMIT;

pub struct ModelInput {
    pub source: ModelSource,
}

pub enum ModelSource {
    File(PathBuf),
    Text { filename: String, text: String },
    Project { filename: String, text: String, imports: ProjectImports },
}

pub fn read_source_file(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| format!("Model file: {error}"))?;
    if !file.metadata().map_err(|error| error.to_string())?.is_file() {
        return Err("Model path is not a regular file".into());
    }
    let mut source = String::new();
    file.take(SOURCE_FILE_LIMIT as u64 + 1).read_to_string(&mut source)
        .map_err(|error| format!("Model source: {error}"))?;
    validate_source(&source)?;
    Ok(source)
}

pub fn validate_source(source: &str) -> Result<(), String> {
    if source.len() > SOURCE_FILE_LIMIT {
        return Err(format!("Model source exceeds the current {SOURCE_FILE_LIMIT}-byte limit"));
    }
    if source.contains('\0') {
        return Err("NUL in model source".into());
    }
    Ok(())
}

impl ModelSource {
    pub(super) fn read(self) -> Result<(String, String, Option<ProjectImports>), String> {
        match self {
            Self::File(path) => {
                let filename = path.to_str().ok_or("Model filename must be UTF-8")?.to_owned();
                Ok((filename, read_source_file(&path)?, None))
            }
            Self::Text { filename, text } => {
                validate_source(&text)?;
                Ok((filename, text, None))
            }
            Self::Project { filename, text, imports } => {
                validate_source(&text)?;
                Ok((filename, text, Some(imports)))
            }
        }
    }
}


/// Exact project identity retained by the ordinary workbench; not execution authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProjectBinding {
    root: String,
    directory: String,
    descriptor: String,
    entry: String,
}

impl ModelInput {
    pub(crate) fn project_binding(&self) -> Option<ProjectBinding> {
        match &self.source {
            ModelSource::Project { imports, .. } => Some(ProjectBinding {
                root: imports.root.clone(), directory: imports.directory.clone(),
                descriptor: imports.descriptor.clone(), entry: imports.entry.clone(),
            }),
            _ => None,
        }
    }
    pub fn bind_project_fingerprint(&mut self, previous: Option<&str>) -> Result<(), String> {
        match (&mut self.source, previous) {
            (ModelSource::Project { imports, .. }, Some(fingerprint)) => {
                imports.expected_fingerprint = Some(fingerprint.to_owned());
                Ok(())
            }
            (ModelSource::Project { .. }, None) | (_, Some(_)) =>
                Err("Project configuration changed since Run; run the project again".into()),
            (_, None) => Ok(()),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apply_requires_the_same_project_context() {
        let mut input = ModelInput { source: ModelSource::Text { filename:"model.py".into(), text:"model = None".into() } };
        assert!(input.bind_project_fingerprint(Some("previous")).is_err());
        assert!(input.bind_project_fingerprint(None).is_ok());
        let mut input = ModelInput { source: ModelSource::Project {
            filename:"model.py".into(), text:"model = None".into(),
            imports:ProjectImports { root:"root".into(), directory:"root".into(),
                patterns:vec![], descriptor:"schema: 1".into(), entry:"model.py".into(), buffers:Default::default(), restricted:vec![], expected_fingerprint:None }
        }};
        assert!(input.bind_project_fingerprint(None).is_err());
        input.bind_project_fingerprint(Some("previous")).unwrap();
        let ModelSource::Project { imports, .. } = input.source else { panic!("expected project"); };
        assert_eq!(imports.expected_fingerprint.as_deref(), Some("previous"));
    }
}
