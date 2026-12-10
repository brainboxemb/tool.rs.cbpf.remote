use super::*;
use crate::connection::{Event, Outcome, State};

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
fn model_run_is_unavailable_without_connection() {
    let (mut client, worker) = crate::connection::Worker::start().unwrap();
    let mut view = View::default();
    view.editor.set_text("from cbpf import Box\nmodel = Box(1,2,3)".into());
    view.run_model(&mut client);
    assert!(!client.pending());
    assert_eq!(client.state(), State::Disconnected);
    worker.shutdown().unwrap();
}

