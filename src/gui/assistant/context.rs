//! Explicit, bounded, read-only context for one Assistant prompt.
//! The editor identity stays local; only selected data enters the prompt.
use super::super::{editor::{Editor, RunSource},history::{History,RunContext}};
use crate::assistant::{MAX_PROMPT, MAX_REQUEST};
use crate::reference::{Catalog, Entry};
use serde_json::{Value, json};

pub(super) const PREFIX: &str = "CBPF context (JSON):\n";

struct Source {
    capture: RunSource,
    title: String,
    dirty: bool,
}

#[derive(Default)]
pub(super) struct Draft {
    source: Option<Source>,
    entries: Vec<String>,
    run: Option<RunContext>,
}

impl Draft {
    pub(super) fn has_context(&self) -> bool {
        self.source.is_some() || !self.entries.is_empty() || self.run.is_some()
    }

    pub(super) fn source_info(&self) -> Option<(&str, bool)> {
        self.source.as_ref().map(|s| (s.title.as_str(), s.dirty))
    }

    pub(super) fn entries(&self) -> &[String] { &self.entries }

    pub(super) fn run_info(&self) -> Option<(u64,&'static str)> {
        self.run.as_ref().map(|run|(run.id(),if run.value()["kind"]=="Apply"{"Apply"}else{"Run"}))
    }
    pub(super) fn add_run_result(&mut self, run:RunContext, question:&str,
        frame_size:impl FnOnce(&str)->Option<usize>) -> Result<(),String> {
        let previous=self.run.replace(run);
        let checked=self.encode(question).and_then(|text|{
            let size=frame_size(&text).ok_or("Assistant is not ready")?;
            if size>MAX_REQUEST{
                return Err("Serialized request exceeds 32 KiB. Shorten the question or remove context.".into());
            }
            Ok(())
        });
        if let Err(error)=checked{self.run=previous;return Err(error);}
        Ok(())
    }
    pub(super) fn remove_run_result(&mut self){self.run=None;}

    pub(super) fn capture_source(&mut self, editor: &Editor) -> Result<(), String> {
        if !editor.is_model() { return Err("Select a Python model before including model source.".into()); }
        if editor.text().len() > MAX_PROMPT {
            return Err("Source exceeds the 16 KiB Assistant text limit.".into());
        }
        let (title, _, dirty) = editor.tab_details(editor.active_id()).ok_or("Source tab unavailable")?;
        let source = Source { capture: editor.capture_source(), title, dirty };
        let previous = self.source.replace(source);
        if let Err(error) = self.encode("") {
            self.source = previous;
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn remove_source(&mut self) { self.source = None; }

    /// Move the local identity only after the composed prompt was accepted.
    pub(super) fn take_source(&mut self) -> Option<RunSource> {
        self.source.take().map(|source| source.capture)
    }

    pub(super) fn add_reference(&mut self, id: &str) -> Result<(), String> {
        let catalog = Catalog::load()?;
        catalog.detail(id).ok_or("Unknown CBPF API entry")?;
        if self.entries.iter().any(|entry| entry == id) { return Ok(()); }
        self.entries.push(id.to_owned());
        if let Err(error) = self.encode("") {
            self.entries.pop();
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn remove_reference(&mut self, index: usize) {
        if index < self.entries.len() { self.entries.remove(index); }
    }

    pub(super) fn compose(&self, question: &str, editor: &Editor, history:&History) -> Result<String, String> {
        if self.source.as_ref().is_some_and(|s| !editor.matches_run(&s.capture)) {
            return Err("Captured source no longer matches the active tab. Recapture or remove it.".into());
        }
        if self.run.as_ref().is_some_and(|run|!run.matches(history,editor)){
            return Err("Selected Run result no longer matches the active source or retained history. Remove or select another result.".into());
        }
        self.encode(question)
    }

    fn encode(&self, question: &str) -> Result<String, String> {
        if question.len() > MAX_PROMPT { return Err("Question exceeds the 16 KiB text limit.".into()); }
        if !self.has_context() { return Ok(question.to_owned()); }
        let mut payload = json!({"question": question});
        if let Some(source) = &self.source {
            payload["source"] = json!(source.capture.text());
        }
        if !self.entries.is_empty() {
            let catalog = Catalog::load()?;
            let entries = self.entries.iter().map(|id| {
                catalog.detail(id).map(documented_entry).ok_or("Selected CBPF API entry unavailable")
            }).collect::<Result<Vec<_>, _>>()?;
            payload["cbpf_reference"] = json!({"revision": catalog.revision, "entries": entries});
        }
        if let Some(run)=&self.run{payload["run_result"]=run.value().clone();}
        let text = format!("{PREFIX}{payload}");
        if text.len() > MAX_PROMPT {
            return Err("Selected context and question exceed the 16 KiB text limit. Remove context or shorten the question.".into());
        }
        Ok(text)
    }
}

/// Derive the public documentation from the same verified entry as the API browser.
/// Do not include implementation or verification metadata.
fn documented_entry(entry: &Entry) -> Value {
    let mut result = json!({"id": entry.id, "name": entry.name, "syntax": entry.syntax, "summary": entry.summary});
    let fields = if entry.geometry {
        &["description", "fields", "members", "values"][..]
    } else {
        &["description", "parameters", "returns", "return_description"][..]
    };
    for key in fields {
        if let Some(value) = entry.detail.get(*key) { result[*key] = value.clone(); }
    }
    for key in ["usage", "examples"] {
        if let Some(rows) = entry.detail.get(key).and_then(Value::as_array) {
            result[key] = Value::Array(rows.iter().map(|row| {
                let mut public = json!({});
                for field in ["name", "description", "code"] {
                    if let Some(value) = row.get(field) { public[field] = value.clone(); }
                }
                public
            }).collect());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(text: &str) -> Value {
        serde_json::from_str(text.strip_prefix(PREFIX).unwrap()).unwrap()
    }

    #[test]
    fn chat_only_does_not_share_editor_text() {
        let mut editor = Editor::default();
        editor.set_text("private source".into());
        assert_eq!(Draft::default().compose("  chat\n", &editor, &History::default()).unwrap(), "  chat\n");
    }

    #[test]
    fn source_snapshot_is_exact_and_bound_to_active_tab() {
        let mut editor = Editor::default();
        let original = editor.active_id();
        let source = "model = Box(\n# \"é\" `\n";
        editor.set_text(source.into());
        let mut draft = Draft::default();
        draft.capture_source(&editor).unwrap();
        assert_eq!(payload(&draft.compose("question", &editor, &History::default()).unwrap()),
            json!({"question":"question","source":source}));
        assert_eq!(draft.source_info(), Some(("Untitled 1", true)));
        editor.new_buffer().unwrap();
        assert!(draft.compose("question", &editor, &History::default()).is_err());
        editor.select(original).unwrap();
        assert!(draft.compose("question", &editor, &History::default()).is_ok());
        editor.set_text("changed".into());
        assert!(draft.compose("question", &editor, &History::default()).is_err());
        editor.set_text(source.into());
        assert!(draft.compose("question", &editor, &History::default()).is_err());
        draft.capture_source(&editor).unwrap();
        assert!(draft.compose("question", &editor, &History::default()).is_ok());
        editor.close_tab(original, true).unwrap();
        assert!(draft.compose("question", &editor, &History::default()).is_err());
        draft.remove_source();
        assert_eq!(draft.compose("question", &editor, &History::default()).unwrap(), "question");
    }

    #[test]
    fn saving_under_a_new_path_invalidates_capture() {
        let mut editor = Editor::default();
        editor.set_text("model = Box(1, 2, 3)".into());
        let mut draft = Draft::default();
        draft.capture_source(&editor).unwrap();
        let temp = tempfile::tempdir().unwrap();
        editor.save_path(temp.path().join("model.py").to_str().unwrap()).unwrap();
        assert!(draft.compose("question", &editor, &History::default()).is_err());
        draft.capture_source(&editor).unwrap();
        assert!(draft.compose("question", &editor, &History::default()).is_ok());
    }

    #[test]
    fn oversized_context_is_not_truncated_or_retained() {
        let mut editor = Editor::default();
        editor.set_text("original".into());
        let mut draft = Draft::default();
        draft.capture_source(&editor).unwrap();
        editor.set_text("x".repeat(MAX_PROMPT));
        assert!(draft.capture_source(&editor).is_err());
        editor.set_text("original".into());
        assert_eq!(payload(&draft.encode("ok").unwrap())["source"], "original");
        assert!(draft.compose("ok", &editor, &History::default()).is_err());
        draft.capture_source(&editor).unwrap();
        assert!(draft.compose(&"x".repeat(MAX_PROMPT), &editor, &History::default()).is_err());
        assert_eq!(payload(&draft.compose("ok", &editor, &History::default()).unwrap())["source"], "original");
    }

    #[test]
    fn run_result_is_explicit_and_stale_selection_is_refused() {
        use super::super::super::history::Kind;
        use std::{collections::BTreeMap,rc::Rc};
        let mut editor=Editor::default();
        editor.set_text("private source".into());
        let mut history=History::default();
        history.start(1,Rc::new(editor.capture_source()),Kind::Run,BTreeMap::new());
        history.fail(1,"Failure: café");
        let mut draft=Draft::default();
        assert_eq!(draft.compose("question",&editor,&history).unwrap(),"question");
        draft.add_run_result(history.capture_assistant_result(&editor,1).unwrap(),"question",test_frame_size).unwrap();
        let data=payload(&draft.compose("question",&editor,&history).unwrap());
        assert_eq!(data,json!({"question":"question","run_result":{
            "kind":"Run","outcome":"failed_outcome_uncertain","geometry":{"available":false},
            "parameters":{"available":false},"diagnostic":"Failure: café"}}));
        assert_eq!(draft.run_info(),Some((1,"Run")));
        editor.set_text("changed".into());
        assert!(draft.compose("question",&editor,&history).is_err());
        editor.set_text("private source".into());
        assert!(draft.compose("question",&editor,&history).is_err());
        assert_eq!(draft.run_info(),Some((1,"Run")));
        draft.capture_source(&editor).unwrap();
        assert!(draft.compose("question",&editor,&history).is_err());
        history.start(2,Rc::new(editor.capture_source()),Kind::Run,BTreeMap::new());
        history.fail(2,"Failure: café");
        draft.add_run_result(history.capture_assistant_result(&editor,2).unwrap(),"question",test_frame_size).unwrap();
        let data=payload(&draft.compose("question",&editor,&history).unwrap());
        assert_eq!(data["source"],"private source");
        assert_eq!(data["run_result"]["diagnostic"],"Failure: café");
        history.start(3,Rc::new(editor.capture_source()),Kind::Run,BTreeMap::new());
        history.fail(3,&"x".repeat(MAX_PROMPT-512));
        let next=history.capture_assistant_result(&editor,3).unwrap();
        assert!(draft.add_run_result(next,&"question".repeat(100),test_frame_size).is_err());
        assert_eq!(draft.run_info(),Some((2,"Run")));
        draft.remove_run_result();
        assert_eq!(payload(&draft.compose("question",&editor,&history).unwrap()),
            json!({"question":"question","source":"private source"}));
    }

    // Independent serialization of the documented ACP request shape with
    // a permitted long session identifier (not exposed to the workbench).
    fn test_frame_size(text:&str)->Option<usize>{
        Some(json!({"jsonrpc":"2.0","id":9,"method":"session/prompt","params":{
            "sessionId":"s".repeat(128),"prompt":[{"type":"text","text":text}]
        }}).to_string().len())
    }

    #[test]
    fn result_replacement_checks_exact_serialized_request_bound(){
        use super::super::super::history::Kind;
        use std::{collections::BTreeMap,rc::Rc};
        let editor=Editor::default();
        let mut history=History::default();
        let mut draft=Draft::default();
        let capture=Rc::new(editor.capture_source());
        history.start(1,capture.clone(),Kind::Run,BTreeMap::new());
        history.fail(1,"small diagnostic");
        draft.add_run_result(history.capture_assistant_result(&editor,1).unwrap(),"x",test_frame_size).unwrap();
        let original=draft.compose("x",&editor,&history).unwrap();

        // Each raw backslash becomes two bytes in the inner JSON and four in
        // the outer request. Derive the exact inclusive boundary, not a guess.
        let compose=|diagnostic:&str| format!("{PREFIX}{}",json!({"question":"x","run_result":{
            "kind":"Run","outcome":"failed_outcome_uncertain","geometry":{"available":false},
            "parameters":{"available":false},"diagnostic":diagnostic}}));
        let remaining=MAX_REQUEST-test_frame_size(&compose("")).unwrap();
        let exact="\\".repeat(remaining/4)+&"x".repeat(remaining%4);
        let boundary=compose(&exact);
        assert!(boundary.len()<MAX_PROMPT);
        assert_eq!(test_frame_size(&boundary),Some(MAX_REQUEST));
        let over=exact.clone()+"x";
        let over_text=compose(&over);
        assert!(over_text.len()<=MAX_PROMPT);
        assert_eq!(test_frame_size(&over_text),Some(MAX_REQUEST+1));

        history.start(2,capture.clone(),Kind::Run,BTreeMap::new());
        history.fail(2,&over);
        let candidate=history.capture_assistant_result(&editor,2).unwrap();
        assert!(draft.add_run_result(candidate,"x",test_frame_size)
            .is_err_and(|e|e.contains("Serialized request exceeds 32 KiB")));
        assert_eq!(draft.run_info(),Some((1,"Run")));
        assert_eq!(draft.compose("x",&editor,&history).unwrap(),original);

        history.start(3,capture.clone(),Kind::Run,BTreeMap::new());
        history.fail(3,&exact);
        draft.add_run_result(history.capture_assistant_result(&editor,3).unwrap(),"x",test_frame_size).unwrap();
        assert_eq!(draft.compose("x",&editor,&history).unwrap(),boundary);
        history.start(4,capture,Kind::Run,BTreeMap::new());
        history.fail(4,"replacement");
        assert!(draft.add_run_result(history.capture_assistant_result(&editor,4).unwrap(),"x",|_|None).is_err());
        assert_eq!(draft.run_info(),Some((3,"Run")));
        assert_eq!(draft.compose("x",&editor,&history).unwrap(),boundary);
    }

    #[test]
    fn documented_entry_omits_internal_metadata() {
        let entry = Entry { id:"example".into(), name:"Example".into(), syntax:"Example()".into(),
            summary:"summary".into(), categories:vec![], geometry:false,
            detail:json!({"description":"description","parameters":[],"examples":[{"code":"Example()","file":"internal.py","expected_file":"internal.json","expected":42}],
                "implementation":"internal","evidence":"internal"}) };
        assert_eq!(documented_entry(&entry), json!({"id":"example","name":"Example","syntax":"Example()",
            "summary":"summary","description":"description","parameters":[],"examples":[{"code":"Example()"}]}));
    }

    #[test]
    fn selected_reference_uses_only_verified_catalog() {
        let editor = Editor::default();
        let mut draft = Draft::default();
        if option_env!("CBPF_REFERENCE_REVISION").is_none() {
            assert!(draft.add_reference("primitives3d.box").is_err());
            assert!(!draft.has_context());
            return;
        }
        let catalog = Catalog::load().unwrap();
        draft.add_reference("primitives3d.box").unwrap();
        draft.add_reference("primitives3d.box").unwrap();
        assert!(draft.add_reference("unknown").is_err());
        let actual = payload(&draft.compose("box question", &editor, &History::default()).unwrap());
        assert_eq!(actual["cbpf_reference"]["revision"], catalog.revision);
        let entries = actual["cbpf_reference"]["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["id"], "primitives3d.box");
        assert_eq!(entries[0]["syntax"], catalog.detail("primitives3d.box").unwrap().syntax);
        assert!(actual.get("source").is_none());
        draft.remove_reference(0);
        assert_eq!(draft.compose("box question", &editor, &History::default()).unwrap(), "box question");
    }
}
