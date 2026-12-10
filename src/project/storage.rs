//! Read bounded project descriptors and publish explicit saves atomically.

use super::MAX_DESCRIPTOR;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

pub(super) fn read(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| format!("Open project: {error}"))?;
    if !file.metadata().map_err(|error| error.to_string())?.is_file() {
        return Err("Project descriptor is not a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_DESCRIPTOR as u64 + 1).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_DESCRIPTOR { return Err("Project descriptor exceeds 64 KiB".into()); }
    String::from_utf8(bytes).map_err(|_| "Project descriptor is not UTF-8".into())
}

pub(super) fn save(path: &Path, source: &str, overwrite: bool) -> Result<(), String> {
    if source.len() > MAX_DESCRIPTOR { return Err("Project descriptor exceeds 64 KiB".into()); }
    let parent = path.parent().ok_or("Missing project directory")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    temporary.write_all(source.as_bytes()).map_err(|error| error.to_string())?;
    temporary.as_file().sync_all().map_err(|error| error.to_string())?;
    if overwrite {
        temporary.persist(path).map_err(|error| format!("Save project: {error}"))?;
    } else {
        temporary.persist_noclobber(path).map_err(|error| format!("Create project: {error}"))?;
    }
    Ok(())
}
