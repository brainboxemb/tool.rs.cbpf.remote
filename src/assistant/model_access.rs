//! Scoped model authoring adapted from Forge CAD Remote src/model_access.rs (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
// The existing Editor is the sole source owner. No file or CAD handles.
use crate::{document::{Editor, Tab, validation::{self, ValidationService}}, reference::{Catalog, authoring}};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub(super) const MAX_MODEL_JSON: usize = 60 * 1024;
const MAX_CREATED: usize = 32;
pub(super) const NAMES: [&str; 7] = ["api_index","api_lookup","model_list","model_create","model_read","model_update","model_validate"];

pub(crate) struct ModelGrant {
    allowed: HashSet<u64>,
    created: HashMap<String, u64>,
    revoked: bool,
}

impl ModelGrant {
    /// Called only by the trusted owner when the user grants the current model.
    pub(crate) fn new(editor: &Editor) -> Self {
        Self { allowed: HashSet::from([editor.active_id()]), created: HashMap::new(), revoked: false }
    }

    pub(crate) fn revoke(&mut self) {
        self.revoked = true;
        self.allowed.clear();
        self.created.clear();
    }

    pub(crate) fn catalogue(&self) -> Result<Value, String> {
        if self.revoked { return Err("Model grant revoked".into()); }
        let id = json!({"type":"string","maxLength":32,"description":"Opaque model ID returned by model_list or model_create"});
        let revision = json!({"type":"integer","minimum":0});
        let source = json!({"type":"string","maxLength":65536,"description":"Complete ForgeScript source; serialized arguments must fit 60 KiB"});
        let spec = |name: &str, description: &str, properties: Value, required: Value| {
            json!({"name":name,"description":description,"inputSchema":{
                "type":"object","properties":properties,"required":required,"additionalProperties":false}})
        };
        let mut list = authoring::tools();
        list["tools"].as_array_mut().expect("reference tool schema").extend([
            spec("model_list", "List only models authorized in this session. No file or GUI state.", json!({}), json!([])),
            spec("model_create", "Create an unsaved in-memory ForgeScript model. Repeating request_id never creates another model. No execution.",
                json!({"name":{"type":"string","maxLength":128},"source":source,"request_id":{"type":"string","maxLength":64}}),
                json!(["name","source","request_id"])),
            spec("model_read", "Read the current source and revision of an authorized model.",
                json!({"model_id":id}), json!(["model_id"])),
            spec("model_update", "Replace source at the expected revision. No save or execution.",
                json!({"model_id":id,"revision":revision,"source":source}), json!(["model_id","revision","source"])),
            spec("model_validate", "Validate the exact current revision in isolated CBPF. Poll the same revision until valid, invalid or unavailable. Never executes CAD.",
                json!({"model_id":id,"revision":revision}), json!(["model_id","revision"])),
        ]);
        Ok(list)
    }

    pub(crate) fn call(&mut self, name: &str, args: &Value, editor: &mut Editor, blocked: bool) -> Result<Value, String> {
        self.call_with_validation(name,args,editor,blocked,None)
    }

    pub(crate) fn call_with_validation(&mut self, name:&str, args:&Value, editor:&mut Editor,
        blocked:bool, service:Option<&mut ValidationService>)->Result<Value,String>{
        self.call_with_update(name,args,editor,blocked,service,Editor::update_agent_model)
    }

    pub(super) fn call_with_update(&mut self, name:&str,args:&Value,editor:&mut Editor,blocked:bool,
        service:Option<&mut ValidationService>,update:impl FnOnce(&mut Editor,u64,u64,&str)->Result<(),String>)->Result<Value,String>{
        if self.revoked { return Err("Model grant revoked".into()); }
        if args.to_string().len() > MAX_MODEL_JSON { return Err("Model arguments exceed limit".into()); }
        let result = match name {
            "api_index" | "api_lookup" => authoring::call(Catalog::load().map_err(str::to_owned)?, name, args)?,
            "model_list" => {
                keys(args, &[])?;
                json!({"models": editor.tabs().iter().filter(|tab| self.allowed.contains(&tab.id()))
                    .map(summary).collect::<Vec<_>>()})
            }
            "model_create" => {
                keys(args, &["name","source","request_id"])?;
                let name = text(args, "name")?;
                let source = text(args, "source")?;
                let request = text(args, "request_id")?;
                if request.is_empty() || request.len() > 64 ||
                    !request.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                    return Err("Invalid creation request ID".into());
                }
                if let Some(id) = self.created.get(request) {
                    // Replay retrieves the existing model, never reapplies its payload.
                    return editor.tabs().iter().find(|tab| tab.id() == *id).map(summary)
                        .ok_or_else(|| "Created model is no longer available".into());
                }
                if blocked { return Err("Model authoring temporarily unavailable".into()); }
                if self.created.len() >= MAX_CREATED { return Err("Session creation limit reached".into()); }
                let id = editor.create_agent_model(name, source)?;
                self.allowed.insert(id);
                self.created.insert(request.to_owned(), id);
                summary(editor.tabs().iter().find(|tab| tab.id() == id).expect("just created"))
            }
            "model_read" => {
                keys(args, &["model_id"])?;
                let tab = self.authorized(args, editor)?;
                let mut row = summary(tab);
                row["source"] = json!(tab.text());
                row
            }
            "model_update" => {
                keys(args, &["model_id","revision","source"])?;
                let id = self.authorized(args, editor)?.id();
                if blocked { return Err("Model authoring temporarily unavailable".into()); }
                let revision = args["revision"].as_u64().ok_or("Invalid revision")?;
                let source = text(args, "source")?;
                update(editor,id,revision,source)?;
                summary(editor.tabs().iter().find(|tab| tab.id() == id).expect("just updated"))
            }
            "model_validate" => {
                keys(args,&["model_id","revision"])?;
                let tab=self.authorized(args,editor)?;
                let id=tab.id();
                let revision=args["revision"].as_u64().ok_or("Invalid revision")?;
                if tab.revision()!=revision||revision==u64::MAX{return Err("Stale model revision".into());}
                if blocked{return Err("Model validation temporarily unavailable".into());}
                match service{
                    Some(service)=>service.request(editor,id,revision)?,
                    None=>validation::unavailable(id,revision),
                }
            }
            _ => return Err("Unknown model tool".into()),
        };
        if result.to_string().len() > MAX_MODEL_JSON { return Err("Model response exceeds limit".into()); }
        Ok(result)
    }

    fn authorized<'a>(&self, args: &Value, editor: &'a Editor) -> Result<&'a Tab, String> {
        let id = model_id(text(args, "model_id")?)?;
        if !self.allowed.contains(&id) { return Err("Model is not authorized or no longer available".into()); }
        editor.tabs().iter().find(|tab| tab.id() == id)
            .ok_or_else(|| "Model is not authorized or no longer available".into())
    }
}

fn model_id(value: &str) -> Result<u64, String> {
    let id = value.strip_prefix("model-").and_then(|s| s.parse::<u64>().ok())
        .filter(|id| *id > 0).ok_or("Invalid model ID")?;
    if format!("model-{id}") != value { return Err("Invalid model ID".into()); }
    Ok(id)
}

fn summary(tab: &Tab) -> Value {
    json!({"model_id":format!("model-{}",tab.id()),"name":tab.label(),"revision":tab.revision()})
}

fn keys(args: &Value, expected: &[&str]) -> Result<(), String> {
    let object = args.as_object().ok_or("Arguments must be an object")?;
    if object.len() != expected.len() || !expected.iter().all(|key| object.contains_key(*key)) {
        return Err("Unexpected model arguments".into());
    }
    Ok(())
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args[key].as_str().filter(|s| !s.contains('\0')).ok_or_else(|| "Invalid model argument".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(grant: &mut ModelGrant, editor: &mut Editor, request: &str, source: &str) -> Value {
        grant.call("model_create", &json!({"name":"Round plate","source":source,"request_id":request}), editor, false).unwrap()
    }

    #[test]
    fn former_authoring_tools_share_one_editor_and_keep_exact_scope() {
        let mut editor = Editor::default();
        editor.set_text("private".into());
        let private = editor.active_id();
        editor.new_buffer().unwrap();
        editor.set_text("shared".into());
        let shared = editor.active_id();
        let mut grant = ModelGrant::new(&editor);
        let tools = grant.catalogue().unwrap();
        let names = tools["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect::<Vec<_>>();
        assert_eq!(names, ["api_index","api_lookup","model_list","model_create","model_read","model_update","model_validate"]);
        let list = grant.call("model_list", &json!({}), &mut editor, false).unwrap();
        assert_eq!(list["models"].as_array().unwrap().len(), 1);
        assert_eq!(list["models"][0]["model_id"], format!("model-{shared}"));
        assert!(grant.call("model_read", &json!({"model_id":format!("model-{private}")}), &mut editor, false).is_err());
        let shared_before = editor.capture_source();
        let source = "from cbpf import Cylinder\nmodel = Cylinder(d=40,h=5)";
        let created = create(&mut grant, &mut editor, "round-plate", source);
        let id = created["model_id"].as_str().unwrap();
        let revision = created["revision"].as_u64().unwrap();
        assert_eq!(created["name"], "Round plate");
        assert_eq!(editor.active_id(), shared);
        assert!(editor.matches_run(&shared_before));
        assert_eq!(editor.tab_count(), 3);
        assert_eq!(create(&mut grant, &mut editor, "round-plate", "do not replace"), created);
        assert_eq!(editor.tab_count(), 3);
        let read = grant.call("model_read", &json!({"model_id":id}), &mut editor, false).unwrap();
        assert_eq!(read["source"], source);
        assert!(read.get("path").is_none());
        let replacement = "from cbpf import Cylinder\nmodel = Cylinder(d=50,h=5)";
        let updated = grant.call("model_update", &json!({"model_id":id,"revision":revision,"source":replacement}), &mut editor, false).unwrap();
        assert_eq!(updated["revision"], revision + 1);
        assert!(grant.call("model_update", &json!({"model_id":id,"revision":revision,"source":"stale"}), &mut editor, false).is_err());
        assert_eq!(editor.active_id(), shared);
        assert!(editor.matches_run(&shared_before));
        editor.select(model_id(id).unwrap()).unwrap();
        assert_eq!(editor.text(), replacement);
        assert_eq!(editor.path(), "");
        assert!(editor.dirty());
        assert!(editor.capture_source().is_agent_origin());
        editor.select(private).unwrap();
        assert_eq!(editor.text(), "private");
        editor.close_tab(model_id(id).unwrap(), true).unwrap();
        assert!(grant.call("model_read", &json!({"model_id":id}), &mut editor, false).is_err());
        assert!(grant.call("model_create", &json!({"name":"Round plate","source":source,"request_id":"round-plate"}), &mut editor, false).is_err());
        assert_eq!(editor.tab_count(), 2);
    }

    #[test]
    fn identity_change_revoke_and_no_implicit_authority() {
        let mut editor = Editor::default();
        let blank_id = editor.active_id();
        let mut grant = ModelGrant::new(&editor);
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("private.py");
        std::fs::write(&private, "private file").unwrap();
        editor.open_path(private.to_str().unwrap()).unwrap();
        assert_ne!(editor.active_id(), blank_id);
        assert_eq!(editor.tab_count(), 1);
        assert!(grant.call("model_read", &json!({"model_id":format!("model-{blank_id}")}), &mut editor, false).is_err());
        assert!(grant.call("model_read", &json!({"model_id":format!("model-{}",editor.active_id())}), &mut editor, false).is_err());
        assert_eq!(grant.call("model_list", &json!({}), &mut editor, false).unwrap()["models"], json!([]));
        assert_eq!(std::fs::read_to_string(private).unwrap(), "private file");
        let mut grant = ModelGrant::new(&editor);
        let before = editor.capture_source();
        let id = format!("model-{}", editor.active_id());
        let current = grant.call("model_read", &json!({"model_id":id}), &mut editor, false).unwrap();
        grant.call("model_update", &json!({"model_id":id,"revision":current["revision"],"source":"private file"}), &mut editor, false).unwrap();
        assert!(!editor.matches_run(&before));
        assert!(editor.capture_source().is_agent_origin());
        assert!(!editor.dirty());
        assert!(grant.call("model_run", &json!({}), &mut editor, false).is_err());
        assert!(grant.call("model_validate", &json!({}), &mut editor, false).is_err());
        grant.revoke();
        assert!(grant.catalogue().is_err());
        for tool in ["model_list","model_create","model_read","model_update","model_validate","api_index","api_lookup"] {
            assert!(grant.call(tool, &json!({}), &mut editor, false).is_err());
        }
    }

    #[test]
    fn argument_limits_and_blocked_writes_do_not_mutate() {
        let mut editor = Editor::default();
        let mut grant = ModelGrant::new(&editor);
        let before = editor.capture_source();
        for bad in ["model-0","model-01","1","model--1","model-18446744073709551616"] {
            assert!(grant.call("model_read", &json!({"model_id":bad}), &mut editor, false).is_err());
        }
        for args in [
            json!({"name":"bad\nname","source":"x","request_id":"a"}),
            json!({"name":"x","source":"x","request_id":"../a"}),
            json!({"name":"x","source":"x\0y","request_id":"a"}),
            json!({"name":"x","source":"x","request_id":"a","path":"private.py"}),
            json!({"name":"x","source":"x".repeat(MAX_MODEL_JSON),"request_id":"a"}),
        ] {
            assert!(grant.call("model_create", &args, &mut editor, false).is_err());
        }
        assert!(grant.call("model_create", &json!({"name":"x","source":"x","request_id":"a"}), &mut editor, true).is_err());
        assert!(editor.matches_run(&before));
        assert_eq!(editor.tab_count(), 1);
        for n in 0..MAX_CREATED {
            create(&mut grant, &mut editor, &format!("request-{n}"), "model = 1");
        }
        assert_eq!(editor.tab_count(), MAX_CREATED + 1);
        assert!(grant.call("model_create", &json!({"name":"x","source":"x","request_id":"over-limit"}), &mut editor, false).is_err());
        assert!(editor.matches_run(&before));
    }

    #[test]
    fn former_model_validate_polls_exact_source_and_never_grants_run(){
        use cbpf_remote_model_execution::ModelValidation;
        use std::{sync::{Arc,atomic::{AtomicUsize,Ordering}},time::{Duration,Instant}};
        let mut editor=Editor::default();
        editor.set_text("private".into());
        let private=editor.active_id();
        editor.new_buffer().unwrap();
        let mut grant=ModelGrant::new(&editor);
        let created=create(&mut grant,&mut editor,"validation","bad model");
        let id=created["model_id"].as_str().unwrap();
        let args=json!({"model_id":id,"revision":created["revision"]});
        assert_eq!(grant.call("model_validate",&args,&mut editor,false).unwrap()["status"],"unavailable");
        let calls=Arc::new(AtomicUsize::new(0));
        let worker_calls=calls.clone();
        let mut service=ValidationService::spawn(move|source|{
            worker_calls.fetch_add(1,Ordering::SeqCst);
            if source=="bad model"{ModelValidation::Invalid("invalid model marker".into())}
            else if source=="fixed model"{ModelValidation::Valid}
            else{ModelValidation::Unavailable("unexpected source".into())}
        }).unwrap();
        let denied=json!({"model_id":format!("model-{private}"),"revision":1});
        assert!(grant.call_with_validation("model_validate",&denied,&mut editor,false,Some(&mut service)).is_err());
        assert!(grant.call_with_validation("model_validate",&args,&mut editor,true,Some(&mut service)).is_err());
        let deadline=Instant::now()+Duration::from_secs(2);
        let invalid=loop{
            let reply=grant.call_with_validation("model_validate",&args,&mut editor,false,Some(&mut service)).unwrap();
            if reply["status"]=="invalid"{break reply;}
            assert!(matches!(reply["status"].as_str(),Some("pending"|"checking")));
            assert!(Instant::now()<deadline);std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(invalid["diagnostics"][0]["message"],"invalid model marker");
        assert_eq!(invalid["cad_executed"],false);
        assert_eq!(calls.load(Ordering::SeqCst),1);
        let updated=grant.call("model_update",&json!({"model_id":id,"revision":created["revision"],"source":"fixed model"}),&mut editor,false).unwrap();
        assert!(grant.call_with_validation("model_validate",&args,&mut editor,false,Some(&mut service)).is_err());
        let args=json!({"model_id":id,"revision":updated["revision"]});
        let deadline=Instant::now()+Duration::from_secs(2);
        loop{
            let reply=grant.call_with_validation("model_validate",&args,&mut editor,false,Some(&mut service)).unwrap();
            if reply["status"]=="valid"{assert_eq!(reply["cad_executed"],false);break;}
            assert!(matches!(reply["status"].as_str(),Some("pending"|"checking")));
            assert!(Instant::now()<deadline);std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(calls.load(Ordering::SeqCst),2);
        assert!(grant.call("model_run",&json!({}),&mut editor,false).is_err());
        grant.revoke();
        assert!(grant.call_with_validation("model_validate",&args,&mut editor,false,Some(&mut service)).is_err());
    }

    #[test]
    fn reference_tools_use_the_same_verified_catalog() {
        let mut editor = Editor::default();
        let mut grant = ModelGrant::new(&editor);
        let args = json!({"name":"Box"});
        match Catalog::load() {
            Ok(catalog) => {
                let expected = authoring::call(catalog,"api_lookup",&args).unwrap();
                assert_eq!(grant.call("api_lookup",&args,&mut editor,false).unwrap(),expected);
            }
            Err(_) => assert!(grant.call("api_lookup",&args,&mut editor,false).is_err()),
        }
    }
}
