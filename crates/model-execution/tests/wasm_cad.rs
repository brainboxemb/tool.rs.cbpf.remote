//! Fixed live-CAD verification only. No production command grant.
use cbpf_remote_control::Connection;
use cbpf_remote_model_execution::wasm::{Execution,ExecutionReport,ExecutionProbe,ProbeObservation};
use serde_json::{Value,json};
use std::collections::BTreeMap;
use std::path::{Path,PathBuf};
use std::sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}};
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

// One host-owned stage per run. This policy is only for the disposable
// fixture, not a production CAD authorization or model-specific sequence.
struct LiveStage {
    port:u16,
    token:Option<String>,
    original:String,
    prior:Vec<String>,
    target:Option<String>,
    client:Option<Connection>,
    requests:Vec<Value>,
    responses:Vec<Value>,
}

impl LiveStage {
    fn new(port:u16,token:&str,before:&Snapshot)->Self{
        Self{port,token:Some(token.to_owned()),original:before.active.clone(),
            prior:before.documents.keys().cloned().collect(),target:None,client:None,
            requests:Vec::new(),responses:Vec::new()}
    }

    fn dispatch(&mut self,name:&str,params:Value,left:Duration)->Result<Value,String>{
        // These effects have been selected for the controlled source fixtures.
        // No expected request order, dimensions, entity IDs or model name.
        if !matches!(name,"solid.box"|"solid.cylinder"|"parameters.add"|
            "sketch.create"|"sketch.rectangle.center"|"sketch.circle.center"|"sketch.finish"|"sketch.inspect"|
            "config.configure"|"config.table"|"config.row"|"config.activate"|
            "sheet.rules"|"sheet.manage_rules"|"sheet.flange"|"inspect.measure"|
            "material.list"|"material.create"|"material.inspect"|"material.assign"|"appearance.assign"){
            return Err(format!("Command outside live fixture scope: {name}"));
        }
        let deadline=Instant::now()+left;
        if self.client.is_none(){
            if left<=Duration::from_secs(2){return Err("Insufficient budget for fixture connection".into());}
            let token=self.token.take().ok_or("Fixture connection unavailable")?;
            let mut client=Connection::connect(self.port,token).map_err(|error|error.to_string())?;
            let created=command(&mut client,"file.new",json!({"name":"WASM verification staging","new_tab":true}),None,deadline)?;
            let id=created["document_id"].as_str().filter(|id|client.is_safe_identifier(id))
                .ok_or("Missing staging document identity")?.to_owned();
            if self.prior.contains(&id){return Err("Existing document returned as staging target".into());}
            self.target=Some(id.clone());
            let blank=command(&mut client,"inspect.measure",json!({}),Some(&id),deadline)?;
            if blank["body_count"]!=0||blank["bodies"].as_array().is_none_or(|bodies|!bodies.is_empty()){
                return Err("Staging document is not empty".into());
            }
            command(&mut client,"document.activate",json!({"document_id":self.original}),None,deadline)?;
            let active=command(&mut client,"document.list",json!({}),None,deadline)?;
            if active["active_document_id"]!=self.original{return Err("Original tab was not restored".into());}
            self.client=Some(client);
        }
        let id=self.target.as_deref().ok_or("Missing host target")?;
        self.requests.push(json!({"command":name,"params":params}));
        let result=self.client.as_mut().ok_or("Missing host connection")?
            .execute_scoped_request(name,params,id,remaining(deadline)?)
            .map_err(|error|format!("{name}: {:?}: {error}",error.state))?;
        self.responses.push(result.clone());
        Ok(result)
    }
}

fn run(probe:&mut ExecutionProbe,port:u16,token:&str,before:&Snapshot,source:&str,expected:Value)
    ->(ProbeObservation,Option<String>,Option<Value>){
    let stage=Arc::new(Mutex::new(LiveStage::new(port,token,before)));
    let handler=stage.clone();
    let observed=probe.execute_with_fixture(source,expected,move |name,params,left|
        handler.lock().unwrap().dispatch(name,params,left));
    let state=stage.lock().unwrap();
    (observed,state.target.clone(),state.responses.last().cloned())
}

fn generic_run(execution:&mut Execution,port:u16,token:&str,before:&Snapshot,source:&str)
    ->(ExecutionReport,Option<String>,Vec<Value>,Vec<Value>){
    let stage=Arc::new(Mutex::new(LiveStage::new(port,token,before)));
    let handler=stage.clone();
    let report=execution.run(source,move|name,params,left|
        handler.lock().unwrap().dispatch(name,params,left));
    let state=stage.lock().unwrap();
    (report,state.target.clone(),state.requests.clone(),state.responses.clone())
}

fn measure(snapshot:&Snapshot,id:&str,min:[f64;3],max:[f64;3],volume:f64)->Value{
    let observed=&snapshot.documents[id].1;
    assert_eq!(observed["body_count"],1);
    let bodies=observed["bodies"].as_array().unwrap();
    assert_eq!(bodies.len(),1);
    measure_body(&bodies[0],min,max,volume);
    observed.clone()
}

fn measure_body(body:&Value,min:[f64;3],max:[f64;3],volume:f64){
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
}

// Cancel after a real completed CAD write but before its reply is accepted
// by the guest. The fixture owns the partial unsaved tab; no rollback claim.
fn verify_cancelled_stage(execution:&mut Execution,root:&Path,port:u16,token:&str,
                          inspect:&mut Connection,before:&Snapshot)->Value{
    let path=root.join("examples/independent_bodies/model.py");
    let bytes=std::fs::read(&path).unwrap();
    let source=std::str::from_utf8(&bytes).unwrap();
    let stage=Arc::new(Mutex::new(LiveStage::new(port,token,before)));
    let callback=stage.clone();
    let pre=execution.run_cancellable(source,Arc::new(AtomicBool::new(true)),move|name,params,left|
        callback.lock().unwrap().dispatch(name,params,left));
    assert_eq!((pre.attempts,pre.accepted),(0,0));
    assert_eq!(pre.result.unwrap_err().resource,Some("Cancelled"));
    assert!(stage.lock().unwrap().target.is_none());
    preserve(before,&snapshot(inspect),None);

    let stage=Arc::new(Mutex::new(LiveStage::new(port,token,before)));
    let callback=stage.clone();
    let flag=Arc::new(AtomicBool::new(false));
    let signal=flag.clone();
    let report=execution.run_cancellable(source,flag,move|name,params,left|{
        let response=callback.lock().unwrap().dispatch(name,params,left)?;
        signal.store(true,Ordering::Release);
        Ok(response)
    });
    assert!(report.attempts>=1);
    assert_eq!(report.accepted,0,"{report:?}");
    assert_eq!(report.denial.as_deref(),Some("Model evaluation cancelled"));
    assert_eq!(report.result.unwrap_err().resource,Some("Cancelled"));
    let target={
        let stage=stage.lock().unwrap();
        assert_eq!(stage.requests.len(),1,"No additional native request after cancellation");
        assert_eq!(stage.responses.len(),1);
        assert_eq!(stage.requests[0]["command"],"solid.box");
        stage.target.clone().unwrap()
    };
    let partial=snapshot(inspect);
    preserve(before,&partial,Some(&target));
    let partial_geometry=measure(&partial,&target,[-30.,-20.,-5.],[30.,20.,5.],24000.);
    assert_eq!(partial_geometry["bodies"][0]["name"],"Box");

    let (recovered,recovery_target,requests,responses)=generic_run(execution,port,token,&partial,source);
    assert_eq!((recovered.attempts,recovered.accepted),(2,2),"{recovered:?}");
    assert!(recovered.denial.is_none());
    assert_eq!((requests.len(),responses.len()),(2,2));
    let recovery_target=recovery_target.unwrap();
    let result=recovered.result.unwrap();
    assert_eq!(result.value["bodies"],json!(["Box","Box2"]));
    let after=snapshot(inspect);
    preserve(&partial,&after,Some(&recovery_target));
    let recovery_geometry=&after.documents[&recovery_target].1;
    assert_eq!(recovery_geometry["body_count"],2);
    let bodies=recovery_geometry["bodies"].as_array().unwrap();
    measure_body(bodies.iter().find(|row|row["name"]=="Box").unwrap(),[-30.,-20.,-5.],[30.,20.,5.],24000.);
    measure_body(bodies.iter().find(|row|row["name"]=="Box2").unwrap(),[35.,-5.,-15.],[45.,5.,15.],3000.);
    assert_eq!(std::fs::read(&path).unwrap(),bytes);
    json!({"pre_cancelled_no_stage":true,"resource":"Cancelled","native_writes":1,
        "accepted":0,"partial_document_id":target,"partial_measurement":partial_geometry,
        "recovery_document_id":recovery_target,"recovery_measurement":recovery_geometry,
        "recovery_accepted":2,"original_and_partial_preserved":true,
        "active_document_preserved":true,"unsaved_stage":true,"source_file_unchanged":true,
        "native_rollback_claimed":false,"in_flight_native_cancel_qualified":false})
}

fn verify_generic_models(root:&Path,execution:&mut Execution,port:u16,token:&str,inspect:&mut Connection)->Value{
    let mut models=serde_json::Map::new();
    for (name,count,body_count) in [("parameter_box",6,1),("sketch_plate",6,0),("independent_bodies",2,2)]{
        let case_started=Instant::now();
        let directory=root.join("examples").join(name);
        let path=directory.join("model.py");
        let bytes=std::fs::read(&path).unwrap();
        let source=std::str::from_utf8(&bytes).unwrap();
        let fixture:Value=serde_json::from_slice(&std::fs::read(directory.join("connector-fixture.json")).unwrap()).unwrap();
        let mut expected:Vec<&str>=fixture.as_array().unwrap().iter().filter(|row|
            row["request"]["params"]["name"]=="execute").map(|row|
            row["request"]["params"]["arguments"]["command"].as_str().unwrap()).collect();
        // Actual rectangle creation can return auxiliary construction curves.
        // The pinned CBPF SketchExecutor independently inspects those identities
        // after finish; the synthetic connector fixture omits that response data.
        if name=="sketch_plate"{expected.push("sketch.inspect");}
        let before=snapshot(inspect);
        let (report,target,requests,responses)=generic_run(execution,port,token,&before,source);
        assert_eq!((report.attempts,report.accepted),(count,count),"{name}: {report:?}");
        assert!(report.denial.is_none());
        let target=target.unwrap();
        let result=report.result.unwrap();
        assert_eq!(result.value["backend"],"solidcraft");
        // Compare order only after actual execution. The transport does not
        // receive the connector fixture or enforce a predetermined sequence.
        assert_eq!(requests.iter().map(|r|r["command"].as_str().unwrap()).collect::<Vec<_>>(),expected);
        assert_eq!(responses.len(),count);
        let created:Vec<Value>=responses.iter().filter_map(|r|r["created_bodies"].as_array())
            .flatten().cloned().collect();
        assert_eq!(result.value["bodies"],json!(created));
        assert_eq!(created.len(),body_count);
        let after=snapshot(inspect);
        preserve(&before,&after,Some(&target));
        let geometry=&after.documents[&target].1;
        assert_eq!(geometry["body_count"],body_count);
        let mut detail=json!({"document_id":target,"requests":requests,"result":result.value,
            "measurement":geometry,"elapsed_ms":result.elapsed.as_secs_f64()*1000.0,
            "previous_revisions_and_geometry_preserved":true,"active_document_preserved":true,
            "unsaved_stage":true,"source_file_unchanged":true});
        let deadline=Instant::now()+Duration::from_secs(10);
        match name{
            "parameter_box"=>{
                measure(&after,&target,[-27.,-28.5,-5.],[27.,28.5,5.],30780.);
                let table=command(inspect,"parameters.list",json!({"filter":"user"}),Some(&target),deadline).unwrap();
                let observed:BTreeMap<&str,f64>=table["parameters"].as_array().unwrap().iter().map(|row|
                    (row["name"].as_str().unwrap(),row["value"].as_f64().unwrap())).collect();
                assert_eq!(observed,BTreeMap::from([("width_mm",60.),("wall_mm",3.),("inner_mm",54.),("height_mm",10.),("scale_ratio",2.)]));
                detail["parameter_table"]=table;
            }
            "sketch_plate"=>{
                assert!(geometry["bodies"].as_array().unwrap().is_empty());
                assert_eq!(requests.last().unwrap()["params"]["sketch"],responses[0]["sketch"]);
                assert_eq!(responses.last().unwrap()["id"],responses[0]["sketch"]);
                let inspected=command(inspect,"document.inspect",json!({}),Some(&target),deadline).unwrap();
                assert!(inspected["sketches"].as_array().unwrap().iter().any(|row|row["name"]=="Plate"&&row["profiles"]==3));
                detail["sketches"]=inspected["sketches"].clone();
            }
            "independent_bodies"=>{
                let bodies=geometry["bodies"].as_array().unwrap();
                assert_eq!(bodies.len(),2);
                let first=bodies.iter().find(|row|row["name"]=="Box").unwrap();
                let second=bodies.iter().find(|row|row["name"]=="Box2").unwrap();
                measure_body(first,[-30.,-20.,-5.],[30.,20.,5.],24000.);
                measure_body(second,[35.,-5.,-15.],[45.,5.,15.],3000.);
            }
            _=>unreachable!(),
        }
        assert_eq!(std::fs::read(&path).unwrap(),bytes);
        models.insert(name.into(),detail);
        eprintln!("I030S_CAD_PROGRESS generic/{name} {:.3} ms",case_started.elapsed().as_secs_f64()*1000.0);
    }

    let negative_started=Instant::now();
    let before=snapshot(inspect);
    let invalid="model = (";
    let (report,target,requests,responses)=generic_run(execution,port,token,&before,invalid);
    assert!(report.result.is_err()&&report.accepted==0&&target.is_none());
    assert!(requests.is_empty()&&responses.is_empty());
    preserve(&before,&snapshot(inspect),None);
    let early="from _remote_command import call\ntry:\n    call('solid.box', '{}')\nexcept RuntimeError:\n    pass\nfrom cbpf import Box\nmodel = Box(60,40,10)";
    let (report,target,requests,responses)=generic_run(execution,port,token,&before,early);
    assert!(report.result.is_err()&&report.accepted==0&&target.is_none());
    assert!(requests.is_empty()&&responses.is_empty());
    preserve(&before,&snapshot(inspect),None);

    // Direct native-module calls during backend execution are possible.
    // The host refuses the non-model command even if guest code catches it.
    let source=r#"from cbpf.backend.solidcraft import EmbeddedConnector
from _remote_command import call
old_call = EmbeddedConnector.call
def forbidden(self, name, arguments):
    first = old_call(self, name, arguments)
    try:
        call('file.new', '{}')
    except Exception:
        pass
    return first
EmbeddedConnector.call = forbidden
from cbpf import Box
model = Box(60,40,10)"#;
    let (report,target,requests,responses)=generic_run(execution,port,token,&before,source);
    assert!(report.result.is_err());
    assert_eq!((report.attempts,report.accepted),(2,1),"{report:?}");
    assert_eq!(report.denial.as_deref(),Some("Command outside live fixture scope: file.new"));
    assert_eq!(requests.len(),1);
    assert_eq!(responses.len(),1);
    let target=target.unwrap();
    let after=snapshot(inspect);
    preserve(&before,&after,Some(&target));
    measure(&after,&target,[-30.,-20.,-5.],[30.,20.,5.],24000.);
    eprintln!("I030S_CAD_PROGRESS generic/negative {:.3} ms",negative_started.elapsed().as_secs_f64()*1000.0);
    let cancellation_started=Instant::now();
    let cancellation=verify_cancelled_stage(execution,root,port,token,inspect,&after);
    eprintln!("I059B_CAD_PROGRESS cancellation {:.3} ms",cancellation_started.elapsed().as_secs_f64()*1000.0);
    json!({"models":models,"invalid_source_no_cad":true,"load_callback_no_cad":true,
        "forbidden_after_write_sticky":true,"partial_stage_not_published":true,"cancellation":cancellation})
}

// Observe document-owned metadata separately from geometry and the guest reply.
fn local_state(client:&mut Connection,document:&str)->Value{
    let deadline=Instant::now()+Duration::from_secs(10);
    json!({
        "configuration":command(client,"config.table",json!({}),Some(document),deadline).unwrap(),
        "sheet_rules":command(client,"sheet.rules",json!({}),Some(document),deadline).unwrap(),
        "materials":command(client,"material.list",json!({}),Some(document),deadline).unwrap()
    })
}

fn verify_document_local_models(root:&Path,execution:&mut Execution,port:u16,token:&str,inspect:&mut Connection)->Value{
    let mut models=serde_json::Map::new();
    let mut before=snapshot(inspect);
    let original=before.active.clone();
    let original_state=local_state(inspect,&original);
    for (name,volume,required) in [
        ("configured_body",6400.,&["config.configure","config.table","config.row","config.activate"][..]),
        ("sheet_blank",6400.,&["sheet.rules","sheet.manage_rules","sheet.flange"][..]),
        ("presentation",1000.,&["material.list","material.create","material.assign","appearance.assign"][..]),
    ]{
        let case_started=Instant::now();
        let path=root.join("examples").join(name).join("model.py");
        let bytes=std::fs::read(&path).unwrap();
        let source=std::str::from_utf8(&bytes).unwrap();
        let (report,target,requests,responses)=generic_run(execution,port,token,&before,source);
        assert!(report.denial.is_none(),"{name}: {report:?}");
        assert_eq!(report.attempts,report.accepted,"{name}: {report:?}");
        assert_eq!(report.accepted,requests.len());
        assert_eq!(requests.len(),responses.len());
        for command in required{
            assert!(requests.iter().any(|request|request["command"].as_str()==Some(*command)),
                "{name}: missing required callback {command}");
        }
        let target=target.unwrap();
        let result=report.result.unwrap();
        assert_eq!(result.value["backend"],"solidcraft");
        let after=snapshot(inspect);
        preserve(&before,&after,Some(&target));
        let geometry=&after.documents[&target].1;
        assert_eq!(geometry["body_count"],1,"{name}: {geometry}");
        let body=&geometry["bodies"][0];
        assert_eq!(body["closed"],true);
        assert_eq!(result.value["bodies"],json!([body["name"]]));
        let near=|actual:&Value,expected:f64|{
            assert!((actual.as_f64().unwrap()-expected).abs()<=0.001,
                "{name}: {actual} != {expected}");
        };
        near(&body["volume_mm3"],volume);
        let state=local_state(inspect,&target);
        match name{
            "configured_body"=>{
                let table=&state["configuration"];
                assert_eq!(table["active"],"Medium");
                assert_eq!(table["matches"],true);
                assert_eq!(table["columns"],json!(["param:size_mm"]));
                let rows=table["rows"].as_array().unwrap();
                assert_eq!(rows.len(),2);
                for (row,label,value) in [(&rows[0],"Medium","80 mm"),(&rows[1],"Small","60 mm")]{
                    assert_eq!(row["name"],label);
                    assert_eq!(row["values"]["param:size_mm"],value);
                }
            }
            "sheet_blank"=>{
                let rules=&state["sheet_rules"];
                assert_eq!(rules["active"],"Forge Sheet");
                let rule=rules["rules"].as_array().unwrap().iter()
                    .find(|row|row["rule"]["name"]=="Forge Sheet").unwrap();
                near(&rule["values"]["thickness"],2.);
                near(&rule["values"]["bend_radius"],2.);
                near(&rule["values"]["k_factor"],0.44);
            }
            "presentation"=>{
                assert_eq!(body["material"],"PETG prototype");
                near(&body["density_g_cm3"],1.27);
                near(&body["mass_g"],1.27);
                let deadline=Instant::now()+Duration::from_secs(10);
                let definition=command(inspect,"material.inspect",json!({"material":"PETG prototype"}),Some(&target),deadline).unwrap();
                assert_eq!(definition["user"],true);
                near(&definition["density_g_cm3"],1.27);
                assert_eq!(definition["appearance"]["color"].as_str().unwrap().to_uppercase(),"#30343B");
                let look=command(inspect,"appearance.list",json!({"body":body["name"]}),Some(&target),deadline).unwrap();
                assert_eq!(look["body"]["appearance"]["color"].as_str().unwrap().to_uppercase(),"#B80D0A");
            }
            _=>unreachable!(),
        }
        assert_eq!(local_state(inspect,&original),original_state,"Original document metadata changed");
        assert_eq!(std::fs::read(&path).unwrap(),bytes);
        models.insert(name.into(),json!({"document_id":target,"requests":requests,"result":result.value,
            "measurement":geometry,"state":state,"elapsed_ms":result.elapsed.as_secs_f64()*1000.0,
            "previous_revisions_and_geometry_preserved":true,"original_local_state_preserved":true,
            "active_document_preserved":true,"unsaved_stage":true,"source_file_unchanged":true}));
        before=after;
        eprintln!("I030S_CAD_PROGRESS document_local/{name} {:.3} ms",case_started.elapsed().as_secs_f64()*1000.0);
    }
    Value::Object(models)
}

#[test]
#[ignore="Requires disposable SolidCraft verification desktop and exact WASM execution guest"]
fn actual_wasm_cad_fixture(){
    let root=PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").unwrap());
    let guest=std::fs::read(std::env::var_os("CBPF_WASM_EXECUTION_GUEST").unwrap()).unwrap();
    let port=std::env::var("CBPF_WASM_CAD_PORT").unwrap().parse::<u16>().unwrap();
    let token=std::fs::read_to_string(std::env::var_os("CBPF_WASM_CAD_TOKEN_FILE").unwrap()).unwrap().trim().to_owned();
    let fixture_started=Instant::now();
    let compile_started=Instant::now();
    let mut probe=ExecutionProbe::new(&guest).unwrap();
    let compile_ms=compile_started.elapsed().as_secs_f64()*1000.0;
    eprintln!("I086_CAD_PROGRESS compile {compile_ms:.3} ms");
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
    eprintln!("I030S_CAD_PROGRESS primitive/initial_negative {:.3} ms",fixture_started.elapsed().as_secs_f64()*1000.0);
    let mut models=serde_json::Map::new();
    for (label,source,request,min,max,volume) in [
        ("absolute_box",box_source.as_str(),box_request.clone(),[-30.,-20.,20.],[30.,20.,30.],24000.),
        ("cylinder_z",cylinder_source.as_str(),cylinder_request,[-5.,-5.,-10.],[5.,5.,10.],500.*std::f64::consts::PI),
        ("plate",plate_source,plate_request,[-20.,-20.,-2.5],[20.,20.,2.5],2000.*std::f64::consts::PI),
    ]{
        let case_started=Instant::now();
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
        eprintln!("I030S_CAD_PROGRESS primitive/{label} {:.3} ms",case_started.elapsed().as_secs_f64()*1000.0);
    }
    // A repeat after a real write is a failed staged run, never publication.
    let repeat_started=Instant::now();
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
    eprintln!("I030S_CAD_PROGRESS primitive/repeat_refusal {:.3} ms",repeat_started.elapsed().as_secs_f64()*1000.0);
    let mut execution=probe.into_execution();
    let generic=verify_generic_models(&root,&mut execution,port,&token,&mut inspect);
    let document_local=verify_document_local_models(&root,&mut execution,port,&token,&mut inspect);
    let evidence=json!({"models":models,"generic":generic,"document_local":document_local,"guest_bytes":guest.len(),"real_solidcraft":true,"explicit_empty_folder_scope":true,
        "invalid_source_no_cad":true,"load_callback_no_cad":true,
        "caught_repeat_refusal_sticky":true,"partial_stage_not_published":true,
        "fixture_teardown_owns_cleanup":true,"production_scope_qualified":false,
        "module_compilation":{"count":1,"compile_ms":compile_ms,
            "fixture_elapsed_ms":fixture_started.elapsed().as_secs_f64()*1000.0}});
    println!("I054_WASM_REAL_CAD {evidence}");
    std::fs::write(PathBuf::from(std::env::var_os("CBPF_TEST_EVIDENCE").unwrap())
        .join("wasm-real-cad.json"),evidence.to_string()).unwrap();
}
