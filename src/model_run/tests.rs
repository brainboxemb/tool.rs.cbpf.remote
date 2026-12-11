use super::*;
use cbpf_remote_control::Connection;
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn server(handler: impl FnOnce(BufReader<TcpStream>) + Send + 'static)
    -> (u16, thread::JoinHandle<()>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let worker = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        handler(BufReader::new(socket));
    });
    (port, worker)
}

fn request(stream: &mut BufReader<TcpStream>, name: &str, target: Option<&str>, result: Value) {
    let mut line = String::new();
    stream.read_line(&mut line).unwrap();
    let message: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(message["params"]["command"], name);
    assert_eq!(message["params"]["document"].as_str(), target);
    if message["id"] == 1 { assert_eq!(message["token"], TOKEN); }
    writeln!(stream.get_mut(), "{}", json!({"id": message["id"], "ok": true, "result": result})).unwrap();
}

fn stage_inventory() -> Value {
    let mut value = inventory(true);
    value["active_document_id"] = json!("original");
    value
}

fn inventory(new: bool) -> Value {
    let mut rows = vec![json!({"document_id":"original", "path":null})];
    if new { rows.push(json!({"document_id":"new-tab", "path":null})); }
    json!({"documents": rows, "active_document_id": if new {"new-tab"} else {"original"}, "start_page":false})
}

#[test]
fn fresh_document_uses_explicit_target_and_checks_inventory() {
    let (port, worker) = server(|mut stream| {
        request(&mut stream, "document.list", None, inventory(false));
        request(&mut stream, "file.new", None, json!({"document_id":"new-tab"}));
        request(&mut stream, "inspect.measure", Some("new-tab"), json!({"body_count":0,"bodies":[]}));
        request(&mut stream, "document.activate", None, json!({}));
        request(&mut stream, "document.list", None, stage_inventory());
        request(&mut stream, "inspect.measure", Some("new-tab"), json!({"body_count":1,"bodies":[{"name":"actual"}]}));
        request(&mut stream, "document.list", None, stage_inventory());
        request(&mut stream, "document.activate", None, json!({}));
        request(&mut stream, "document.list", None, inventory(true));
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let stop = AtomicBool::new(false);
    let deadline = Instant::now() + Duration::from_secs(5);
    let target = NewDocument::create(&mut client, deadline, &stop).unwrap();
    assert_eq!(target.id, "new-tab");
    assert_eq!(target.finish(&mut client, deadline, &stop).unwrap()["body_count"], 1);
    worker.join().unwrap();
}

#[test]
fn reused_or_unsafe_id_never_reaches_a_targeted_command() {
    for id in ["original", "", TOKEN] {
        let (port, worker) = server(move |mut stream| {
            request(&mut stream, "document.list", None, inventory(false));
            request(&mut stream, "file.new", None, json!({"document_id":id}));
            let mut line = String::new();
            assert_eq!(stream.read_line(&mut line).unwrap(), 0);
        });
        let mut client = Connection::connect(port, TOKEN.into()).unwrap();
        let error = NewDocument::create(&mut client, Instant::now() + Duration::from_secs(5),
            &AtomicBool::new(false)).err().unwrap();
        assert!(error.contains("write outcome uncertain"));
        client.close();
        worker.join().unwrap();
    }
}

#[test]
fn lost_native_write_reports_uncertainty_without_retry() {
    let (port, worker) = server(|mut stream| {
        let mut line = String::new();
        stream.read_line(&mut line).unwrap();
        let message: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(message["params"]["command"], "solid.box");
        assert_eq!(message["params"]["document"], "new-tab");
        // Close before the reply; the operation may already have occurred.
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let error = command(&mut client, "solid.box", json!({"length":4}), Some("new-tab"),
        Instant::now() + Duration::from_secs(5), &AtomicBool::new(false), true).unwrap_err();
    assert!(error.contains("PossiblySent") && error.contains("write outcome uncertain"));
    worker.join().unwrap();
}

#[test]
fn callback_scope_is_independent_of_model_operation() {
    for (name, args) in [
        ("solid.cone", json!({"radius":"width_mm/2","operation":"new"})),
        ("solid.combine", json!({"targets":["A","B"],"tools":["C"],"operation":"cut"})),
        ("parameters.add", json!({"name":"w","expression":"2 * wall","unit":"mm"})),
        ("sketch.create", json!({"plane":"XY","name":"Plate"})),
        ("sketch.finish", json!({})),
        ("model.faces", json!({"body":"Actual"})),
        ("view.pick", json!({"arbitrary_engine_field":true})),
        ("solid.future_operation", json!({"new_parameter":"unchanged"})),
        ("config.configure", json!({"parameters":["size_mm"]})),
        ("config.row", json!({"name":"Medium","values":{"param:size_mm":"80 mm"}})),
        ("config.activate", json!({"name":"Medium"})),
        ("sheet.manage_rules", json!({"name":"Forge Sheet","thickness":2})),
        ("material.create", json!({"name":"PETG prototype","density_g_cm3":1.27})),
    ] {
        assert!(validate_callback(name, &args).is_ok(), "{name}: {args}");
    }
    for name in ["file.new", "file.save", "document.activate", "document.close",
        "plugin.run", "engine.commands", "ui.palette", "view.next_tab", "settings.profile.apply",
        "component.insert_design", "component.save_part", "component.links", "assembly.propagate",
        "inspect.where_used", "sketch.insert_future_format", "parameters.export", "sheet.export_dxf",
        "sketch.insert_svg", "config.export", "sheet.rule_library", "plastic.manage_rules",
        "material.edit", "material.delete", "appearance.favorite", "solid..box", ""] {
        assert!(validate_callback(name, &json!({})).is_err(), "{name}");
    }
    for args in [json!({"document":"original"}), json!({"document_id":"original"}),
        json!({"owner":"guest"}), json!({"allow_paths":["."]}), json!({"design_folders":[]}),
        json!({"allow_open_design":true}), json!([])] {
        assert!(validate_callback("solid.box", &args).is_err());
    }
}

#[test]
fn non_body_callback_replies_are_forwarded_unchanged() {
    let (port, worker) = server(|mut stream| {
        request(&mut stream, "document.list", None, inventory(false));
        request(&mut stream, "file.new", None, json!({"document_id":"new-tab"}));
        request(&mut stream, "inspect.measure", Some("new-tab"), json!({"body_count":0,"bodies":[]}));
        request(&mut stream, "document.activate", None, json!({}));
        request(&mut stream, "document.list", None, stage_inventory());
        request(&mut stream, "parameters.add", Some("new-tab"), json!({"name":"width","value":60}));
        request(&mut stream, "sketch.create", Some("new-tab"), json!({"name":"Plate"}));
        request(&mut stream, "inspect.measure", Some("new-tab"), json!({"body_count":0,"bodies":[]}));
        request(&mut stream, "document.list", None, stage_inventory());
        request(&mut stream, "document.activate", None, json!({}));
        request(&mut stream, "document.list", None, inventory(true));
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let stop = AtomicBool::new(false);
    let deadline = Instant::now() + Duration::from_secs(5);
    let target = NewDocument::create(&mut client, deadline, &stop).unwrap();
    for (name, args, reply) in [
        ("parameters.add", json!({"name":"width","expression":60,"unit":"mm"}), json!({"name":"width","value":60})),
        ("sketch.create", json!({"name":"Plate","plane":"XY"}), json!({"name":"Plate"})),
    ] {
        validate_callback(name, &args).unwrap();
        assert_eq!(command(&mut client, name, args, Some(&target.id), deadline, &stop, true).unwrap(), reply);
    }
    assert_eq!(target.finish(&mut client, deadline, &stop).unwrap()["body_count"], 0);
    worker.join().unwrap();
}

#[test]
fn failure_text_distinguishes_source_failure_from_partial_document() {
    let diagnostic = "Create a Shape, Shape2D or Sketch object in the model script.";
    let before = format_run_failure("Runtime", diagnostic, None, false);
    assert!(before.contains("No CAD document was created.") && before.contains(diagnostic));
    assert!(!before.contains("partial"));
    assert!(format_run_failure("Runtime", diagnostic, None, true).contains("partial new tab"));
    assert!(format_run_failure("Runtime", diagnostic, Some("new-tab"), true).contains("CAD document new-tab"));
}

#[test]
fn parameter_read_targets_generated_document_and_checks_revision() {
    let (port, worker) = server(|mut stream| {
        request(&mut stream, "document.revision", Some("new-tab"), json!({"document_id":"new-tab","revision":1}));
        request(&mut stream, "parameters.list", Some("new-tab"), json!({"count":0,"parameters":[],"cycles":[]}));
        request(&mut stream, "document.revision", Some("new-tab"), json!({"document_id":"new-tab","revision":2}));
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let result = read_parameters(&mut client, "new-tab", Instant::now()+Duration::from_secs(5), &AtomicBool::new(false));
    assert!(result.unwrap_err().contains("revision changed"));
    worker.join().unwrap();
}

#[test]
fn stale_parameter_apply_refuses_before_creating_a_document() {
    // Module compilation precedes any CAD read. Keep TCP timeout testing
    // independent of first-use trusted compilation.
    let mut engine = RunEngine { execution: Some(Execution::embedded().unwrap()) };
    let table = json!({"count":1,"cycles":[],"parameters":[{
        "name":"w","expression":"60","unit":"mm","value":60,"display_value":60,
        "source":"user","error":null,"comment":"","favorite":false,"uses":[],"used_by":[]
    }]});
    let observed = json!({"document_id":"old","revision":8});
    let snapshot = Snapshot::from_observation("old",&observed,table.clone(),&observed).unwrap();
    let mut draft = crate::parameters::Draft::default();
    draft.set(&snapshot,"w",80.0).unwrap();
    let edit = draft.prepare(&snapshot).unwrap();
    let (port, worker) = server(move |mut stream| {
        request(&mut stream, "document.revision", Some("old"), json!({"document_id":"old","revision":9}));
        request(&mut stream, "parameters.list", Some("old"), table);
        request(&mut stream, "document.revision", Some("old"), json!({"document_id":"old","revision":9}));
        let mut line = String::new();
        assert_eq!(stream.read_line(&mut line).unwrap(),0);
    });
    let mut client = Connection::connect(port,TOKEN.into()).unwrap();
    let mut editor = crate::document::Editor::default();
    editor.set_text("model = None".into());
    let (input, _) = editor.capture_run().unwrap();
    let mut client = Some(client);
    let error = engine.apply_parameters(&mut client,input,edit,&Arc::new(AtomicBool::new(false))).unwrap_err();
    assert!(error.contains("Run again") && error.contains("No CAD document was created."));
    client.as_mut().unwrap().close();
    worker.join().unwrap();
}


#[test]
fn agent_capture_refuses_run_and_apply_before_any_cad_request() {
    let mut editor = crate::document::Editor::default();
    editor.set_text("model = None".into());
    let original = editor.capture_source();
    editor.accept_agent_source(&original, "model = None".into()).unwrap();
    // Ordinary local editing must not elevate the recorded origin.
    editor.set_text("model = 42".into());
    let (run, _) = editor.capture_run().unwrap();
    let (apply, _) = editor.capture_run().unwrap();
    let table = json!({"count":1,"cycles":[],"parameters":[{
        "name":"w","expression":"60","unit":"mm","value":60,"display_value":60,
        "source":"user","error":null,"comment":"","favorite":false,"uses":[],"used_by":[]
    }]});
    let observed = json!({"document_id":"old","revision":8});
    let snapshot = Snapshot::from_observation("old",&observed,table,&observed).unwrap();
    let mut draft = crate::parameters::Draft::default();
    draft.set(&snapshot,"w",80.0).unwrap();
    let edit = draft.prepare(&snapshot).unwrap();
    let (port, worker) = server(|mut stream| {
        let mut line = String::new();
        assert_eq!(stream.read_line(&mut line).unwrap(),0);
    });
    let mut client = Connection::connect(port,TOKEN.into()).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let mut client = Some(client);
    let mut engine = RunEngine::default();
    for error in [engine.execute(&mut client, run, &stop).unwrap_err(),
                  engine.apply_parameters(&mut client, apply, edit, &stop).unwrap_err()] {
        assert!(error.contains("requires isolated WASM execution"));
        assert!(error.contains("No CAD document was created."));
    }
    client.as_mut().unwrap().close();
    worker.join().unwrap();
}

#[test]
fn missing_file_refuses_apply_before_any_cad_request() {
    let directory = tempfile::tempdir().unwrap();
    let input = ModelInput { source: ModelSource::File(directory.path().join("missing.py")) };
    let table = json!({"count":1,"cycles":[],"parameters":[{
        "name":"w","expression":"60","unit":"mm","value":60,"display_value":60,
        "source":"user","error":null,"comment":"","favorite":false,"uses":[],"used_by":[]
    }]});
    let observed = json!({"document_id":"old","revision":8});
    let snapshot = Snapshot::from_observation("old",&observed,table,&observed).unwrap();
    let mut draft = crate::parameters::Draft::default();
    draft.set(&snapshot,"w",80.0).unwrap();
    let edit = draft.prepare(&snapshot).unwrap();
    let (port, worker) = server(|mut stream| {
        let mut line = String::new();
        assert_eq!(stream.read_line(&mut line).unwrap(),0);
    });
    let mut client = Connection::connect(port,TOKEN.into()).unwrap();
    let mut client = Some(client);
    let error = RunEngine::default().apply_parameters(&mut client,input,edit,&Arc::new(AtomicBool::new(false))).unwrap_err();
    assert!(error.contains("Model file:"));
    client.as_mut().unwrap().close();
    worker.join().unwrap();
}
