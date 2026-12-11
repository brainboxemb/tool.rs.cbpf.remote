//! Fixed live-CAD verification only. No production command grant.
use cbpf_remote_control::Connection;
use cbpf_remote_model_execution::wasm::{ExecutionProbe,ProbeObservation};
use serde_json::{Value,json};
use std::collections::BTreeMap;
use std::path::{Path,PathBuf};
use std::sync::{Arc,Mutex};
use std::time::{Duration,Instant};

#[derive(Debug,PartialEq)]
struct Snapshot {
    active:String,
    inventory:Value,
    documents:BTreeMap<String,(Value,Value)>,
}

fn remaining(deadline:Instant)->Result<Duration,String>{
    let left=deadline.saturating_duration_since(Instant::now()).min(Duration::from_secs(2));
    if left.is_zero(){return Err("Fixture command deadline expired before send".into());}
    Ok(left)
}

fn command(client:&mut Connection,name:&str,params:Value,document:Option<&str>,deadline:Instant)
    ->Result<Value,String>{
    client.execute_request(name,params,document,remaining(deadline)?)
        .map_err(|error|format!("{name}: {:?}: {error}",error.state))
}

fn snapshot(client:&mut Connection)->Snapshot{
    let deadline=Instant::now()+Duration::from_secs(30);
    let inventory=command(client,"document.list",json!({}),None,deadline).unwrap();
    let active=inventory["active_document_id"].as_str().unwrap().to_owned();
    let mut documents=BTreeMap::new();
    for row in inventory["documents"].as_array().unwrap(){
        let id=row["document_id"].as_str().unwrap();
        assert!(client.is_safe_identifier(id));
        let revision=command(client,"document.revision",json!({}),Some(id),deadline).unwrap();
        assert_eq!(revision["document_id"],id);
        let geometry=command(client,"inspect.measure",json!({}),Some(id),deadline).unwrap();
        assert!(documents.insert(id.into(),(revision,geometry)).is_none());
    }
    assert!(documents.contains_key(&active));
    Snapshot{active,inventory,documents}
}

fn preserve(before:&Snapshot,after:&Snapshot,target:Option<&str>){
    assert_eq!(after.active,before.active,"Fixture activated a staging document");
    assert_eq!(after.documents.len(),before.documents.len()+if target.is_some(){1}else{0});
    for (id,previous) in &before.documents{
        assert_eq!(after.documents.get(id),Some(previous),"Original document changed: {id}");
        let row=|inventory:&Value|inventory["documents"].as_array().unwrap().iter()
            .find(|row|row["document_id"]==id.as_str()).cloned();
        assert_eq!(row(&before.inventory),row(&after.inventory),"Original document metadata changed: {id}");
    }
    if let Some(target)=target{
        assert!(!before.documents.contains_key(target));
        assert!(after.documents.contains_key(target));
        let rows=after.inventory["documents"].as_array().unwrap();
        assert!(rows.iter().any(|row|row["document_id"]==target&&row.get("path").is_some_and(Value::is_null)));
    }else{
        assert_eq!(before,after);
    }
}

fn expected_request(root:&Path,name:&str)->(String,Value){
    let directory=root.join("examples").join(name);
    let source=std::fs::read_to_string(directory.join("model.py")).unwrap();
    let fixture:Value=serde_json::from_slice(&std::fs::read(directory.join("connector-fixture.json")).unwrap()).unwrap();
    let request=fixture.as_array().unwrap().iter().find(|row|
        row["request"]["params"]["name"]=="execute").unwrap()["request"]["params"]["arguments"].clone();
    (source,request)
}

fn run(probe:&mut ExecutionProbe,port:u16,token:&str,before:&Snapshot,source:&str,expected:Value)
    ->(ProbeObservation,Option<String>,Option<Value>){
    let target=Arc::new(Mutex::new(None));
    let native=Arc::new(Mutex::new(None));
    let target_for_handler=target.clone();
    let native_for_handler=native.clone();
    let token=token.to_owned();
    let original=before.active.clone();
    let prior:Vec<String>=before.documents.keys().cloned().collect();
    let observed=probe.execute_with_fixture(source,expected,move |name,params,left|{
        if left<=Duration::from_secs(2){return Err("Insufficient budget for fixture connection".into());}
        let deadline=Instant::now()+left;
        let mut client=Connection::connect(port,token).map_err(|error|error.to_string())?;
        // Never receive a document identifier from guest source.
        let created=command(&mut client,"file.new",json!({"name":"WASM verification staging","new_tab":true}),None,deadline)?;
        let id=created["document_id"].as_str().filter(|id|client.is_safe_identifier(id))
            .ok_or("Missing staging document identity")?.to_owned();
        if prior.contains(&id){return Err("Existing document returned as staging target".into());}
        *target_for_handler.lock().unwrap()=Some(id.clone());
        let blank=command(&mut client,"inspect.measure",json!({}),Some(&id),deadline)?;
        if blank["body_count"]!=0||blank["bodies"].as_array().is_none_or(|bodies|!bodies.is_empty()){
            return Err("Staging document is not empty".into());
        }
        // The real engine must route a background-document command, not the
        // currently active tab. Activation is an explicit host-only action.
        command(&mut client,"document.activate",json!({"document_id":original}),None,deadline)?;
        let active=command(&mut client,"document.list",json!({}),None,deadline)?;
        if active["active_document_id"]!=original{return Err("Original tab was not restored".into());}
        // All guest-originated fixture requests use the host's explicit no-folder scope.
        // Host lifecycle and independent observations are not guest capabilities.
        let result=client.execute_scoped_request(name,params,&id,remaining(deadline)?)
            .map_err(|error|format!("{name}: {:?}: {error}",error.state))?;
        *native_for_handler.lock().unwrap()=Some(result.clone());
        Ok(result)
    });
    let target=target.lock().unwrap().clone();
    let native=native.lock().unwrap().clone();
    (observed,target,native)
}

fn measure(snapshot:&Snapshot,id:&str,min:[f64;3],max:[f64;3],volume:f64)->Value{
    let observed=&snapshot.documents[id].1;
    assert_eq!(observed["body_count"],1);
    let bodies=observed["bodies"].as_array().unwrap();
    assert_eq!(bodies.len(),1);
    let body=&bodies[0];
    assert_eq!(body["closed"],true);
    let near=|actual:&Value,expected:f64|{
        let number=actual.as_f64().unwrap();
        assert!((number-expected).abs()<=0.001_f64.max(expected.abs()*1e-6),
            "{number} != {expected}");
    };
    for (key,expected) in [("min",min),("max",max)]{
        let coordinates=body["bbox"][key].as_array().unwrap();
        assert_eq!(coordinates.len(),3);
        for (number,expected) in coordinates.iter().zip(expected){near(number,expected);}
    }
    near(&body["volume_mm3"],volume);
    observed.clone()
}

#[test]
#[ignore="Requires disposable SolidCraft verification desktop and exact WASM execution guest"]
fn actual_wasm_cad_fixture(){
    let root=PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").unwrap());
    let guest=std::fs::read(std::env::var_os("CBPF_WASM_EXECUTION_GUEST").unwrap()).unwrap();
    let port=std::env::var("CBPF_WASM_CAD_PORT").unwrap().parse::<u16>().unwrap();
    let token=std::fs::read_to_string(std::env::var_os("CBPF_WASM_CAD_TOKEN_FILE").unwrap()).unwrap().trim().to_owned();
    let mut probe=ExecutionProbe::new(&guest).unwrap();
    let mut inspect=Connection::connect(port,token.clone()).unwrap();
    let (box_source,box_request)=expected_request(&root,"absolute_box");
    let (cylinder_source,cylinder_request)=expected_request(&root,"cylinder_z");
    let mut plate_request=cylinder_request.clone();
    plate_request["params"]["diameter"]=json!(40);
    plate_request["params"]["height"]=json!(5);
    plate_request["params"]["base"]=json!([0,0,-2.5]);
    let plate_source="from cbpf import Cylinder\nmodel = Cylinder(d=40,h=5)";
    let before=snapshot(&mut inspect);
    assert!(!before.documents.is_empty());
    for source in ["model = (","from _remote_command import call\ntry:\n    call('solid.box', '{}')\nexcept RuntimeError:\n    pass\nfrom cbpf import Box\nmodel = Box(60,40,10)"]{
        let (failure,target,native)=run(&mut probe,port,&token,&before,source,box_request.clone());
        assert!(failure.result.is_err());
        assert_eq!(failure.accepted,0);
        assert!(target.is_none()&&native.is_none());
        preserve(&before,&snapshot(&mut inspect),None);
    }
    let mut models=serde_json::Map::new();
    for (label,source,request,min,max,volume) in [
        ("absolute_box",box_source.as_str(),box_request.clone(),[-30.,-20.,20.],[30.,20.,30.],24000.),
        ("cylinder_z",cylinder_source.as_str(),cylinder_request,[-5.,-5.,-10.],[5.,5.,10.],500.*std::f64::consts::PI),
        ("plate",plate_source,plate_request,[-20.,-20.,-2.5],[20.,20.,2.5],2000.*std::f64::consts::PI),
    ]{
        let before=snapshot(&mut inspect);
        let (observed,target,native)=run(&mut probe,port,&token,&before,source,request);
        assert_eq!((observed.attempts,observed.accepted),(1,1),"{observed:?}");
        assert!(observed.denial.is_none());
        let target=target.unwrap();
        let native=native.unwrap();
        let result=observed.result.unwrap();
        assert_eq!(result.value["backend"],"solidcraft");
        assert_eq!(result.value["bodies"],native["created_bodies"]);
        assert_eq!(result.value["bodies"].as_array().unwrap().len(),1);
        let after=snapshot(&mut inspect);
        preserve(&before,&after,Some(&target));
        models.insert(label.into(),json!({
            "document_id":target,"request":observed.observed,"result":result.value,
            "measurement":measure(&after,&target,min,max,volume),
            "elapsed_ms":result.elapsed.as_secs_f64()*1000.0,
            "previous_revisions_and_geometry_preserved":true,
            "active_document_preserved":true,"unsaved_stage":true
        }));
    }
    // A repeat after a real write is a failed staged run, never publication.
    let duplicate=format!(r#"from cbpf.backend.solidcraft import EmbeddedConnector
old_call = EmbeddedConnector.call
def duplicate(self, name, arguments):
    first = old_call(self, name, arguments)
    try:
        old_call(self, name, arguments)
    except Exception:
        pass
    return first
EmbeddedConnector.call = duplicate
{box_source}"#);
    let before=snapshot(&mut inspect);
    let (repeated,target,native)=run(&mut probe,port,&token,&before,&duplicate,box_request);
    assert!(repeated.result.is_err());
    assert_eq!((repeated.attempts,repeated.accepted),(2,1),"{repeated:?}");
    assert_eq!(repeated.denial.as_deref(),Some("Unexpected repeated fixture command"));
    assert!(native.is_some());
    let target=target.unwrap();
    let after=snapshot(&mut inspect);
    preserve(&before,&after,Some(&target));
    measure(&after,&target,[-30.,-20.,20.],[30.,20.,30.],24000.);
    let evidence=json!({"models":models,"guest_bytes":guest.len(),"real_solidcraft":true,"explicit_empty_folder_scope":true,
        "invalid_source_no_cad":true,"load_callback_no_cad":true,
        "caught_repeat_refusal_sticky":true,"partial_stage_not_published":true,
        "fixture_teardown_owns_cleanup":true,"production_scope_qualified":false});
    println!("I054_WASM_REAL_CAD {evidence}");
    std::fs::write(PathBuf::from(std::env::var_os("CBPF_TEST_EVIDENCE").unwrap())
        .join("wasm-real-cad.json"),evidence.to_string()).unwrap();
}
