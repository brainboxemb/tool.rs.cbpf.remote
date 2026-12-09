use super::*;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("CBPF editor tabs {} {stamp}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Directory {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn dirty_tabs_remain_independent_and_reopen_selects_existing_source() {
    let dir = Directory::new();
    let first = dir.0.join("first.py");
    let second = dir.0.join("second.py");
    fs::write(&first, "original = 60").unwrap();
    fs::write(&second, "other = 10").unwrap();
    let mut editor = Editor::default();
    editor.open_path(first.to_str().unwrap()).unwrap();
    let first_id = editor.current().id;
    editor.set_text("edited = 45".into());
    editor.open_path(second.to_str().unwrap()).unwrap();
    let second_id = editor.current().id;
    assert_ne!(first_id, second_id);
    assert!(!editor.dirty() && editor.any_dirty());
    editor.set_text("other = 20".into());
    let alias = dir.0.join(".").join("first.py");
    editor.open_path(alias.to_str().unwrap()).unwrap();
    assert_eq!(editor.current().id, first_id);
    assert_eq!(editor.text(), "edited = 45");
    assert_eq!(editor.tabs.len(), 2);
    assert!(editor.close_active().is_err());
    editor.save().unwrap();
    assert_eq!(fs::read_to_string(&first).unwrap(), "edited = 45");
    editor.close_active().unwrap();
    assert_eq!(editor.current().id, second_id);
    assert_eq!(editor.text(), "other = 20");
    assert!(editor.dirty());
    editor.discard();
    assert!(!editor.any_dirty());
    editor.close_active().unwrap();
    assert_ne!(editor.current().id, first_id);
    assert_ne!(editor.current().id, second_id);
    assert!(editor.path().is_empty() && editor.text().is_empty());
}

#[test]
fn failed_open_save_collision_and_new_preserve_other_sources() {
    let dir = Directory::new();
    let first = dir.0.join("first.py");
    let second = dir.0.join("second.py");
    fs::write(&first, "one").unwrap();
    fs::write(&second, "two").unwrap();
    let mut editor = Editor::default();
    editor.open_path(first.to_str().unwrap()).unwrap();
    editor.set_text("dirty one".into());
    editor.open_path(second.to_str().unwrap()).unwrap();
    let second_id = editor.current().id;
    editor.set_text("dirty two".into());
    assert!(editor.save_path(first.to_str().unwrap()).is_err());
    assert!(editor.save_path(dir.0.join("missing/new.py").to_str().unwrap()).is_err());
    assert!(editor.open_path("").is_err());
    assert!(editor.open_path(dir.0.join("missing.py").to_str().unwrap()).is_err());
    assert_eq!(editor.current().id, second_id);
    assert_eq!(editor.path(), second.to_str().unwrap());
    assert_eq!(editor.text(), "dirty two");
    assert_eq!(fs::read_to_string(&first).unwrap(), "one");
    assert_eq!(fs::read_to_string(&second).unwrap(), "two");
    editor.new_buffer().unwrap();
    assert!(editor.text().is_empty() && editor.any_dirty());
    let new_id = editor.current().id;
    editor.set_text("third".into());
    let third = dir.0.join("third.py");
    editor.save_path(third.to_str().unwrap()).unwrap();
    assert_eq!(editor.current().id, new_id);
    assert_eq!(fs::read_to_string(third).unwrap(), "third");
    editor.select(second_id).unwrap();
    assert_eq!(editor.text(), "dirty two");
}

#[test]
fn run_snapshot_identifies_exact_source_even_after_switch_edit_or_close() {
    let mut editor = Editor::default();
    assert!(editor.capture_run().is_err());
    editor.set_text("model = 45".into());
    let first = editor.current().id;
    let (input, origin) = editor.capture_run().unwrap();
    assert!(editor.run_description(&origin).ends_with("Untitled 1"));
    editor.new_buffer().unwrap();
    assert!(editor.run_description(&origin).contains("another tab active"));
    editor.set_text("other = 99".into());
    editor.select(first).unwrap();
    editor.set_text("model = 60".into());
    assert!(editor.run_description(&origin).contains("source changed"));
    let ModelSource::Text { text, filename } = input.source else { panic!("expected text"); };
    assert_eq!(text, "model = 45");
    assert_eq!(filename, "<editor-1>");
    editor.discard();
    editor.close_active().unwrap();
    assert!(editor.run_description(&origin).contains("source tab closed"));
    assert_eq!(editor.text(), "other = 99");
}
