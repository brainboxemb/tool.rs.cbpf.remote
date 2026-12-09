//! Single-document editor state and local source-file operations.
//! No GUI, interpreter, CAD connection or guest filesystem access.

use std::{
    fmt, fs::{self, File, OpenOptions}, io::{self, Read, Write},
    path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering},
};

pub use cbpf_remote_core::MAX_SOURCE_BYTES;
pub const EXAMPLE: &str = include_str!("../../../examples/model.py");
static TEMP_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub enum Error {
    DiscardRequired,
    OverwriteRequired,
    TooLarge,
    EmptySource,
    InvalidUtf8,
    InvalidSource,
    NotRegularFile,
    MissingPath,
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DiscardRequired => f.write_str("Discard unsaved source changes?"),
            Self::OverwriteRequired => f.write_str("Replace the existing or externally changed file?"),
            Self::TooLarge => f.write_str("Model source exceeds 64 KiB"),
            Self::EmptySource => f.write_str("Enter a model before running"),
            Self::InvalidUtf8 => f.write_str("Model file is not valid UTF-8"),
            Self::InvalidSource => f.write_str("Model source contains a NUL character"),
            Self::NotRegularFile => f.write_str("Choose a regular file, not a directory or link"),
            Self::MissingPath => f.write_str("Enter a model file path"),
            Self::Io(error) => write!(f, "Source file: {error}"),
        }
    }
}

impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self { Self::Io(error) }
}

pub struct Editor {
    source: String,
    baseline: String,
    path: Option<PathBuf>,
}

impl Default for Editor {
    fn default() -> Self {
        Self { source: EXAMPLE.into(), baseline: EXAMPLE.into(), path: None }
    }
}

impl Editor {
    pub fn source(&self) -> &str { &self.source }
    pub fn source_mut(&mut self) -> &mut String { &mut self.source }
    pub fn path(&self) -> Option<&Path> { self.path.as_deref() }
    pub fn dirty(&self) -> bool { self.source != self.baseline }

    pub fn new_model(&mut self, discard: bool) -> Result<(), Error> {
        self.check_discard(discard)?;
        *self = Self::default();
        Ok(())
    }

    fn check_discard(&self, discard: bool) -> Result<(), Error> {
        if self.dirty() && !discard { Err(Error::DiscardRequired) } else { Ok(()) }
    }

    pub fn open(&mut self, path: &Path, discard: bool) -> Result<(), Error> {
        self.check_discard(discard)?;
        let path = absolute(path)?;
        let source = read_source(&path)?;
        // Commit state only after the entire file has been read and validated.
        self.baseline = source.clone();
        self.source = source;
        self.path = Some(path);
        Ok(())
    }

    pub fn save(&mut self, path: &Path, overwrite: bool) -> Result<(), Error> {
        valid_source(&self.source)?;
        let path = absolute(path)?;
        let existing = match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => Some(metadata),
            Ok(_) => return Err(Error::NotRegularFile),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        if existing.as_ref().is_some_and(|metadata| metadata.permissions().readonly()) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Destination is read-only").into());
        }
        if existing.is_some() && !overwrite {
            // Saving the currently opened file is permitted only while its
            // bytes still match the saved baseline. Other destinations need
            // explicit replacement confirmation.
            if self.path.as_ref() != Some(&path)
                || read_source(&path).ok().as_deref() != Some(self.baseline.as_str()) {
                return Err(Error::OverwriteRequired);
            }
        }
        replace_file(&path, self.source.as_bytes(), existing.as_ref())?;
        self.baseline = self.source.clone();
        self.path = Some(path);
        Ok(())
    }

    pub fn snapshot(&self) -> Result<String, Error> {
        valid_source(&self.source)?;
        if self.source.trim().is_empty() { return Err(Error::EmptySource); }
        Ok(self.source.clone())
    }
}

fn absolute(path: &Path) -> Result<PathBuf, Error> {
    if path.as_os_str().is_empty() { return Err(Error::MissingPath); }
    Ok(std::path::absolute(path)?)
}

fn valid_source(source: &str) -> Result<(), Error> {
    if source.len() > MAX_SOURCE_BYTES { return Err(Error::TooLarge); }
    if source.contains('\0') { return Err(Error::InvalidSource); }
    Ok(())
}

fn read_source(path: &Path) -> Result<String, Error> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() { return Err(Error::NotRegularFile); }
    if metadata.len() > MAX_SOURCE_BYTES as u64 { return Err(Error::TooLarge); }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() { return Err(Error::NotRegularFile); }
    let mut bytes = Vec::new();
    file.take((MAX_SOURCE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_SOURCE_BYTES { return Err(Error::TooLarge); }
    let source = String::from_utf8(bytes).map_err(|_| Error::InvalidUtf8)?;
    valid_source(&source)?;
    Ok(source)
}

struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
}

fn replace_file(path: &Path, bytes: &[u8], existing: Option<&fs::Metadata>) -> Result<(), Error> {
    let parent = path.parent().ok_or(Error::MissingPath)?;
    // A temporary sibling allows a failed write to leave an existing file
    // intact. It is not a concurrent-editor locking protocol.
    for _ in 0..16 {
        let temp = parent.join(format!(".cbpf-source-{}-{}.tmp", std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };
        let cleanup = Temporary(temp);
        file.write_all(bytes)?;
        file.sync_all()?;
        if let Some(metadata) = existing {
            file.set_permissions(metadata.permissions())?;
        }
        drop(file);
        // Recheck target type before replacing it. The user owns these paths;
        // this check is not a guarantee against concurrent external edits.
        match fs::symlink_metadata(path) {
            Ok(metadata) if !metadata.is_file() => return Err(Error::NotRegularFile),
            Ok(_) if existing.is_none() => return Err(Error::OverwriteRequired),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        fs::rename(&cleanup.0, path)?;
        return Ok(());
    }
    Err(io::Error::other("Could not allocate temporary source file").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("cbpf-editor-{}-{}",std::process::id(),
                SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn new_and_snapshot_preserve_edit_until_confirmed() {
        let mut editor = Editor::default();
        assert_eq!(editor.source(),EXAMPLE);
        assert!(editor.path().is_none() && !editor.dirty());
        editor.source_mut().push_str("# change");
        assert!(editor.dirty());
        assert!(matches!(editor.new_model(false),Err(Error::DiscardRequired)));
        assert!(editor.snapshot().unwrap().ends_with("# change"));
        editor.new_model(true).unwrap();
        assert_eq!(editor.source(),EXAMPLE);
        assert!(!editor.dirty());
    }

    #[test]
    fn open_save_and_external_change_preserve_utf8_bytes() {
        let root = Directory::new();
        let path = root.0.join("model.py");
        let text = "# café\r\nfrom cbpf import Box\r\nmodel=Box(1,2,3)\r\n";
        fs::write(&path,text).unwrap();
        let mut editor = Editor::default();
        editor.open(&path,false).unwrap();
        assert_eq!(editor.source(),text);
        editor.source_mut().push_str("# saved\r\n");
        editor.save(&path,false).unwrap();
        assert!(!editor.dirty());
        assert_eq!(fs::read(&path).unwrap(),editor.source().as_bytes());
        fs::write(&path,"external").unwrap();
        editor.source_mut().push_str("# local");
        assert!(matches!(editor.save(&path,false),Err(Error::OverwriteRequired)));
        assert_eq!(fs::read_to_string(&path).unwrap(),"external");
        assert!(editor.dirty());
        editor.save(&path,true).unwrap();
        assert_eq!(fs::read(&path).unwrap(),editor.source().as_bytes());
        assert!(!editor.dirty());
    }

    #[test]
    fn invalid_open_and_failed_save_do_not_replace_current_buffer() {
        let root = Directory::new();
        let invalid = root.0.join("invalid.py");
        fs::write(&invalid,[0xff,0xfe]).unwrap();
        let large = root.0.join("large.py");
        fs::write(&large,vec![b'x';MAX_SOURCE_BYTES+1]).unwrap();
        let mut editor = Editor::default();
        editor.source_mut().push_str("# local");
        let original = editor.source().to_owned();
        assert!(matches!(editor.open(&invalid,true),Err(Error::InvalidUtf8)));
        assert!(matches!(editor.open(&large,true),Err(Error::TooLarge)));
        assert!(matches!(editor.open(&root.0,true),Err(Error::NotRegularFile)));
        assert!(editor.save(&root.0.join("missing/model.py"),true).is_err());
        assert_eq!(editor.source(),original);
        assert!(editor.dirty() && editor.path().is_none());
    }

    #[test]
    fn save_as_requires_overwrite_and_snapshot_is_bounded() {
        let root = Directory::new();
        let path = root.0.join("other.py");
        fs::write(&path,"keep").unwrap();
        let mut editor = Editor::default();
        assert!(matches!(editor.save(&path,false),Err(Error::OverwriteRequired)));
        assert_eq!(fs::read_to_string(&path).unwrap(),"keep");
        editor.save(&path,true).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(),EXAMPLE);
        *editor.source_mut() = " ".into();
        assert!(matches!(editor.snapshot(),Err(Error::EmptySource)));
        *editor.source_mut() = "x".repeat(MAX_SOURCE_BYTES+1);
        assert!(matches!(editor.snapshot(),Err(Error::TooLarge)));
        *editor.source_mut() = "x\0".into();
        assert!(matches!(editor.snapshot(),Err(Error::InvalidSource)));
    }
    #[test]
    fn read_only_destination_preserves_file_and_dirty_source() {
        let root = Directory::new();
        let path = root.0.join("read-only.py");
        fs::write(&path,"keep").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        let original_permissions = permissions.clone();
        permissions.set_readonly(true);
        fs::set_permissions(&path,permissions).unwrap();
        let mut editor = Editor::default();
        editor.source_mut().push_str("# local");
        let result = editor.save(&path,true);
        fs::set_permissions(&path,original_permissions).unwrap();
        assert!(matches!(result,Err(Error::Io(ref error)) if error.kind()==io::ErrorKind::PermissionDenied));
        assert_eq!(fs::read_to_string(&path).unwrap(),"keep");
        assert!(editor.dirty() && editor.path().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_open_and_save_are_refused() {
        let root = Directory::new();
        let target = root.0.join("target.py");
        let link = root.0.join("link.py");
        fs::write(&target,"keep").unwrap();
        std::os::unix::fs::symlink(&target,&link).unwrap();
        let mut editor = Editor::default();
        editor.source_mut().push_str("# local");
        let before = editor.source().to_owned();
        assert!(matches!(editor.open(&link,true),Err(Error::NotRegularFile)));
        assert!(matches!(editor.save(&link,true),Err(Error::NotRegularFile)));
        assert_eq!(editor.source(),before);
        assert!(editor.dirty() && editor.path().is_none());
        assert_eq!(fs::read_to_string(&target).unwrap(),"keep");
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    }

}
