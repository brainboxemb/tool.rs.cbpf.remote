//! Explicit model input, shared by CLI files and the editor's text snapshots.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const SOURCE_FILE_LIMIT: usize = cbpf_remote_model_execution::MODEL_SOURCE_LIMIT;

pub struct ModelInput {
    pub source: ModelSource,
}

pub enum ModelSource {
    File(PathBuf),
    Captured(crate::document::RunSource),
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
    pub(super) fn read(self) -> Result<(String, String), String> {
        match self {
            Self::File(path) => {
                let filename = path.to_str().ok_or("Model filename must be UTF-8")?.to_owned();
                Ok((filename, read_source_file(&path)?))
            }
            Self::Captured(capture) => {
                // Known agent origin stays disabled until CAD effect/lifecycle qualification.
                // All admitted inputs use WASM; no source is elevated to native trust.
                if capture.is_agent_origin() {
                    return Err("Agent-authored source requires isolated WASM execution; no native fallback. No CAD document was created.".into());
                }
                let (filename, text) = capture.into_execution_text();
                validate_source(&text)?;
                Ok((filename, text))
            }
        }
    }
}
