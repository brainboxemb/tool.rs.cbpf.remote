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
    for key in ["allow_paths","design_folders","allow_open_design","owner"] {
        assert!(message["params"].get(key).is_none(),"Host lifecycle envelope changed: {key}");
    }
    if message["id"] == 1 { assert_eq!(message["token"], TOKEN); }
    writeln!(stream.get_mut(), "{}", json!({"id": message["id"], "ok": true, "result": result})).unwrap();
}

fn scoped_request(stream:&mut BufReader<TcpStream>,name:&str,args:Value,result:Value){
    let mut line=String::new();
    stream.read_line(&mut line).unwrap();
    let message:Value=serde_json::from_str(&line).unwrap();
    assert_eq!(message["params"],json!({"command":name,"params":args,"document":"new-tab",
        "allow_paths":[],"design_folders":[],"allow_open_design":false}));
    writeln!(stream.get_mut(),"{}",json!({"id":message["id"],"ok":true,"result":result})).unwrap();
}

fn activation(stream:&mut BufReader<TcpStream>,id:&str){
    let mut line=String::new();
    stream.read_line(&mut line).unwrap();
    let message:Value=serde_json::from_str(&line).unwrap();
    assert_eq!(message["params"]["command"],"document.activate");
    assert_eq!(message["params"]["params"],json!({"document_id":id}));
    assert!(message["params"]["document"].is_null());
    writeln!(stream.get_mut(),"{}",json!({"id":message["id"],"ok":true,"result":{}})).unwrap();
}

fn stage_inventory()->Value{
    let mut inventory=inventory(true);
    inventory["active_document_id"]=json!("original");
    inventory
}

fn start_page()->Value{
    json!({"documents":[],"active_document_id":null,"start_page":true})
}

fn created_stage(stream:&mut BufReader<TcpStream>){
    request(stream,"document.list",None,inventory(false));
    request(stream,"file.new",None,json!({"document_id":"new-tab"}));
    activation(stream,"original");
    request(stream,"document.list",None,stage_inventory());
    request(stream,"inspect.measure",Some("new-tab"),json!({"body_count":0,"bodies":[]}));
}

fn inventory(new: bool) -> Value {
    let mut rows = vec![json!({"document_id":"original", "path":null})];
    if new { rows.push(json!({"document_id":"new-tab", "path":null})); }
    json!({"documents": rows, "active_document_id": if new {"new-tab"} else {"original"}, "start_page":false})
}

#[test]
fn fresh_document_uses_explicit_target_and_checks_inventory() {
    let (port, worker) = server(|mut stream| {
        created_stage(&mut stream);
        request(&mut stream, "inspect.measure", Some("new-tab"), json!({"body_count":1,"bodies":[{"name":"actual"}]}));
        request(&mut stream,"document.list",None,stage_inventory());
        activation(&mut stream,"new-tab");
        request(&mut stream,"document.list",None,inventory(true));
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let stop = AtomicBool::new(false);
    let deadline = Instant::now() + Duration::from_secs(5);
    let target = NewDocument::create(&mut client, deadline, &stop).unwrap();
    assert_eq!(target.id, "new-tab");
    assert_eq!(target.measure(&mut client, deadline, &stop).unwrap()["body_count"], 1);
    target.publish(&mut client,deadline,&stop).unwrap();
    worker.join().unwrap();
}

#[test]
fn start_page_stage_can_remain_visible(){
    let (port,worker)=server(|mut stream|{
        request(&mut stream,"document.list",None,start_page());
        request(&mut stream,"file.new",None,json!({"document_id":"new-tab"}));
        let inventory=json!({"documents":[{"document_id":"new-tab","path":null}],
            "active_document_id":"new-tab","start_page":false});
        request(&mut stream,"document.list",None,inventory.clone());
        request(&mut stream,"inspect.measure",Some("new-tab"),json!({"body_count":0,"bodies":[]}));
        request(&mut stream,"document.list",None,inventory.clone());
        activation(&mut stream,"new-tab");
        request(&mut stream,"document.list",None,inventory);
    });
    let mut client=Connection::connect(port,TOKEN.into()).unwrap();
    let stop=AtomicBool::new(false);
    let deadline=Instant::now()+Duration::from_secs(5);
    let target=NewDocument::create(&mut client,deadline,&stop).unwrap();
    target.publish(&mut client,deadline,&stop).unwrap();
    worker.join().unwrap();
}

fn changed_inventory(case:&str)->Value{
    let mut value=stage_inventory();
    match case{
        "saved"=>value["documents"][1]["path"]=json!("changed.sc"),
        "extra"=>value["documents"].as_array_mut().unwrap().push(json!({"document_id":"other","path":null})),
        "active"=>value["active_document_id"]=json!("new-tab"),
        _=>unreachable!(),
    }
    value
}

#[test]
fn stage_inventory_changes_refuse_before_callback_or_publication(){
    for case in ["saved","extra","active"]{
        for before_callback in [true,false]{
            let (port,worker)=server(move|mut stream|{
                if before_callback{
                    request(&mut stream,"document.list",None,inventory(false));
                    request(&mut stream,"file.new",None,json!({"document_id":"new-tab"}));
                    activation(&mut stream,"original");
                }else{created_stage(&mut stream);}
                request(&mut stream,"document.list",None,changed_inventory(case));
                let mut line=String::new();
                assert_eq!(stream.read_line(&mut line).unwrap(),0);
            });
            let mut client=Connection::connect(port,TOKEN.into()).unwrap();
            let stop=AtomicBool::new(false);
            let deadline=Instant::now()+Duration::from_secs(5);
            let error=if before_callback{
                NewDocument::create(&mut client,deadline,&stop).err().unwrap()
            }else{
                let target=NewDocument::create(&mut client,deadline,&stop).unwrap();
                target.publish(&mut client,deadline,&stop).unwrap_err()
            };
            assert!(error.contains("Separate unsaved stage"),"{case}: {error}");
            client.close();
            worker.join().unwrap();
        }
    }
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
        assert_eq!(message["params"],json!({"command":"solid.box","params":{"length":4},"document":"new-tab",
            "allow_paths":[],"design_folders":[],"allow_open_design":false}));
        // Close before the reply; the operation may already have occurred.
    });
    let mut client = Connection::connect(port, TOKEN.into()).unwrap();
    let error = scoped_callback(&mut client, "solid.box", json!({"length":4}), "new-tab",
        Instant::now() + Duration::from_secs(5), &AtomicBool::new(false)).unwrap_err();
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
    ] {
        assert!(validate_callback(name, &args).is_ok(), "{name}: {args}");
    }
    for name in ["file.new", "file.save", "document.activate", "document.close",
        "plugin.run", "engine.commands", "ui.palette", "view.next_tab", "settings.profile.apply",
        "component.insert_design", "component.save_part", "parameters.export", "sheet.export_dxf",
        "sketch.insert_svg", "sketch.insert_dxf", "sketch.insert_future", "solid..box", "",
        "assembly.propagate", "canvas.insert", "component.links", "component.relink",
        "component.replace_with_link", "component.update_links", "inspect.where_used",
        "motion.export", "motion.export_animation", "parameters.import", "parts.insert",
        "pointcloud.insert", "pointcloud.reload", "render.export", "sheet.export_bend_table",
        "sketch.export_dxf", "sketch.export_svg", "timeline.export_script"] {
        assert!(validate_callback(name, &json!({})).is_err(), "{name}");
    }
    for args in [json!({"document":"original"}), json!({"document_id":"original"}), json!([]),
        json!({"allow_paths":[]}), json!({"design_folders":[]}), json!({"allow_open_design":false}),
        json!({"owner":"guest"})] {
        assert!(validate_callback("solid.box", &args).is_err());
    }
}

#[test]
fn non_body_callback_replies_are_forwarded_unchanged() {
    let (port, worker) = server(|mut stream| {
        created_stage(&mut stream);
        scoped_request(&mut stream, "parameters.add", json!({"name":"width","expression":60,"unit":"mm"}), json!({"name":"width","value":60}));
        scoped_request(&mut stream, "sketch.create", json!({"name":"Plate","plane":"XY"}), json!({"name":"Plate"}));
        request(&mut stream, "inspect.measure", Some("new-tab"), json!({"body_count":0,"bodies":[]}));
        request(&mut stream,"document.list",None,stage_inventory());
        activation(&mut stream,"new-tab");
        request(&mut stream,"document.list",None,inventory(true));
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
        assert_eq!(scoped_callback(&mut client, name, args, &target.id, deadline, &stop).unwrap(), reply);
    }
    assert_eq!(target.measure(&mut client, deadline, &stop).unwrap()["body_count"], 0);
    target.publish(&mut client,deadline,&stop).unwrap();
    worker.join().unwrap();
}

#[test]
fn refused_scoped_callback_never_sends(){
    let (port,worker)=server(|mut stream|{
        let mut line=String::new();
        assert_eq!(stream.read_line(&mut line).unwrap(),0);
    });
    let mut client=Connection::connect(port,TOKEN.into()).unwrap();
    let deadline=Instant::now()+Duration::from_secs(5);
    let running=AtomicBool::new(false);
    for (name,args) in [("assembly.propagate",json!({})),("solid.box",json!({"allow_paths":[]})),
                        ("solid.box",json!({"owner":"guest"}))]{
        assert!(scoped_callback(&mut client,name,args,"new-tab",deadline,&running).is_err());
    }
    assert!(scoped_callback(&mut client,"solid.box",json!({}),"new-tab",deadline,&AtomicBool::new(true)).is_err());
    assert!(scoped_callback(&mut client,"solid.box",json!({}),"new-tab",Instant::now(),&running).is_err());
    client.close();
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
    let input = ModelInput { source:ModelSource::Text { filename:"model.py".into(),text:"model = None".into() } };
    let error = apply_parameters(&mut client,input,edit,&AtomicBool::new(false)).unwrap_err();
    assert!(error.contains("Run again") && error.contains("No CAD document was created."));
    client.close();
    worker.join().unwrap();
}

fn parameter_table()->Value{
    json!({"count":1,"cycles":[],"parameters":[{
        "name":"w","expression":"60","unit":"mm","value":60,"display_value":60,
        "source":"user","error":null,"comment":"","favorite":false,"uses":[],"used_by":[]
    }]})
}

fn apply_fixture()->(EditRequest,Snapshot){
    let observed=json!({"document_id":"old","revision":8});
    let snapshot=Snapshot::from_observation("old",&observed,parameter_table(),&observed).unwrap();
    let mut draft=crate::parameters::Draft::default();
    draft.set(&snapshot,"w",80.0).unwrap();
    (draft.prepare(&snapshot).unwrap(),snapshot)
}

#[test]
fn missing_or_invalid_source_refuses_before_apply_preread(){
    let directory=tempfile::tempdir().unwrap();
    for source in [ModelSource::File(directory.path().join("missing.py")),
        ModelSource::Text{filename:"model.py".into(),text:"bad\0source".into()},
        ModelSource::Text{filename:"model.py".into(),text:" ".into()}]{
        let (edit,_)=apply_fixture();
        let (port,worker)=server(|mut stream|{
            let mut line=String::new();
            assert_eq!(stream.read_line(&mut line).unwrap(),0);
        });
        let mut client=Connection::connect(port,TOKEN.into()).unwrap();
        assert!(apply_parameters(&mut client,ModelInput{source},edit,&AtomicBool::new(false)).is_err());
        client.close();
        worker.join().unwrap();
    }
}

#[test]
fn apply_readback_must_succeed_before_activation(){
    for correct in [false,true]{
        let (port,worker)=server(move|mut stream|{
            created_stage(&mut stream);
            request(&mut stream,"inspect.measure",Some("new-tab"),json!({"body_count":1,"bodies":[{"name":"actual"}]}));
            let revision=json!({"document_id":"new-tab","revision":3});
            request(&mut stream,"document.revision",Some("new-tab"),revision.clone());
            let mut table=parameter_table();
            if correct{
                table["parameters"][0]["expression"]=json!("80");
                table["parameters"][0]["value"]=json!(80);
                table["parameters"][0]["display_value"]=json!(80);
            }
            request(&mut stream,"parameters.list",Some("new-tab"),table);
            request(&mut stream,"document.revision",Some("new-tab"),revision);
            if correct{
                request(&mut stream,"document.list",None,stage_inventory());
                activation(&mut stream,"new-tab");
                request(&mut stream,"document.list",None,inventory(true));
            }else{
                let mut line=String::new();
                assert_eq!(stream.read_line(&mut line).unwrap(),0);
            }
        });
        let mut client=Connection::connect(port,TOKEN.into()).unwrap();
        let (edit,confirmed)=apply_fixture();
        let stop=AtomicBool::new(false);
        let deadline=Instant::now()+Duration::from_secs(5);
        let target=NewDocument::create(&mut client,deadline,&stop).unwrap();
        let result=observe_and_publish(&mut client,&target,Some((&edit,&confirmed)),deadline,&stop);
        if correct{assert!(result.unwrap().1.is_ok());}
        else{assert!(result.unwrap_err().contains("Parameter Apply"));}
        client.close();
        worker.join().unwrap();
    }
}
