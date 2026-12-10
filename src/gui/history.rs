//! Session-local source run history. The GUI shares immutable execution results;
//! browsing never issues a command or changes the live parameter binding.

#[cfg(any(target_os="linux",windows))]
mod context;
#[cfg(any(target_os="linux",windows))]
pub(super) use context::RunContext;

use super::editor::{Editor, RunSource};
use crate::model_run::ModelResult;
use cbpf_remote_control::TraceSnapshot;
use eframe::egui;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LIMIT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind { Run, Apply }

enum State {
    Pending,
    Succeeded(Rc<ModelResult>),
    Failed(String),
}

pub(super) struct Record {
    pub(super) id: u64,
    pub(super) source: Rc<RunSource>,
    pub(super) kind: Kind,
    requested: BTreeMap<String, f64>,
    submitted: SystemTime,
    started: Instant,
    elapsed: Option<Duration>,
    state: State,
}

impl Record {
    pub(super) fn result(&self) -> Option<&ModelResult> {
        match &self.state { State::Succeeded(result) => Some(result), _ => None }
    }

    fn label(&self, editor: &Editor) -> String {
        let kind = match self.kind { Kind::Run => "Run", Kind::Apply => "Apply" };
        let state = match &self.state {
            State::Pending => "Pending",
            State::Succeeded(result) if result.parameters.is_err() => "Model created; parameters unavailable",
            State::Succeeded(_) => "Succeeded",
            State::Failed(_) => "Failed / outcome may be uncertain",
        };
        format!("{kind} #{} · {state} · {}", self.id,
            if editor.matches_run(&self.source) { "current source" } else { "older source" })
    }
}

#[derive(Default)]
pub(super) struct History {
    records: VecDeque<Record>,
    preferred: Option<u64>,
    omitted: usize,
}

impl History {
    pub(super) fn start(&mut self, id: u64, source: Rc<RunSource>, kind: Kind,
                        requested: BTreeMap<String, f64>) {
        if self.records.len() == LIMIT {
            self.records.pop_front();
            self.omitted = self.omitted.saturating_add(1);
        }
        self.records.push_back(Record { id, source, kind, requested, submitted: SystemTime::now(),
            started: Instant::now(), elapsed: None, state: State::Pending });
        self.preferred = Some(id);
    }

    fn finish(&mut self, id: u64, state: State) {
        if let Some(record) = self.records.iter_mut().find(|r| r.id == id && matches!(r.state, State::Pending)) {
            record.elapsed = Some(record.started.elapsed());
            record.state = state;
        }
    }

    pub(super) fn succeed(&mut self, id: u64, result: Rc<ModelResult>) {
        self.finish(id, State::Succeeded(result));
    }

    pub(super) fn fail(&mut self, id: u64, error: &str) {
        self.finish(id, State::Failed(error.to_owned()));
    }

    pub(super) fn records(&self, tab: u64) -> impl Iterator<Item = &Record> {
        self.records.iter().rev().filter(move |r| r.source.tab_id() == tab)
    }

    pub(super) fn select(&mut self, tab: u64, preferred: Option<u64>) -> Option<u64> {
        let selected = preferred.filter(|id| self.records(tab).any(|r| r.id == *id))
            .or_else(|| self.records(tab).next().map(|r| r.id));
        self.preferred = selected;
        selected
    }

    pub(super) fn selected(&self, tab: u64) -> Option<&Record> {
        self.records(tab).find(|r| Some(r.id) == self.preferred)
            .or_else(|| self.records(tab).next())
    }

    pub(super) fn draw(&mut self, ui: &mut egui::Ui, editor: &Editor, trace: &TraceSnapshot, assistant_ready:bool) -> (Option<u64>,Option<u64>) {
        let tab = editor.active_id();
        ui.label("Retained results only — not the live SolidCraft document.");
        if self.omitted > 0 { ui.label(format!("{} older session runs omitted", self.omitted)); }
        let mut selected = self.select(tab, self.preferred);
        let Some(initial) = self.selected(tab) else {
            ui.label("No retained source runs for this document.");
            return (None,None);
        };
        egui::ComboBox::from_id_salt(("run-history", tab))
            .selected_text(initial.label(editor))
            .show_ui(ui, |ui| {
                for record in self.records(tab) {
                    ui.selectable_value(&mut selected, Some(record.id), record.label(editor));
                }
            });
        self.select(tab, selected);
        let Some(record)=self.selected(tab) else{return (None,None);};
        let mut attach=None;
        #[cfg(any(target_os="linux",windows))]
        if ui.add_enabled(assistant_ready&&editor.matches_run(&record.source)&&!matches!(&record.state,State::Pending),
            egui::Button::new("Add result to Assistant")).on_hover_text("Include this retained observation in the next explicit Assistant prompt.").clicked(){
            attach=Some(record.id);
        }
        ui.label(editor.run_description(&record.source));
        if let Ok(timestamp) = record.submitted.duration_since(UNIX_EPOCH) {
            ui.label(format!("Submitted {:.1} s ago (Unix time {} s)",
                record.submitted.elapsed().unwrap_or_default().as_secs_f64(), timestamp.as_secs()));
        }
        if let Some(elapsed) = record.elapsed {
            ui.label(format!("Completion observed after {:.0} ms", elapsed.as_secs_f64()*1000.0));
        }
        if !record.requested.is_empty() {
            ui.label(format!("Requested changes: {:?}", record.requested));
        }
        match &record.state {
            State::Pending => { ui.label("Result pending; geometry and parameters unavailable."); }
            State::Failed(error) => {
                ui.colored_label(ui.visuals().error_fg_color, error);
                ui.label("Geometry and parameters unavailable. Requested changes are not confirmed.");
            }
            State::Succeeded(result) => {
                ui.label(format!("CAD document: {} · worker {:.0} ms", result.document_id,
                    result.elapsed.as_secs_f64()*1000.0));
                if let Some(changes) = &result.applied_parameters {
                    ui.label(format!("Confirmed changes: {}", changes["changes"]));
                }
                ui.strong("Measured geometry");
                if let Some(bodies) = result.measurement["bodies"].as_array() {
                    ui.label(format!("{} bodies", bodies.len()));
                    for body in bodies {
                        let volume = body["volume_mm3"].as_f64().map(|v| format!("{v:.3} mm³"))
                            .unwrap_or_else(|| "Volume unavailable".into());
                        ui.label(format!("{} · {volume} · {}", body["name"].as_str().unwrap_or("Body"),
                            match body["closed"].as_bool() { Some(true) => "closed", Some(false) => "open", None => "closure unknown" }));
                        ui.label(format!("Bounds (mm): {} → {}", body["bbox"]["min"], body["bbox"]["max"]));
                    }
                } else { ui.label("Geometry unavailable"); }
                ui.strong("Confirmed parameters");
                match &result.parameters {
                    Ok(snapshot) => {
                        ui.label(format!("Revision {}", snapshot.revision));
                        egui::Grid::new(("history-parameters", record.id)).striped(true).show(ui, |ui| {
                            for label in ["Name", "Expression", "Value", "Unit", "Comment", "Used by"] { ui.strong(label); }
                            ui.end_row();
                            for row in &snapshot.rows {
                                for value in [&row.name, &row.expression, &row.value, &row.unit, &row.comment, &row.used_by] {
                                    ui.label(value);
                                }
                                ui.end_row();
                            }
                        });
                        if snapshot.rows.is_empty() { ui.label("No observed parameters."); }
                    }
                    Err(error) => { ui.label(format!("Parameter observation unavailable: {error}")); }
                }
                ui.strong("Run diagnostic");
                if result.execution.diagnostic.is_empty() { ui.label("No diagnostic recorded."); }
                else { ui.add(egui::Label::new(&result.execution.diagnostic).selectable(true)); }
            }
        }
        ui.separator();
        ui.strong("Retained communication");
        if trace.omitted > 0 { ui.label("Earlier exchanges omitted from the shared trace."); }
        let mut found = false;
        for row in trace.rows.iter().filter(|row| row.action_id == record.id) {
            found = true;
            ui.label(format!("#{} · {} · {} · {:.3} ms", row.request_id, row.operation,
                row.status.label(), row.elapsed.as_secs_f64()*1000.0));
        }
        if !found { ui.label("No exchanges retained for this action (not sent, pending, cleared or omitted)."); }
        (Some(record.id),attach)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn source(editor: &Editor) -> Rc<RunSource> { Rc::new(editor.capture_run().unwrap().1) }

    fn result() -> Rc<ModelResult> {
        Rc::new(ModelResult {
            document_id: "cad-1".into(),
            execution: cbpf_remote_model_execution::RunResult { value: json!({}), diagnostic: String::new(), elapsed: Duration::ZERO },
            measurement: json!({"body_count":1}), parameters: Err("read failed".into()),
            applied_parameters: None, native_calls: 1, native_duration: Duration::ZERO, elapsed: Duration::ZERO,
        })
    }

    #[test]
    fn exact_action_and_source_identity() {
        let mut editor = Editor::default();
        editor.set_text("model = Box(1,2,3)".into());
        let captured = source(&editor);
        let mut history = History::default();
        history.start(2, captured.clone(), Kind::Run, BTreeMap::new());
        history.fail(99, "not this action");
        assert!(matches!(history.selected(editor.active_id()).unwrap().state, State::Pending));
        let result = result();
        history.succeed(2, result.clone());
        history.fail(2, "late failure must not overwrite");
        assert!(std::ptr::eq(history.selected(editor.active_id()).unwrap().result().unwrap(), result.as_ref()));
        editor.set_text("changed".into());
        assert!(!editor.matches_run(&captured));
        editor.set_text("model = Box(1,2,3)".into());
        assert!(!editor.matches_run(&captured));
        assert!(std::ptr::eq(history.selected(editor.active_id()).unwrap().result().unwrap(), result.as_ref()));
        let first = editor.active_id();
        editor.new_buffer().unwrap();
        assert!(history.select(editor.active_id(), Some(2)).is_none());
        assert_eq!(history.select(first, None), Some(2));
        history.start(3, captured, Kind::Apply, BTreeMap::from([("width".into(), 90.0)]));
        history.fail(3, "uncertain outcome");
        let record = history.selected(first).unwrap();
        assert!(matches!(&record.state, State::Failed(error) if error == "uncertain outcome"));
        assert_eq!(record.requested["width"], 90.0);
        assert!(record.result().is_none());
        assert_eq!(history.select(first, Some(2)), Some(2));
    }

    #[test]
    fn bounded_newest_first_and_selection_fallback() {
        let mut editor = Editor::default();
        editor.set_text("model = Box(1,2,3)".into());
        let captured = source(&editor);
        let mut history = History::default();
        for id in 1..=20 { history.start(id, captured.clone(), Kind::Run, BTreeMap::new()); history.fail(id, "failed"); }
        let tab = editor.active_id();
        assert_eq!(history.records(tab).map(|r| r.id).collect::<Vec<_>>(), (5..=20).rev().collect::<Vec<_>>());
        assert_eq!(history.omitted, 4);
        assert_eq!(history.select(tab, Some(1)), Some(20));
        assert_eq!(history.select(tab, Some(5)), Some(5));
        assert_eq!(history.select(tab+1, Some(5)), None);
    }
}
