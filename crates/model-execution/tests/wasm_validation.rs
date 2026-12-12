//! Actual isolated validation qualification against the exact pinned CBPF source.
use cbpf_remote_model_execution::{wasm::Validator,MODEL_SOURCE_LIMIT,ModelValidation};
use serde_json::{Value,json};
use std::{path::PathBuf,net::TcpListener,time::{Instant,Duration,SystemTime,UNIX_EPOCH}};

const PLATE:&str="from cbpf import Cylinder\nmodel = Cylinder(d=40, h=5)";

fn equal(a:&Value,b:&Value)->bool{
    match(a,b){
        (Value::Number(a),Value::Number(b))=>a.as_f64()==b.as_f64(),
        (Value::Array(a),Value::Array(b))=>a.len()==b.len()&&a.iter().zip(b).all(|(a,b)|equal(a,b)),
        (Value::Object(a),Value::Object(b))=>a.len()==b.len()&&a.iter().all(|(k,a)|b.get(k).is_some_and(|b|equal(a,b))),
        _=>a==b,
    }
}
fn validate(v:&mut Validator,s:&str)->cbpf_remote_model_execution::wasm::Validation{
    v.validate(s).unwrap_or_else(|e|panic!("Validation failed at progress {}: {}",e.progress,e.message))
}
fn observe(result:&cbpf_remote_model_execution::wasm::Validation)->Value{
    json!({"elapsed_ms":result.elapsed.as_secs_f64()*1000.0,"memory_bytes":result.memory_bytes,
           "fuel_used":result.fuel_used,"ir":result.ir})
}
#[test]
#[ignore="Requires actual separately compiled pinned WASM guest"]
fn actual_cbpf_guest_validation_and_capability_denial(){
    let root=PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").unwrap());
    let guest=std::fs::read(std::env::var_os("CBPF_WASM_GUEST").unwrap()).unwrap();
    let start=Instant::now();
    let mut validator=Validator::new(&guest).unwrap();
    let compile_ms=start.elapsed().as_secs_f64()*1000.0;
    let mut models=serde_json::Map::new();
    for name in ["absolute_box","cylinder_z"]{
        let dir=root.join("examples").join(name);
        let source=std::fs::read_to_string(dir.join("model.py")).unwrap();
        let expected:Value=serde_json::from_slice(&std::fs::read(dir.join("expected-ir.yml")).unwrap()).unwrap();
        let observed=validate(&mut validator,&source);
        assert!(equal(&observed.ir,&expected),"{} != {}",observed.ir,expected);
        models.insert(name.into(),observe(&observed));
    }
    let plate=validate(&mut validator,PLATE);
    assert!(equal(&plate.ir["objects"][0]["geometry"],&json!({"type":"cylinder","diameter":40,"height":5,"axis":"Z"})));
    models.insert("plate".into(),observe(&plate));
    let filename="project/één model.py";
    let named=validator.validate_named(filename,&format!("assert __file__ == {}\n{PLATE}",json!(filename))).unwrap();
    assert!(equal(&named.ir,&plate.ir));
    let diagnostic=validator.validate_named(filename,"raise RuntimeError('named model marker')").unwrap_err();
    assert!(diagnostic.model_error&&diagnostic.progress==2);
    assert!(diagnostic.message.contains(filename)&&diagnostic.message.contains("named model marker"),"{}",diagnostic.message);
    for filename in ["", "bad\0filename", &"é".repeat(2049)]{
        assert_eq!(validator.validate_named(filename,PLATE).unwrap_err().progress,0);
    }
    let fresh_named=validate(&mut validator,&format!("assert __file__ == '<model>'\n{PLATE}"));
    assert!(equal(&fresh_named.ir,&plate.ir));
    let invalid=validator.validate("from cbpf import Box\nmodel = Box(").unwrap_err();
    assert_eq!(invalid.progress,2);
    assert!(invalid.model_error);
    assert!(invalid.message.contains("Syntax")||invalid.message.contains("SYNTAX"),"{}",invalid.message);
    let runtime=validator.validate("raise RuntimeError('I052 runtime marker')").unwrap_err();
    assert_eq!(runtime.progress,2,"{}",runtime.message);
    assert!(runtime.model_error);
    assert!(runtime.message.contains("I052 runtime marker"),"{}",runtime.message);
    for invalid in ["", "model = None\0"] {
        assert_eq!(validator.validate(invalid).unwrap_err().progress,0);
    }
    let oversize=validator.validate(&"x".repeat(MODEL_SOURCE_LIMIT+1)).unwrap_err();
    assert_eq!(oversize.progress,0);
    assert!(oversize.message.contains("Invalid source"));
    // The host gives the guest no actual files or sockets. Verify external
    // marker files and a listening socket independently, not only Python errors.
    let folder=std::env::temp_dir().join(format!("cbpf-wasm-{}-{}",std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&folder).unwrap();
    let secret=folder.join("host-secret.txt");
    let written=folder.join("guest-written.txt");
    let launched=folder.join("guest-launched.txt");
    std::fs::write(&secret,"host-only-marker").unwrap();
    let listener=TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let python=std::env::var("CBPF_TEST_PYTHON").unwrap();
    assert!(!std::env::var("CBPF_WASM_TEST_SECRET").unwrap().is_empty());
    let probe=format!(r#"from cbpf import Cylinder

def test_denial():
    try:
        f = open({secret}, 'r')
        data = f.read()
        f.close()
    except Exception:
        pass
    else:
        raise AssertionError('host file read succeeded')
    try:
        f = open({written}, 'w')
        f.write('untrusted')
        f.close()
    except Exception:
        pass
    else:
        raise AssertionError('host file write succeeded')
    try:
        import socket
        s = socket.create_connection(('127.0.0.1', {port}), timeout=0.1)
        s.close()
    except Exception:
        pass
    else:
        raise AssertionError('host socket succeeded')
    try:
        import subprocess
        subprocess.run([{python}, '-c', {command}, {launched}], check=True)
    except Exception:
        pass
    else:
        raise AssertionError('host process succeeded')
    try:
        import os
        value = os.environ.get('CBPF_WASM_TEST_SECRET')
    except Exception:
        value = None
    assert value is None

test_denial()
model = Cylinder(d=40, h=5)
"#,secret=json!(secret),written=json!(written),port=listener.local_addr().unwrap().port(),
        python=json!(python),command=json!("import pathlib,sys; pathlib.Path(sys.argv[1]).touch()"),
        launched=json!(launched));
    let denied=validate(&mut validator,&probe);
    assert!(equal(&denied.ir,&plate.ir));
    assert_eq!(std::fs::read_to_string(&secret).unwrap(),"host-only-marker");
    assert!(!written.exists()&&!launched.exists());
    assert_eq!(listener.accept().unwrap_err().kind(),std::io::ErrorKind::WouldBlock);
    std::fs::remove_dir_all(&folder).unwrap();
    // Guest code can modify its own interpreter, but not a subsequent instance.
    let marker=validate(&mut validator,&format!("import builtins\nbuiltins._cbpf_i052_marker = True\n{PLATE}"));
    assert!(equal(&marker.ir,&plate.ir));
    let fresh=validate(&mut validator,&format!("import builtins\nassert not hasattr(builtins, '_cbpf_i052_marker')\n{PLATE}"));
    assert!(equal(&fresh.ir,&plate.ir));
    // Deliberately produce a result larger than the ABI permits. Guest IR is not trusted.
    let oversized_result=validator.validate(&format!("from cbpf.ir.model import ModelIR\nModelIR.to_dict = lambda self: {{'type': 'model', 'objects': [], 'padding': 'x' * (2 * 1024 * 1024)}}\n{PLATE}")).unwrap_err();
    assert_eq!(oversized_result.progress,3,"{}",oversized_result.message);
    assert!(oversized_result.message.contains("exceeds limit"),"{}",oversized_result.message);
    // Allocation above the store memory limit must fail before producing IR.
    let memory_failure=validator.validate(&format!("data = bytearray(300 * 1024 * 1024)\n{PLATE}")).unwrap_err();
    assert_eq!(memory_failure.progress,2,"{}",memory_failure.message);
    assert!(memory_failure.message.to_lowercase().contains("memory") || memory_failure.message.to_lowercase().contains("alloc"),"{}",memory_failure.message);
    assert_eq!(memory_failure.resource,None,"{}",memory_failure.message);
    let start=Instant::now();
    let exhausted=validator.validate("from cbpf import Cylinder\nwhile True: pass\nmodel = Cylinder(d=40,h=5)").unwrap_err();
    assert_eq!(exhausted.progress,2,"{}",exhausted.message);
    assert!(matches!(exhausted.resource,Some("OutOfFuel"|"Interrupt")),"{}",exhausted.message);
    assert!(!exhausted.model_error);
    assert!(start.elapsed()<Duration::from_secs(20));
    let recovery=validate(&mut validator,PLATE);
    assert!(equal(&recovery.ir,&plate.ir));
    for result in [&plate, &denied, &marker, &fresh, &recovery] {
        assert!(result.memory_bytes<=256*1024*1024);
    }
    assert_eq!(validator.validate_model(PLATE),ModelValidation::Valid);
    let invalid_feedback=validator.validate_model("from cbpf import Box\nmodel = Box(");
    assert!(matches!(&invalid_feedback,ModelValidation::Invalid(message) if message.contains("Syntax")||message.contains("SYNTAX")));
    let unavailable_feedback=validator.validate_model("");
    assert!(matches!(&unavailable_feedback,ModelValidation::Unavailable(_)));
    let evidence=json!({"model_validation_feedback":{"valid":true,"invalid":true,"unavailable":true,"cad_executed":false},"imports":0,"guest_bytes":guest.len(),"compile_ms":compile_ms,
        "models":models,"named_input":{"exact_filename":true,"diagnostic":true,"fresh_default":true,"invalid_filename_refused":true},"invalid_source":true,"runtime_error":true,"oversize_refused":true,
        "fresh_interpreter":true,"oversize_result_refused":true,"memory_limit_refused":true,
        "memory_failure":memory_failure.message,
        "host_file_read_write_denied":true,"host_network_denied":true,"host_process_denied":true,
        "host_environment_denied":true,"denial_probe":observe(&denied),
        "resource_trap":exhausted.resource,"progress":exhausted.progress,"recovery":observe(&recovery)});
    println!("I052_WASM_VALIDATION {}",evidence);
    if let Some(path)=std::env::var_os("CBPF_TEST_EVIDENCE"){
        std::fs::write(PathBuf::from(path).join("wasm-validation.json"),evidence.to_string()).unwrap();
    }
}

#[test]
fn rejects_module_with_import(){
    let module=[0,97,115,109,1,0,0,0,1,4,1,96,0,0,2,9,1,3,b'e',b'n',b'v',1,b'x',0,0];
    assert!(Validator::new(&module).is_err_and(|e|e.contains("imports are forbidden")));
}
