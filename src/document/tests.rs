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

#[test]
fn closing_by_id_preserves_selection_and_requires_explicit_discard() {
    let mut editor = Editor::default();
    let first = editor.active_id();
    editor.new_buffer().unwrap();
    let second = editor.active_id();
    editor.set_text("unsaved second".into());
    editor.new_buffer().unwrap();
    let third = editor.active_id();
    editor.set_text("active third".into());
    editor.close_tab(first, false).unwrap();
    assert_eq!(editor.active_id(), third);
    assert!(editor.close_tab(second, false).is_err());
    assert!(editor.contains_dirty_source("unsaved second"));
    assert_eq!(editor.active_id(), third);
    editor.close_tab(second, true).unwrap();
    assert_eq!(editor.active_id(), third);
    assert_eq!(editor.text(), "active third");
    assert!(editor.close_tab(first, true).is_err());
    editor.close_tab(third, true).unwrap();
    assert_eq!(editor.tab_count(), 1);
    assert_ne!(editor.active_id(), third);
    assert!(editor.text().is_empty());
}

#[test]
fn save_before_close_targets_only_requested_tab() {
    let dir = Directory::new();
    let mut editor = Editor::default();
    let first = editor.active_id();
    editor.set_text("first draft".into());
    editor.new_buffer().unwrap();
    let second = editor.active_id();
    editor.set_text("second draft".into());
    assert!(editor.save_tab(first, dir.0.join("missing/new.py").to_str().unwrap()).is_err());
    assert_eq!(editor.active_id(), second);
    assert!(editor.contains_dirty_source("first draft"));
    let file = dir.0.join("first.py");
    editor.save_tab(first, file.to_str().unwrap()).unwrap();
    editor.close_tab(first, false).unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), "first draft");
    assert_eq!(editor.active_id(), second);
    assert_eq!(editor.text(), "second draft");
    assert!(editor.dirty());
}

#[test]
fn restored_text_does_not_revive_a_capture_and_noop_is_current() {
    let mut editor = Editor::default();
    editor.set_text("model = 1".into());
    let initial = editor.capture_source();
    editor.set_text("model = 1".into());
    assert!(editor.matches_run(&initial));
    editor.set_text("model = 2".into());
    editor.set_text("model = 1".into());
    assert!(!editor.matches_run(&initial));
    assert!(editor.run_description(&initial).contains("source changed"));
    let fresh = editor.capture_source();
    assert!(editor.matches_run(&fresh));
    let first = editor.active_id();
    editor.new_buffer().unwrap();
    editor.set_text("other".into());
    assert!(!editor.matches_run(&fresh));
    editor.select(first).unwrap();
    assert!(editor.matches_run(&fresh));
}

#[test]
fn open_reuse_save_as_and_discard_advance_only_changed_source_identity() {
    let dir = Directory::new();
    let first = dir.0.join("first.py");
    let second = dir.0.join("second.py");
    fs::write(&first, "").unwrap();
    let mut editor = Editor::default();
    let blank = editor.capture_source();
    editor.open_path(first.to_str().unwrap()).unwrap();
    assert_ne!(editor.active_id(), blank.id);
    assert_eq!(editor.tab_count(), 1);
    assert!(!editor.matches_run(&blank));
    editor.set_text("model = 1".into());
    let before_save = editor.capture_source();
    editor.save().unwrap();
    assert!(editor.matches_run(&before_save));
    editor.save_path(second.to_str().unwrap()).unwrap();
    assert!(!editor.matches_run(&before_save));
    editor.save_path(first.to_str().unwrap()).unwrap();
    assert!(!editor.matches_run(&before_save));
    let saved = editor.capture_source();
    editor.discard();
    assert!(editor.matches_run(&saved));
    editor.set_text("model = 2".into());
    editor.discard();
    assert_eq!(editor.text(), "model = 1");
    assert!(!editor.matches_run(&saved));
}

#[test]
fn exhausted_revision_cannot_match_or_capture_run() {
    let mut editor = Editor::default();
    editor.set_text("model = 1".into());
    editor.current_mut().revision = u64::MAX - 1;
    let last = editor.capture_source();
    assert!(editor.matches_run(&last));
    editor.set_text("model = 2".into());
    assert_eq!(editor.current().revision, u64::MAX);
    assert!(!editor.matches_run(&last));
    assert!(!editor.matches_run(&editor.capture_source()));
    assert!(editor.capture_run().is_err());
    editor.set_text("model = 1".into());
    assert_eq!(editor.current().revision, u64::MAX);
}

#[test]
fn agent_origin_invalidates_identical_capture_and_remains_restrictive() {
    let dir = Directory::new();
    let path = dir.0.join("agent.py");
    let mut editor = Editor::default();
    editor.set_text("model = 1".into());
    let unknown = editor.capture_source();
    assert_eq!(unknown.origin, SourceOrigin::Unknown);
    editor.accept_agent_source(&unknown, "model = 1".into()).unwrap();
    let agent = editor.capture_source();
    assert_eq!(agent.origin, SourceOrigin::Agent);
    assert!(!editor.matches_run(&unknown));
    assert!(editor.accept_agent_source(&unknown, "stale".into()).is_err());
    assert!(editor.matches_run(&agent));
    editor.set_text("model = 2".into());
    editor.set_text("model = 1".into());
    assert_eq!(editor.capture_source().origin, SourceOrigin::Agent);
    editor.save_path(path.to_str().unwrap()).unwrap();
    editor.set_text("local edit".into());
    editor.discard();
    assert_eq!(editor.text(), "model = 1");
    assert_eq!(editor.capture_source().origin, SourceOrigin::Agent);
    let agent_tab = editor.active_id();
    editor.new_buffer().unwrap();
    assert_eq!(editor.capture_source().origin, SourceOrigin::Unknown);
    editor.select(agent_tab).unwrap();
    assert_eq!(editor.capture_source().origin, SourceOrigin::Agent);
    editor.close_tab(agent_tab, false).unwrap();
    editor.open_path(path.to_str().unwrap()).unwrap();
    // An ordinary source file is not independent proof of native trust.
    assert_eq!(editor.capture_source().origin, SourceOrigin::Unknown);
}

#[test]
fn invalid_agent_replacement_preserves_origin_and_revision() {
    let mut editor = Editor::default();
    editor.set_text("local".into());
    let original = editor.capture_source();
    assert!(editor.accept_agent_source(&original, "invalid\0source".into()).is_err());
    assert!(editor.matches_run(&original));
    assert_eq!(editor.capture_source().origin, SourceOrigin::Unknown);
    editor.accept_agent_source(&original, "agent replacement".into()).unwrap();
    assert_eq!(editor.text(), "agent replacement");
    assert_eq!(editor.capture_source().origin, SourceOrigin::Agent);
    assert!(!editor.matches_run(&original));
}


#[test]
fn agent_entry_cannot_enter_ordinary_interpreter() {
    let mut editor = Editor::default();
    editor.set_text("model = None".into());
    let capture = editor.capture_source();
    editor.accept_agent_source(&capture, "model = None".into()).unwrap();
    assert!(matches!(editor.capture_run(), Err(error) if error.contains("isolated execution")));
}
