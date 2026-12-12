//! Actual pinned CBPF backend with one test-only command import.
use cbpf_remote_model_execution::wasm::{Execution,ExecutionProbe,Validator};
use serde_json::{Value,json};
use std::path::PathBuf;

#[cfg(feature="embedded-wasm")]
#[path="../build.rs"]
#[allow(dead_code)]
mod embedded_build_input;

fn same_json(actual:&Value,expected:&Value)->bool{
    match (actual,expected){
        (Value::Number(a),Value::Number(b))=>a==b||a.as_f64().zip(b.as_f64())
            .is_some_and(|(x,y)|x.abs()<=1000.0&&y.abs()<=1000.0&&x==y),
        (Value::Array(a),Value::Array(b))=>a.len()==b.len()&&a.iter().zip(b).all(|(a,b)|same_json(a,b)),
        (Value::Object(a),Value::Object(b))=>a.len()==b.len()&&a.iter()
            .all(|(k,v)|b.get(k).is_some_and(|e|same_json(v,e))),
        _=>actual==expected,
    }
}

fn generic_models(root:&std::path::Path,guest:&[u8])->Value{
    use std::{collections::BTreeMap,sync::{Arc,Mutex}};
    let mut execution=Execution::new(guest).unwrap();
    let mut evidence=serde_json::Map::new();
    for (name,count,bodies) in [
        ("independent_bodies",2,json!(["FixtureBody","SecondObserved"])),
        ("parameter_box",6,json!(["FixtureBody"])),
    ]{
        let directory=root.join("examples").join(name);
        let source=std::fs::read_to_string(directory.join("model.py")).unwrap();
        let fixture:Value=serde_json::from_slice(&std::fs::read(directory.join("connector-fixture.json")).unwrap()).unwrap();
        let key=|command:&str,params:&Value|->Option<(String,String)>{
            let identity=params.get("body_name").or_else(||params.get("name"))?.as_str()?;
            Some((command.to_owned(),identity.to_owned()))
        };
        let mut responses=BTreeMap::new();
        let mut expected=Vec::new();
        for row in fixture.as_array().unwrap().iter().filter(|row|row["request"]["params"]["name"]=="execute"){
            let request=row["request"]["params"]["arguments"].clone();
            let reply:Value=serde_json::from_str(row["response"]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
            let identity=key(request["command"].as_str().unwrap(),&request["params"]).unwrap();
            assert!(responses.insert(identity,reply).is_none());
            expected.push(request);
        }
        // The synthetic backend supplies responses by command/entity identity,
        // not an expected sequence or geometry implementation. Sequence is
        // compared independently only after the actual guest has completed.
        let observed=Arc::new(Mutex::new(Vec::new()));
        let capture=observed.clone();
        let report=execution.run(&source,move|command,params,left|{
            assert!(!left.is_zero());
            let identity=key(command,&params).ok_or("Unknown synthetic entity")?;
            capture.lock().unwrap().push(json!({"command":command,"params":params}));
            responses.get(&identity).cloned().ok_or_else(||"Unknown synthetic command".into())
        });
        assert_eq!((report.attempts,report.accepted),(count,count),"{name}: {report:?}");
        assert!(report.denial.is_none());
        let result=report.result.unwrap();
        assert_eq!(result.value["backend"],"solidcraft");
        assert_eq!(result.value["bodies"],bodies);
        let actual=observed.lock().unwrap();
        assert_eq!(actual.len(),expected.len());
        assert!(actual.iter().zip(&expected).all(|(a,b)|same_json(a,b)),"{name}: {actual:?} != {expected:?}");
        evidence.insert(name.into(),json!({"attempts":report.attempts,"accepted":report.accepted,
            "request_bytes":report.request_bytes,"reply_bytes":report.reply_bytes,
            "result":result.value,"elapsed_ms":result.elapsed.as_secs_f64()*1000.0,
            "observed":&*actual}));
    }
    Value::Object(evidence)
}

#[test]
#[ignore="Requires the actual execution-test WASM guest and pinned CBPF"]
fn actual_cbpf_backend_command(){
    let root=PathBuf::from(std::env::var_os("CBPF_TEST_SOURCE").unwrap());
    let guest=std::fs::read(std::env::var_os("CBPF_WASM_EXECUTION_GUEST").unwrap()).unwrap();
    // Never let the callback-enabled guest enter the zero-import validator.
    assert!(Validator::new(&guest).is_err_and(|e|e.contains("imports are forbidden")));
    let mut probe=ExecutionProbe::new(&guest).unwrap();
    let example=root.join("examples/absolute_box");
    let source=std::fs::read_to_string(example.join("model.py")).unwrap();
    let fixture:Value=serde_json::from_slice(
        &std::fs::read(example.join("connector-fixture.json")).unwrap()).unwrap();
    let native=fixture.as_array().unwrap().iter().find(|row|
        row["request"]["params"]["name"]=="execute").unwrap();
    let expected=native["request"]["params"]["arguments"].clone();
    let response:Value=serde_json::from_str(
        native["response"]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();

    let first=probe.execute(&source,expected.clone(),response.clone(),false);
    assert_eq!((first.attempts,first.accepted),(1,1),"{first:?}");
    assert!(first.denial.is_none());
    let result=first.result.unwrap();
    assert_eq!(result.value["backend"],"solidcraft");
    assert_eq!(result.value["bodies"],response["created_bodies"]);
    assert_eq!(result.value["bodies"],json!(["FixtureBody"]));

    let invalid=probe.execute("model = (",expected.clone(),response.clone(),false);
    assert!(invalid.result.is_err());
    assert_eq!((invalid.attempts,invalid.accepted),(0,0));
    assert!(invalid.denial.is_none());

    let premature=format!(
        "from _remote_command import call\ntry:\n    call('solid.box', '{{}}')\nexcept RuntimeError:\n    pass\n{source}");
    let early=probe.execute(&premature,expected.clone(),response.clone(),false);
    assert!(early.result.is_err());
    assert!(early.attempts>=1&&early.accepted==0,"{early:?}");
    assert_eq!(early.denial.as_deref(),Some("Callback refused during model load"));

    let wrong=probe.execute(&source,json!({"command":"not.the.fixture","params":{}}),
        response.clone(),false);
    assert!(wrong.result.is_err());
    assert_eq!((wrong.attempts,wrong.accepted),(1,0));
    assert_eq!(wrong.denial.as_deref(),Some("Unexpected fixture command"));

    let oversized=probe.execute(&source,expected.clone(),json!({"padding":"x".repeat(65536)}),false);
    assert!(oversized.result.is_err());
    assert_eq!((oversized.attempts,oversized.accepted),(1,0));
    assert_eq!(oversized.denial.as_deref(),Some("Host response exceeds callback buffer"));

    let refused=probe.execute(&source,expected.clone(),response.clone(),true);
    assert!(refused.result.is_err());
    assert_eq!((refused.attempts,refused.accepted),(1,0));
    assert_eq!(refused.denial.as_deref(),Some("Synthetic host refusal"));

    // Even when guest Python catches the second refusal and returns the first
    // valid result, the host must not report a successful execution.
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
{source}"#);
    let repeated=probe.execute(&duplicate,expected.clone(),response.clone(),false);
    assert!(repeated.result.is_err());
    assert_eq!((repeated.attempts,repeated.accepted),(2,1),"{repeated:?}");
    assert_eq!(repeated.denial.as_deref(),Some("Unexpected repeated fixture command"));

    let recovery=probe.execute(&source,expected,response.clone(),false);
    assert_eq!((recovery.attempts,recovery.accepted),(1,1),"{recovery:?}");
    assert!(recovery.denial.is_none());
    let recovered=recovery.result.unwrap();
    assert_eq!(result.value,recovered.value);

    // Cancellation is an independent host decision, not a Python exception
    // or permission to undo the callback's effects.
    use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
    #[cfg(feature="embedded-wasm")]
    let mut execution={
        assert!(Execution::embedded_guest_bytes()==guest.as_slice(),"Embedded guest differs from the verified input");
        Execution::embedded().unwrap()
    };
    #[cfg(not(feature="embedded-wasm"))]
    let mut execution=Execution::new(&guest).unwrap();
    let ir=execution.validate_ir(&source).unwrap();
    let expected_ir:Value=serde_json::from_slice(&std::fs::read(example.join("expected-ir.yml")).unwrap()).unwrap();
    assert!(same_json(&ir.ir,&expected_ir),"{:?} != {:?}",ir.ir,expected_ir);
    use cbpf_remote_model_execution::ModelValidation;
    assert!(matches!(execution.validate_model(&source),ModelValidation::Valid));
    assert!(matches!(execution.validate_model("model = ("),ModelValidation::Invalid(_)));
    assert!(matches!(execution.validate_model(&premature),ModelValidation::Unavailable(message) if message.contains("CAD access is forbidden")));
    let pre=execution.run_cancellable(&source,Arc::new(AtomicBool::new(true)),
        |_,_,_|panic!("Pre-cancelled source reached CAD"));
    assert_eq!((pre.attempts,pre.accepted),(0,0));
    assert_eq!(pre.result.unwrap_err().resource,Some("Cancelled"));
    let flag=Arc::new(AtomicBool::new(false));
    let signal=flag.clone();
    let reply=response.clone();
    let mut calls=0;
    let cancelled=execution.run_cancellable(&duplicate,flag,move|_,_,_|{
        calls+=1;
        if calls==2 {signal.store(true,Ordering::Release);}
        Ok(reply.clone())
    });
    // The guest catches the second refusal and attempts to return the first
    // valid response. Cancellation still invalidates the whole evaluation.
    assert_eq!((cancelled.attempts,cancelled.accepted),(2,1));
    assert_eq!(cancelled.denial.as_deref(),Some("Model evaluation cancelled"));
    assert_eq!(cancelled.result.unwrap_err().resource,Some("Cancelled"));
    let reply=response.clone();
    let recovered_run=execution.run_cancellable(&source,Arc::new(AtomicBool::new(false)),
        move|_,_,_|Ok(reply.clone()));
    assert_eq!((recovered_run.attempts,recovered_run.accepted),(1,1));
    assert_eq!(recovered_run.result.unwrap().value,result.value);

    // The same compiled engine creates a fresh guest for each evaluation.
    assert_eq!(result.diagnostic,"");
    assert!(!result.diagnostic_truncated);
    let output_cases=[
        ("ordered",format!("import sys\nprint('café 🧰', end='')\nprint(' stderr', file=sys.stderr)\n{source}"),
         "café 🧰 stderr\n".to_owned(),false),
        ("exact",format!("print('🧰' * 4096, end='')\n{source}"),"🧰".repeat(4096),false),
        ("overflow",format!("print('é' * 4096, end='')\nprint('discarded')\n{source}"),
         "é".repeat(4096)+"\n[output truncated]",true),
        ("fresh",source.clone(),String::new(),false),
    ];
    let mut output_evidence=serde_json::Map::new();
    for (name,model,text,truncated) in output_cases{
        let reply=response.clone();
        let report=execution.run(&model,move|_,_,_|Ok(reply.clone()));
        assert_eq!((report.attempts,report.accepted),(1,1),"{name}: {report:?}");
        let observed=report.result.unwrap();
        assert_eq!(observed.value,result.value);
        assert_eq!(observed.diagnostic,text,"{name}");
        assert_eq!(observed.diagnostic_truncated,truncated);
        output_evidence.insert(name.into(),json!({"characters":observed.diagnostic.chars().count(),
            "bytes":observed.diagnostic.len(),"truncated":truncated,"exact":true}));
    }
    let filename="project/één model.py";
    let named_source=format!("assert __file__ == {}\n{source}",json!(filename));
    let named_ir=execution.validate_named_ir(filename,&named_source).unwrap();
    assert!(same_json(&named_ir.ir,&expected_ir));
    let reply=response.clone();
    let named=execution.run_named_cancellable(filename,&named_source,Arc::new(AtomicBool::new(false)),
        move|_,_,_|Ok(reply.clone()));
    assert_eq!((named.attempts,named.accepted),(1,1));
    assert_eq!(named.result.unwrap().value,result.value);
    let invalid=execution.run_named_cancellable(filename,"raise RuntimeError('named model marker')",
        Arc::new(AtomicBool::new(false)),|_,_,_|panic!("Invalid model reached CAD"));
    assert_eq!((invalid.attempts,invalid.accepted),(0,0));
    let diagnostic=invalid.result.unwrap_err();
    assert!(diagnostic.model_error&&diagnostic.message.contains(filename)&&diagnostic.message.contains("named model marker"),"{}",diagnostic.message);
    let bad=execution.run_named_cancellable("",&source,Arc::new(AtomicBool::new(false)),
        |_,_,_|panic!("Invalid filename reached CAD"));
    assert_eq!((bad.attempts,bad.accepted),(0,0));
    assert_eq!(bad.result.unwrap_err().progress,0);
    let default=execution.validate_ir(&format!("assert __file__ == '<model>'\n{source}")).unwrap();
    assert!(same_json(&default.ir,&expected_ir));
    let generic=generic_models(&root,&guest);
    let evidence=json!({
        "generic_models":generic,"model_output":output_evidence,
        "embedded_guest":{"exact_bytes":cfg!(feature="embedded-wasm"),"validated_and_ran":cfg!(feature="embedded-wasm"),"bytes":guest.len()},
        "named_input":{"exact_filename":true,"diagnostic":true,"fresh_default":true,"invalid_filename_refused":true,"same_geometry_result":true},
        "shared_guest_validation":{"expected_ir":true,"valid":true,"invalid":true,
            "caught_callback_refused":true,"recovery":true,"cad_executed":false,
            "valid_ms":ir.elapsed.as_secs_f64()*1000.0},
        "pre_cancelled_no_callback":true,"callback_cancelled":true,"cancel_recovery":true,
        "guest_bytes":guest.len(),"imports":["remote.command"],"synthetic":true,
        "request":first.observed,"response":response,"result":result.value,
        "first_ms":result.elapsed.as_secs_f64()*1000.0,
        "memory_bytes":result.memory_bytes,"fuel_used":result.fuel_used,
        "invalid_source_no_dispatch":true,"load_callback_refused":true,
        "unexpected_command_refused":true,"synthetic_refusal":true,"oversize_reply_refused":true,
        "caught_repeat_refusal_sticky":true,"recovery":recovered.value,
        "recovery_ms":recovered.elapsed.as_secs_f64()*1000.0,
    });
    println!("I053_WASM_COMMAND_PROBE {evidence}");
    if let Some(path)=std::env::var_os("CBPF_TEST_EVIDENCE"){
        std::fs::write(PathBuf::from(path).join("wasm-execution-probe.json"),evidence.to_string()).unwrap();
    }
}

#[test]
fn rejects_missing_or_wrong_import(){
    let empty=[0,97,115,109,1,0,0,0];
    assert!(ExecutionProbe::new(&empty).is_err_and(|e|e.contains("exactly remote.command")));
    let wrong=[0,97,115,109,1,0,0,0,1,4,1,96,0,0,2,9,1,3,b'e',b'n',b'v',1,b'x',0,0];
    assert!(ExecutionProbe::new(&wrong).is_err_and(|e|e.contains("exactly remote.command")));
    let wrong_signature=[0,97,115,109,1,0,0,0,1,4,1,96,0,0,2,18,1,6,
        b'r',b'e',b'm',b'o',b't',b'e',7,b'c',b'o',b'm',b'm',b'a',b'n',b'd',0,0];
    assert!(ExecutionProbe::new(&wrong_signature).is_err_and(|e|e.contains("signature")));
}
