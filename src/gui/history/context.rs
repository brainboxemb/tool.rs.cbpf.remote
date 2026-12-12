//! Explicit Assistant projection of one retained action. Local identities
//! remain in the workbench; the payload contains observations, not live CAD.
use super::{Editor, History, Kind, Record, RunSource, State};
use serde_json::{Value, json};
use std::rc::Rc;

pub(in crate::gui) struct RunContext {
    id: u64,
    source: Rc<RunSource>,
    value: Value,
}

impl RunContext {
    pub(in crate::gui) fn id(&self) -> u64 { self.id }
    pub(in crate::gui) fn value(&self) -> &Value { &self.value }

    pub(in crate::gui) fn matches(&self, history: &History, editor: &Editor) -> bool {
        editor.matches_run(&self.source) && history.records(self.source.tab_id()).any(|record|
            record.id == self.id && Rc::ptr_eq(&record.source, &self.source)
                && !matches!(&record.state, State::Pending))
    }
}

impl History {
    pub(in crate::gui) fn capture_assistant_result(&self, editor: &Editor, id: u64) -> Result<RunContext, String> {
        let record = self.selected(editor.active_id()).filter(|record| record.id == id)
            .ok_or("Select a retained result for the active source tab")?;
        if !editor.matches_run(&record.source) {
            return Err("The selected result belongs to an older source revision. Run the current source or select a current result.".into());
        }
        let value = projection(record)?;
        if value.to_string().len() > crate::assistant::MAX_PROMPT {
            return Err("Selected Run result exceeds the 16 KiB Assistant text limit.".into());
        }
        Ok(RunContext { id, source: record.source.clone(), value })
    }
}

/// A missing or malformed measurement remains unavailable. Do not copy
/// arbitrary nested native fields, IDs, trace or local source paths.
fn coordinates(value: &Value) -> Option<Vec<f64>> {
    let values = value.as_array()?;
    if values.len() != 3 { return None; }
    values.iter().map(|value| value.as_f64().filter(|v| v.is_finite())).collect()
}

fn geometry(value: &Value) -> Value {
    let Some(bodies) = value["bodies"].as_array() else { return json!({"available":false}); };
    if value["body_count"].as_u64() != Some(bodies.len() as u64) {
        return json!({"available":false});
    }
    let bodies: Vec<_> = bodies.iter().map(|body| {
        let min = coordinates(&body["bbox"]["min"]);
        let max = coordinates(&body["bbox"]["max"]);
        let bounds = match (min, max) {
            (Some(min), Some(max)) => json!({"min":min,"max":max}),
            _ => Value::Null,
        };
        json!({"name":body["name"].as_str(),"closed":body["closed"].as_bool(),
            "volume_mm3":body["volume_mm3"].as_f64().filter(|v|v.is_finite()),"bbox":bounds})
    }).collect();
    json!({"available":true,"body_count":bodies.len(),"bodies":bodies})
}

fn projection(record: &Record) -> Result<Value, String> {
    let kind = match record.kind { Kind::Run => "Run", Kind::Apply => "Apply" };
    let mut value = match &record.state {
        State::Pending => return Err("The selected Run result is still pending".into()),
        State::Failed(error) => json!({"kind":kind,"outcome":"failed_outcome_uncertain",
            "geometry":{"available":false},"parameters":{"available":false},"diagnostic":error}),
        State::Succeeded(result) => {
            let parameters = match &result.parameters {
                Ok(snapshot) => {
                    let rows: Vec<_> = snapshot.rows.iter().map(|row|
                        json!({"name":row.name,"expression":row.expression,"value":row.value,"unit":row.unit})).collect();
                    json!({"available":true,"rows":rows})
                }
                Err(_) => json!({"available":false}),
            };
            json!({"kind":kind,"outcome":"succeeded","geometry":geometry(&result.measurement),
                "parameters":parameters,"diagnostic":result.execution.diagnostic})
        }
    };
    if record.kind == Kind::Apply {
        value["requested_changes"] = json!(record.requested);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model_run::ModelResult, parameters};
    use std::{collections::BTreeMap, time::Duration};

    fn source(editor: &Editor) -> Rc<RunSource> { Rc::new(editor.capture_source()) }

    fn result() -> Rc<ModelResult> {
        let revision = json!({"document_id":"private-cad-id","revision":2});
        let table = json!({"count":1,"cycles":[],"parameters":[{
            "name":"width","expression":"10 mm","unit":"mm","display_value":10,
            "source":"user","error":null,"comment":"private comment","favorite":false,
            "uses":[],"used_by":[]
        }]});
        Rc::new(ModelResult {
            document_id:"private-cad-id".into(),
            execution:cbpf_remote_model_execution::RunResult { value:json!({"backend":"solidcraft","private":"metadata"}),
                diagnostic:"Observed café".into(), elapsed:Duration::ZERO },
            measurement:json!({"body_count":1,"private":"native metadata","bodies":[{
                "name":"Box","closed":true,"volume_mm3":6,"bbox":{"min":[-0.5,-1,-1.5],"max":[0.5,1,1.5],
                    "private":"bounds metadata"},"kernel":{"private":"kernel metadata"}
            }]}),
            parameters:parameters::Snapshot::from_observation("private-cad-id",&revision,table,&revision),
            applied_parameters:Some(json!({"source_document":"private-source-document","changes":{"width":10}})),
            native_calls:1,native_duration:Duration::ZERO,elapsed:Duration::ZERO,
        })
    }

    #[test]
    fn exact_selected_result_projects_only_documented_observations() {
        let mut editor = Editor::default();
        editor.set_text("model = Box(1,2,3)".into());
        let mut history = History::default();
        history.start(7, source(&editor), Kind::Apply, BTreeMap::from([("width".into(),10.0)]));
        history.succeed(7,result());
        let context=history.capture_assistant_result(&editor,7).unwrap();
        assert_eq!(context.id(),7);
        assert!(context.matches(&history,&editor));
        assert_eq!(context.value(),&json!({"kind":"Apply","outcome":"succeeded",
            "geometry":{"available":true,"body_count":1,"bodies":[{
                "name":"Box","closed":true,"volume_mm3":6.0,"bbox":{"min":[-0.5,-1.0,-1.5],"max":[0.5,1.0,1.5]}
            }]},
            "parameters":{"available":true,"rows":[{"name":"width","expression":"10 mm","value":"10","unit":"mm"}]},
            "diagnostic":"Observed café","requested_changes":{"width":10.0}
        }));
        let serialized=context.value().to_string();
        assert!(!serialized.contains("private"));
        assert!(!serialized.contains("document_id"));
        assert!(!serialized.contains("source"));
        assert!(!serialized.contains("action_id"));
    }

    #[test]
    fn pending_failure_and_unavailable_observations_are_distinct() {
        let editor=Editor::default();
        let mut history=History::default();
        history.start(1,source(&editor),Kind::Run,BTreeMap::new());
        assert!(history.capture_assistant_result(&editor,1).is_err());
        history.fail(1,"Outcome uncertain: café");
        let context=history.capture_assistant_result(&editor,1).unwrap();
        assert_eq!(context.value(),&json!({"kind":"Run","outcome":"failed_outcome_uncertain",
            "geometry":{"available":false},"parameters":{"available":false},"diagnostic":"Outcome uncertain: café"}));
        let mut unavailable=result();
        let mutable=Rc::get_mut(&mut unavailable).unwrap();
        mutable.parameters=Err("not observed".into());
        mutable.measurement=json!({"body_count":2,"bodies":[]});
        history.start(2,source(&editor),Kind::Run,BTreeMap::new());
        history.succeed(2,unavailable);
        let value=history.capture_assistant_result(&editor,2).unwrap();
        assert_eq!(value.value()["outcome"],"succeeded");
        assert_eq!(value.value()["geometry"],json!({"available":false}));
        assert_eq!(value.value()["parameters"],json!({"available":false}));
    }

    #[test]
    fn exact_source_selection_and_retention_are_required() {
        let mut editor=Editor::default();
        editor.set_text("original".into());
        let tab=editor.active_id();
        let mut history=History::default();
        let captured=source(&editor);
        history.start(1,captured.clone(),Kind::Run,BTreeMap::new());
        history.fail(1,"failed");
        let selected=history.capture_assistant_result(&editor,1).unwrap();
        editor.set_text("changed".into());
        assert!(!selected.matches(&history,&editor));
        assert!(history.capture_assistant_result(&editor,1).is_err());
        editor.set_text("original".into());
        assert!(!selected.matches(&history,&editor));
        assert!(history.capture_assistant_result(&editor,1).is_err());
        let captured=source(&editor);
        history.start(2,captured.clone(),Kind::Run,BTreeMap::new());
        history.fail(2,"failed");
        let selected=history.capture_assistant_result(&editor,2).unwrap();
        assert!(selected.matches(&history,&editor));
        editor.new_buffer().unwrap();
        assert!(!selected.matches(&history,&editor));
        assert!(history.capture_assistant_result(&editor,2).is_err());
        editor.select(tab).unwrap();
        assert!(selected.matches(&history,&editor));
        for id in 3..=18 { history.start(id,captured.clone(),Kind::Run,BTreeMap::new()); history.fail(id,"failed"); }
        assert!(!selected.matches(&history,&editor));
        assert!(history.capture_assistant_result(&editor,2).is_err());
        let latest=history.capture_assistant_result(&editor,18).unwrap();
        editor.close_tab(tab,true).unwrap();
        assert!(!latest.matches(&history,&editor));
    }

    #[test]
    fn oversized_diagnostic_is_refused_without_truncating_the_record() {
        let editor=Editor::default();
        let mut history=History::default();
        history.start(1,source(&editor),Kind::Run,BTreeMap::new());
        let error="é".repeat(crate::assistant::MAX_PROMPT);
        history.fail(1,&error);
        assert!(history.capture_assistant_result(&editor,1).is_err());
        let record=history.selected(editor.active_id()).unwrap();
        assert!(matches!(&record.state,State::Failed(text) if text==&error));
    }
}
