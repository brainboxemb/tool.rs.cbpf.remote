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
        request(&mut stream, "inspect.measure", Some("new-tab"), json!({"body_count":1,"bodies":[{"name":"actual"}]}));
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
fn rejects_document_and_unsupported_commands_before_transport() {
    assert!(validate_native("solid.box", &json!({"operation":"new","length":4}), &[]).is_ok());
    for name in ["file.new", "document.activate", "parameters.add", "solid.cone"] {
        assert!(validate_native(name, &json!({}), &[]).is_err());
    }
    for params in [json!({"operation":"cut"}), json!({"operation":"new","document":"original"}), json!([])] {
        assert!(validate_native("solid.box", &params, &[]).is_err());
    }
}

#[test]
fn accepts_qualified_primitive_requests_without_translation() {
    for (name, params) in [
        ("solid.box", json!({"length":60,"width":40,"height":10,"corner":[-30,-20,20],
                             "operation":"new","body_name":"Box"})),
        ("solid.box", json!({"length":20,"width":30,"height":40,"center":[0,0,0],
                             "operation":"new","body_name":"Box"})),
        ("solid.sphere", json!({"radius":10,"center":[5,6,10],"operation":"new","body_name":"Sphere"})),
        ("solid.cylinder", json!({"diameter":10,"height":20,"base":[0,0,-10],"axis":"Z",
                                  "operation":"new","body_name":"Cylinder"})),
    ] {
        assert!(validate_native(name, &params, &[]).is_ok(), "{name}: {params}");
        let mut cut = params.clone();
        cut["operation"] = json!("cut");
        assert!(validate_native(name, &cut, &[]).is_err());
        let mut foreign_target = params;
        foreign_target["document"] = json!("original");
        assert!(validate_native(name, &foreign_target, &[]).is_err());
    }
}

#[test]
fn rejects_ambiguous_box_and_cross_primitive_keys() {
    assert!(validate_native("solid.box", &json!({"operation":"new","corner":[0,0,0],"center":[0,0,0]}), &[]).is_err());
    assert!(validate_native("solid.sphere", &json!({"operation":"new","radius":10,"axis":"Z"}), &[]).is_err());
    assert!(validate_native("solid.cylinder", &json!({"operation":"new","diameter":10,"center":[0,0,0]}), &[]).is_err());
}

#[test]
fn box_booleans_require_one_observed_target() {
    let observed = vec!["ActualBody".to_owned()];
    for operation in ["join", "cut", "intersect"] {
        let request = json!({"operation":operation,"length":20,"width":10,"height":20,
                             "corner":[-10,-5,-10],"targets":["ActualBody"]});
        assert!(validate_native("solid.box", &request, &observed).is_ok());
        assert!(validate_native("solid.box", &request, &[]).is_err());
        assert!(validate_native("solid.sphere", &request, &observed).is_err());
        for targets in [json!([]), json!(["Foreign"]), json!(["ActualBody","ActualBody"]),
                        json!("ActualBody"), json!([1]), json!([""])] {
            let mut invalid = request.clone();
            invalid["targets"] = targets;
            assert!(validate_native("solid.box", &invalid, &observed).is_err());
        }
        for (key, value) in [("body_name", json!("ActualBody")), ("document", json!("other")),
                             ("center", json!([0,0,0]))] {
            let mut invalid = request.clone();
            invalid[key] = value;
            assert!(validate_native("solid.box", &invalid, &observed).is_err());
        }
    }
    assert!(validate_native("solid.box", &json!({"operation":"new","targets":["ActualBody"]}), &observed).is_err());
    assert!(validate_native("solid.combine", &json!({"operation":"cut","target":"ActualBody"}), &observed).is_err());
}

#[test]
fn body_inventory_uses_only_latest_observed_names() {
    let actual = observed_bodies(&json!({"bodies":["ReturnedName"]})).unwrap();
    let request = |name| json!({"operation":"cut","targets":[name]});
    assert!(validate_native("solid.box", &request("ReturnedName"), &actual).is_ok());
    assert!(validate_native("solid.box", &request("RequestedName"), &actual).is_err());
    let latest = observed_bodies(&json!({"bodies":["Replacement"]})).unwrap();
    assert!(validate_native("solid.box", &request("ReturnedName"), &latest).is_err());
    for malformed in [json!({}), json!({"bodies":[1]}), json!({"bodies":[""]}),
                      json!({"bodies":["A","A"]})] {
        assert!(observed_bodies(&malformed).is_err());
    }
}

#[test]
fn declarations_are_bounded_and_precede_geometry() {
    for params in [json!({"name":"width_mm","expression":60,"unit":"mm"}),
                   json!({"name":"inner_mm","expression":"width_mm - 6","unit":"mm"}),
                   json!({"name":"scale_ratio","expression":2,"unit":""})] {
        assert!(validate_declaration(&params, false).is_ok());
        assert!(validate_declaration(&params, true).is_err());
    }
    for params in [json!({}), json!({"name":"bad name","expression":1,"unit":"mm"}),
        json!({"name":"x","expression":true,"unit":"mm"}), json!({"name":"x","expression":"","unit":"mm"}),
        json!({"name":"x","expression":1,"unit":"deg"}),
        json!({"name":"x","expression":1,"unit":"mm","document":"original"})] {
        assert!(validate_declaration(&params, false).is_err(), "{params}");
    }
}
