use super::*;
use crate::connection::{Event, Outcome, State};
use crate::model_run::ModelSource;

#[test]
fn configuration_validates_port_and_path() {
    let mut view = View::default();
    assert!(view.config().is_err());
    view.port = "65536".into();
    view.token_file = "control.token".into();
    assert!(view.config().is_err());
    view.port = "1234".into();
    assert_eq!(view.config().unwrap().port, 1234);
    view.token_file.clear();
    assert!(view.config().is_err());
}
#[test]
fn create_box_unavailable_without_connection_and_failure_displayed() {
    let (mut client, worker) = crate::connection::Worker::start().unwrap();
    let mut view = View::default();
    view.create_box(&mut client);
    assert!(!client.pending());
    assert_eq!(client.state(), State::Disconnected);
    view.apply(Event { id: 1, outcome: Outcome::BoxFailed(crate::connection::BoxFailure {
        step: "solid.box", document_id: Some("new-tab".into()),
        reason: "Kernel refused".into(), disposition: crate::verification::box_fixture::Disposition::Refused,
    }) });
    assert!(view.message.contains("solid.box"));
    assert!(view.message.contains("new-tab"));
    assert!(view.message.contains("Kernel refused"));
    assert!(view.snapshot.is_none() && view.box_result.is_none());
    worker.shutdown().unwrap();
}

#[test]
fn editor_captures_unsaved_text_and_protects_it() {
    let path = std::env::temp_dir().join(format!("cbpf-editor-test-{}.py", std::process::id()));
    std::fs::write(&path, "original = 60").unwrap();
    let mut view = View::default();
    let filename = path.to_string_lossy().into_owned();
    view.editor.python = "python".into();
    view.editor.cbpf_source = "checkout".into();
    view.editor.open_path(&filename).unwrap();
    view.editor.text = "edited = 45".into();
    assert!(view.editor.dirty());
    assert!(view.editor.open_path(&filename).is_err());
    assert!(view.editor.new_buffer().is_err());
    let input = view.editor.input().unwrap();
    view.editor.text = "later edit".into();
    let ModelSource::Text { text, .. } = input.source else { panic!("expected text"); };
    assert_eq!(text, "edited = 45");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "original = 60");
    view.editor.discard();
    assert!(!view.editor.dirty());
    view.editor.text = "saved = 42".into();
    view.editor.save().unwrap();
    assert!(!view.editor.dirty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "saved = 42");
    view.editor.new_buffer().unwrap();
    assert!(view.editor.text.is_empty());
    assert!(view.editor.input().is_err());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn model_run_is_unavailable_without_connection() {
    let (mut client, worker) = crate::connection::Worker::start().unwrap();
    let mut view = View::default();
    view.editor.python = "python".into();
    view.editor.cbpf_source = "checkout".into();
    view.editor.text = "from cbpf import Box\nmodel = Box(1,2,3)".into();
    view.run_model(&mut client);
    assert!(!client.pending());
    assert_eq!(client.state(), State::Disconnected);
    worker.shutdown().unwrap();
}

#[test]
fn failed_open_does_not_replace_current_filename_or_source() {
    let path = std::env::temp_dir().join(format!("cbpf-editor-open-{}.py", std::process::id()));
    std::fs::write(&path, "original = 60").unwrap();
    let mut editor = super::editor::Editor::default();
    let filename = path.to_string_lossy();
    editor.open_path(&filename).unwrap();
    let missing = path.join("missing.py");
    assert!(editor.open_path("").is_err());
    assert!(editor.open_path(&missing.to_string_lossy()).is_err());
    assert_eq!(editor.path, filename);
    assert_eq!(editor.text, "original = 60");
    editor.text = "edited = 45".into();
    assert!(editor.save_path(&missing.to_string_lossy()).is_err());
    assert_eq!(editor.path, filename);
    assert!(editor.dirty());
    editor.save().unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "edited = 45");
    std::fs::remove_file(path).unwrap();
}
