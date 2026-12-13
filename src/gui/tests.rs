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


#[test]
fn shared_workbench_dispatch_reports_actual_submission_and_refuses_busy_or_invalid_calls() {
    use serde_json::json;
    use std::time::Duration;
    let (mut client, worker)=crate::connection::Worker::start().unwrap();
    let mut view=View::default();
    view.editor.set_text("from cbpf import Box\nmodel = Box(1,2,3)".into());
    let args=json!({});
    assert_eq!(view.dispatch_workbench(&mut client,"connection.status",&args).unwrap(),
        json!({"state":"disconnected","pending_action_id":null,"observation":null}));
    for name in ["model.run","parameters.apply","connection.check","connection.disconnect","engine.execute"] {
        assert!(view.dispatch_workbench(&mut client,name,&args).is_err(),"{name}");
        assert!(!client.pending());
    }
    assert!(view.dispatch_workbench(&mut client,"connection.status",&json!({"extra":true})).is_err());

    // A directory is not a token file. This exercises the real worker's
    // submission and failure path without making an external connection.
    view.manual_connection=true;
    view.port="1".into();
    let directory=tempfile::tempdir().unwrap();
    view.token_file=directory.path().to_str().unwrap().into();
    let reply=view.dispatch_workbench(&mut client,"connection.connect",&args).unwrap();
    let id=reply["action_id"].as_u64().unwrap();
    assert_eq!(reply["status"],"submitted");
    assert_eq!(view.dispatch_workbench(&mut client,"connection.status",&args).unwrap(),
        json!({"state":"connecting","pending_action_id":id,"observation":null}));
    assert!(view.dispatch_workbench(&mut client,"connection.connect",&args).is_err());
    let event=client.wait(Duration::from_secs(5)).unwrap();
    assert_eq!(event.id,id);
    view.apply(event);
    assert_eq!(view.dispatch_workbench(&mut client,"connection.status",&args).unwrap(),
        json!({"state":"failed","pending_action_id":null,"observation":null}));
    assert!(view.message.contains("regular file"));
    let disconnect=view.dispatch_workbench(&mut client,"connection.disconnect",&args).unwrap();
    let event=client.wait(Duration::from_secs(5)).unwrap();
    assert_eq!(disconnect["action_id"].as_u64(),Some(event.id));
    view.apply(event);
    assert_eq!(client.state(),State::Disconnected);
    worker.shutdown().unwrap();
}

#[test]
fn window_title_uses_product_version() {
    assert_eq!(window_title(), concat!("CBPF Remote v", env!("CARGO_PKG_VERSION")));
}
