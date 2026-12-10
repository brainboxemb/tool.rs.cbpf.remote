//! Automated checks exercise the same View actions as ordinary users.

use super::{view::{View, WorkspaceDialog}, diagnostics::Tab, explorer::Action as ExplorerAction};
use std::path::PathBuf;
use crate::connection::{Client, Command, State};
use crate::model_run::{ModelInput, ModelSource};
use eframe::egui;
use serde_json::json;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const PASTE_TEXT: &str = "# External clipboard: café 🧰\nfrom cbpf import Box";
const COPY_TEXT: &str = "# Copied from Remote: é 🧰\nmodel = Box(1, 2, 3)";
#[cfg(any(target_os="linux",windows))]
const ASSISTANT_SOURCE: &str = "model = Box(\n# Unsaved \"é\" ```\n";
#[cfg(any(target_os="linux",windows))]
const ASSISTANT_ANSWER: &str = "Context received\n```python\nfrom cbpf import Box\nmodel = Box(1, 2, 3)\n```\n```py\nfrom cbpf import Box\nmodel = Box(4, 5, 6)\n```\n```sh\nnot a source proposal\n```\n```python\nunfinished";
#[cfg(any(target_os="linux",windows))]
const PROPOSAL_A: &str = "from cbpf import Box\nmodel = Box(1, 2, 3)\n";
#[cfg(any(target_os="linux",windows))]
const PROPOSAL_B: &str = "from cbpf import Box\nmodel = Box(4, 5, 6)\n";
const BOX_SIGNATURE: &str = "Box(length, width, height, *, anchor=Anchor.CENTER, name=None)";

fn select_all(view: &View, ctx: &egui::Context) -> bool {
    use egui::text::{CCursor, CCursorRange};
    let id = view.editor.widget_id();
    let Some(mut state) = egui::TextEdit::load_state(ctx, id) else { return false; };
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(view.editor.text().chars().count()))));
    state.store(ctx, id);
    true
}

pub enum Mode {
    Normal,
    ConnectionSmoke,
    ModelSmoke { input: ModelInput },
    ProjectSmoke { root: PathBuf },
    #[cfg(any(target_os="linux",windows))]
    AssistantSmoke { python:PathBuf, root:PathBuf, run_model:bool },
}

#[derive(Clone, Copy)]
enum Kind { Connection, Model, Project, #[cfg(any(target_os="linux",windows))] Assistant }

pub(super) struct Smoke {
    kind: Kind,
    phase: u8,
    started: Option<Instant>,
    completed: Rc<Cell<bool>>,
    external_clipboard: bool,
    last_frame: Option<u64>,
    project_root: Option<PathBuf>,
    parameter_model: bool,
    assistant_model: bool,
    assistant_python: Option<PathBuf>,
    feedback_trace: Option<(usize, usize, Option<u64>)>,
    feedback_preview: Option<String>,
    parameter_documents: Vec<serde_json::Value>,
    background_tab: u64,
    history_tab: u64,
    history_source: String,
    history_trace: Option<(usize, usize, Option<u64>)>,
    history_documents: Vec<serde_json::Value>,
    capture:super::smoke_capture::Capture,
}

impl Smoke {
    pub(super) fn prepare(
        mode: Mode, view: &mut View, completed: Rc<Cell<bool>>,
    ) -> Result<Option<Self>, String> {
        let background_tab = view.editor.active_id();
        let mut project_root = None;
        let mut parameter_model = false;
        let mut assistant_model = false;
        let mut assistant_python = None;
        let kind = match mode {
            Mode::Normal => return Ok(None),
            Mode::ConnectionSmoke => {
                view.manual_connection = true;
                view.port = "1".into();
                view.token_file = std::env::temp_dir().to_string_lossy().into_owned();
                Kind::Connection
            }
            Mode::ProjectSmoke { root } => {
                project_root = Some(root.canonicalize().map_err(|error| error.to_string())?);
                view.editor.set_text("# unsaved first tab".into());
                Kind::Project
            }
            #[cfg(any(target_os="linux",windows))]
            Mode::AssistantSmoke { python,root,run_model } => {
                assistant_model=run_model;
                let root=root.canonicalize().map_err(|error|error.to_string())?;
                assistant_python=Some(python.clone());
                view.assistant.configure_fixture(python,root.clone())?;
                view.editor.set_text("# Unshared background source".into());
                view.editor.open_path(&root.join("model.py").to_string_lossy())?;
                view.editor.set_text(ASSISTANT_SOURCE.into());
                project_root=Some(root);
                Kind::Assistant
            }
            Mode::ModelSmoke { input } => {
                // Use the ordinary automatic discovery path and bundled runtime.
                let ModelSource::File(path) = input.source else {
                    return Err("Model smoke requires the reference file".into());
                };
                // The first blank buffer is deliberately edited and never saved.
                // The second tab holds the actual model fixture.
                // Keep a separate dirty source tab while running the actual model.
                view.editor.set_text("# unsaved first tab".into());
                view.editor.open_path(&path.to_string_lossy())?;
                parameter_model = view.editor.text().contains("width_mm = 60");
                let edited = if parameter_model { view.editor.text().replacen("width_mm = 60", "width_mm = 80", 1) }
                    else { view.editor.text().replacen("Box(60,", "Box(45,", 1) };
                if edited == view.editor.text() { return Err("Unexpected model smoke fixture".into()); }
                view.editor.set_text(edited);
                Kind::Model
            }
        };
        Ok(Some(Self { kind, phase: 0, started: None, completed,
            external_clipboard: std::env::var_os("CBPF_CLIPBOARD_SMOKE_EXTERNAL").is_some(), last_frame: None, project_root, parameter_model, assistant_model, assistant_python,
            feedback_trace:None,feedback_preview:None, parameter_documents: Vec::new(), background_tab,
            history_tab: 0, history_source: String::new(), history_trace: None, history_documents: Vec::new(),capture:Default::default() }))
    }

    pub(super) fn advance(&mut self, view: &mut View, client: &mut Client, ctx: &egui::Context) {
        // A viewport close is asynchronous; do not emit another result next frame.
        if self.completed.get() { return; }
        let frame = ctx.cumulative_frame_nr();
        if self.last_frame == Some(frame) { return; }
        self.last_frame = Some(frame);
        let elapsed = self.started.get_or_insert_with(Instant::now).elapsed();
        let limit = match self.kind { Kind::Connection => 15, Kind::Model => 45, Kind::Project => 20, #[cfg(any(target_os="linux",windows))] Kind::Assistant => 85 };
        if elapsed >= Duration::from_secs(limit) {
            eprintln!("GUI smoke deadline: phase={}, panels={}, themes={}, collapsed={}, focused={}, source_bytes={}, paste_matches={}, copy_matches={}, message={}",
                self.phase, view.rendered_panels, view.rendered_themes, view.rendered_collapsed,
                ctx.memory(|memory| memory.has_focus(view.editor.widget_id())), view.editor.text().len(),
                view.editor.text() == PASTE_TEXT, view.editor.text() == COPY_TEXT, view.message);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        match self.kind {
            Kind::Connection => {
                let prior = self.phase;
                match self.phase {
                    0 => { view.connect(client); self.phase = 1; }
                    1 if client.state() == State::Failed && !view.message.is_empty() => {
                        if view.dock.problem_count() == 0 || !view.dock.problem_text().contains("Connect") { return; }
                        view.submit(client, Command::Disconnect);
                        self.phase = 2;
                    }
                    2 if client.state() == State::Disconnected => { view.dock.select(Tab::Communication); view.set_dark(ctx, true); self.phase = 3; }
                    3 => { view.dock.expanded = false; self.phase = 4; }
                    4 if view.observed_palettes[1].is_some() => { view.dock.select(Tab::Output); view.set_dark(ctx, false); self.phase = 5; }
                    5 if view.rendered_panels == 7 && view.rendered_themes == 3 && view.rendered_collapsed && view.observed_palettes[0].is_some() => {
                        // CI on Windows seeds the system clipboard from its independent Python process.
                        // Other hosts use the actual egui copy path to seed the same GUI round trip.
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        if !self.external_clipboard { ctx.copy_text(PASTE_TEXT.into()); }
                        self.phase = 6;
                    }
                    6 => { view.clipboard_action(ctx, egui::ViewportCommand::RequestPaste); self.phase = 7; }
                    7 if view.editor.text() == PASTE_TEXT && select_all(view, ctx) => {
                        view.clipboard_action(ctx, egui::ViewportCommand::RequestCut);
                        self.phase = 8;
                    }
                    8 if view.editor.text().is_empty() => {
                        view.clipboard_action(ctx, egui::ViewportCommand::RequestPaste);
                        self.phase = 9;
                    }
                    9 if view.editor.text() == PASTE_TEXT => {
                        view.editor.set_text(COPY_TEXT.into());
                        self.phase = 10;
                    }
                    10 if select_all(view, ctx) => {
                        view.clipboard_action(ctx, egui::ViewportCommand::RequestCopy);
                        self.phase = 11;
                    }
                    11 if ctx.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::Copy))) => {
                        // RequestCopy is dispatched by eframe after rendering and the event
                        // arrives in a subsequent frame. Keep the text until that frame has
                        // rendered and its clipboard output has been processed.
                        self.phase = 12;
                    }
                    12 => {
                        view.editor.set_text(String::new());
                        self.phase = 13;
                    }
                    13 => { view.clipboard_action(ctx, egui::ViewportCommand::RequestPaste); self.phase = 14; }
                    14 if view.editor.text() == COPY_TEXT => {
                        view.reference.open();
                        view.reference.search("Box");
                        if view.reference.select("primitives3d.box") { self.phase = 15; }
                    }
                    15 if view.reference.rendered.as_deref() == Some("primitives3d.box")
                        && view.reference.signature() == Some(BOX_SIGNATURE) => {
                        // Test reference clipboard output without editing the model.
                        ctx.memory_mut(|m| m.surrender_focus(view.editor.widget_id()));
                        if view.reference.copy_signature(ctx) { self.phase = 16; }
                    }
                    16 => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                        self.phase = 17;
                    }
                    17 if ctx.input(|input| input.events.iter().any(|event|
                        matches!(event, egui::Event::Paste(text) if text == BOX_SIGNATURE))) => {
                        if view.editor.text() != COPY_TEXT || client.pending() { return; }
                        // Preserve the existing independent Windows editor-copy check.
                        ctx.copy_text(COPY_TEXT.to_owned());
                        self.phase = 18;
                    }
                    18 if view.editor.text() == COPY_TEXT && !client.pending() => self.phase = 19,
                    _ => {}
                }
                if self.phase != prior {
                    eprintln!("Workbench smoke phase {prior} -> {} (frame {frame})", self.phase);
                }
                if self.phase == 19 && elapsed >= Duration::from_millis(250) {
                    println!("GUI smoke passed");
                    println!("{}", json!({"rendered_panels":view.rendered_panels,"rendered_themes":view.rendered_themes,"collapsed_rendered":view.rendered_collapsed,"connection_problem_recorded":view.dock.problem_count()>0,"clipboard_round_trip":true,"clipboard_external_seed":self.external_clipboard,"reference_verified":true,"reference_operation":"primitives3d.box","reference_signature":BOX_SIGNATURE,"reference_source_unchanged":view.editor.text()==COPY_TEXT,"reference_no_cad":client.trace().snapshot().is_some_and(|trace| trace.rows.is_empty()),"palettes":{"light":view.observed_palettes[0],"dark":view.observed_palettes[1]}}));
                    self.completed.set(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            #[cfg(any(target_os="linux",windows))]
            Kind::Assistant => {
                use crate::assistant::{Phase,Event,ConfigStatus,connection::Command as Acp};
                let root=self.project_root.as_ref().unwrap().clone();
                let result:Result<(),String>=(||{
                    let snapshot=view.assistant.snapshot();
                    if root.join("peer.failure").is_file()||root.join("feedback/peer.failure").is_file(){return Err("Synthetic Assistant peer failed; see retained fixture traceback".into());}
                    if snapshot.phase==Phase::Failed{return Err(snapshot.error.clone().unwrap_or("Assistant failed".into()));}
                    let before_approval=self.phase<=12||matches!(self.phase,31|32|34|35);
                    let expected_source=if before_approval{ASSISTANT_SOURCE}else{PROPOSAL_A};
                    if view.editor.text()!=expected_source||!view.editor.dirty()||!view.editor.contains_dirty_source("# Unshared background source")
                        ||view.editor.tab_count()!=2||view.editor.dirty_count()!=2{
                        return Err("Assistant changed an unrelated source tab".into());
                    }
                    if (!self.assistant_model||self.phase<=17||before_approval)&&(client.state()!=State::Disconnected||client.pending()
                        ||!client.trace().snapshot().is_some_and(|trace|trace.rows.is_empty())){
                        return Err("Assistant changed model or CAD state".into());
                    }
                    if (24..=30).contains(&self.phase)&&(client.state()!=State::Connected||client.pending()
                        ||!client.trace().snapshot().is_some_and(|trace|Some(trace_signature(&trace))==self.feedback_trace)){
                        return Err("CAD traffic changed during retained-result feedback".into());
                    }
                    // Use the snapshot actually rendered, with its command acknowledgement gate.
                    let rendered=view.assistant.rendered.as_ref().map(|(snap,ready)|(std::sync::Arc::clone(snap),*ready));
                    match self.phase{
                        0=>{
                            view.assistant.open();
                            if !self.assistant_model{view.set_dark(ctx,true);}
                            self.phase=1;
                        }
                        1 if view.assistant.rendered.is_some()=>{
                            if root.join("peer.launched").exists(){return Err("Opening panel launched agent".into());}
                            if !self.assistant_model{
                                if view.assistant.rendered_setup!=Some((false,true)){return Err("Docked Connect is not visible".into());}
                                if !self.capture.take(ctx,"assistant-setup-dark")?{return Ok(());}
                                view.assistant.set_native(true,ctx);self.phase=34;
                            }else{view.assistant.connect()?;self.phase=2;}
                        }
                        34 if view.assistant.rendered_setup==Some((true,true))=>{
                            if root.join("peer.launched").exists(){return Err("Undocking launched the agent".into());}
                            view.assistant.set_native(false,ctx);self.phase=35;
                        }
                        35 if view.assistant.rendered_setup==Some((false,true))=>{
                            if root.join("peer.launched").exists(){return Err("Docking launched the agent".into());}
                            view.assistant.connect()?;self.phase=2;
                        }
                        2 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready)=>{
                            view.assistant.submit(Acp::Config("model".into(),"smart".into()))?;self.phase=3;
                        }
                        3 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.config_status==ConfigStatus::Confirmed)=>{
                            view.assistant.submit(Acp::Prompt("first turn".into()))?;self.phase=4;
                        }
                        4 if rendered.as_ref().is_some_and(|(s,_)|s.phase==Phase::Prompting&&s.turns.len()==1&&s.turns[0].events.iter().any(|e|matches!(e,Event::Text(_))))=>{
                            self.phase=5;
                        }
                        5 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.len()==1)=>{
                            if !rendered.as_ref().unwrap().0.turns.first().is_some_and(|t|t.events.contains(&Event::Text("First response".into()))&&t.events.contains(&Event::Ended)){
                                return Err("First response missing".into());
                            }
                            if !self.assistant_model&&!self.capture.take(ctx,"assistant-chat-dark")?{return Ok(());}
                            view.assistant.submit(Acp::Prompt("second turn".into()))?;self.phase=6;
                        }
                        6 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Prompting&&s.turns.len()==2&&s.turns[1].events.contains(&Event::PermissionDenied))=>{
                            view.assistant.submit(Acp::Cancel)?;self.phase=7;
                        }
                        7 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.len()==2)=>{
                            if rendered.as_ref().unwrap().0.turns.last().map(|t|t.events.as_slice())!=Some([Event::Text("Second response".into()),Event::PermissionDenied,Event::Ended].as_slice()){
                                return Err("Cancelled turn retained wrong events".into());
                            }
                            let oversized=format!("x{}", "\u{0001}".repeat(crate::assistant::MAX_PROMPT-1));
                            view.assistant.submit(Acp::Prompt(oversized))?;self.phase=8;
                        }
                        8 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready
                            &&s.acknowledged.is_some_and(|(_,ok)|!ok))=>{
                            if snapshot.turns.len()!=2||!snapshot.error.as_deref().is_some_and(|e|e.contains("serialized request limit")){
                                return Err("Oversized prompt did not preserve the previous turn".into());
                            }
                            view.assistant.capture_source(&view.editor)?;
                            view.assistant.set_prompt("context question");
                            view.editor.set_text("Changed after capture".into());
                            let rejected=view.assistant.submit_current_prompt(&view.editor,&view.history);
                            view.editor.set_text(ASSISTANT_SOURCE.into());
                            if !rejected.is_err_and(|e|e.contains("Captured source no longer matches"))||!view.assistant.has_context()
                                ||!view.assistant.submit_current_prompt(&view.editor,&view.history).is_err_and(|e|e.contains("Captured source no longer matches")){
                                return Err("Stale source context was not rejected and retained after restoration".into());
                            }
                            view.assistant.capture_source(&view.editor)?;
                            view.reference.open();
                            view.reference.search("Box");
                            if !view.reference.select("primitives3d.box"){return Err("Expected API reference missing".into());}
                            view.assistant.add_reference("primitives3d.box")?;
                            self.phase=9;
                        }
                        9 if view.assistant.rendered_prompt().is_some()&&view.reference.rendered.as_deref()==Some("primitives3d.box")=>{
                            let preview=view.assistant.rendered_prompt().unwrap().strip_prefix("CBPF context (JSON):\n")
                                .ok_or("Context preview prefix missing")?;
                            let actual:serde_json::Value=serde_json::from_str(preview).map_err(|e|e.to_string())?;
                            let expected:serde_json::Value=serde_json::from_str(&std::fs::read_to_string(root.join("peer.context"))
                                .map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
                            if actual!=expected{return Err("Context preview differs from the independent expected payload".into());}
                            view.assistant.submit_current_prompt(&view.editor,&view.history)?;
                            self.phase=10;
                        }
                        10 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.len()==3)
                            &&root.join("peer.context_verified").is_file()=>{
                            let turn=snapshot.turns.last().ok_or("Context turn missing")?;
                            let id=turn.id;
                            if view.assistant.has_context()||turn.events!=vec![Event::Text(ASSISTANT_ANSWER.into()),Event::Ended]
                                ||!turn.completion.as_ref().is_some_and(|c|c.normal()){
                                return Err("Accepted context was not cleared or normal response was missing".into());
                            }
                            for (old,section) in [(snapshot.turns[0].id,0),(snapshot.turns[1].id,0),(id,3),(id,4)]{
                                if view.assistant.select_proposal(&view.editor,old,section).is_ok(){
                                    return Err("Unbound, cancelled or incomplete code accepted as proposal".into());
                                }
                            }
                            view.assistant.select_proposal(&view.editor,id,2)?;
                            if view.assistant.proposal_text(&view.editor)!=Some((ASSISTANT_SOURCE,PROPOSAL_B,true))
                                ||view.assistant.select_proposal(&view.editor,id,1).is_ok(){
                                return Err("Selected source proposal did not retain exact replacement".into());
                            }
                            self.phase=11;
                        }
                        11 if view.assistant.rendered_review().is_some_and(|(_,section,current)|section==2&&current)=>{
                            let id=view.assistant.rendered_review().unwrap().0;
                            view.assistant.dismiss_proposal();
                            view.assistant.select_proposal(&view.editor,id,1)?;
                            if view.assistant.proposal_text(&view.editor)!=Some((ASSISTANT_SOURCE,PROPOSAL_A,true)){
                                return Err("Explicit alternate proposal selection failed".into());
                            }
                            self.phase=12;
                        }
                        12 if view.assistant.rendered_review().is_some_and(|(_,section,current)|section==1&&current)=>{
                            let approval=view.assistant.approval_id(&view.editor).ok_or("Approval identity missing")?;
                            let old_turn=view.assistant.rendered_review().unwrap().0;
                            view.editor.set_text("Changed before approval".into());
                            let stale=view.apply_assistant_proposal(client,ctx,approval);
                            view.editor.set_text(ASSISTANT_SOURCE.into());
                            if stale.is_ok()||view.assistant.proposal_text(&view.editor)!=Some((ASSISTANT_SOURCE,PROPOSAL_A,false))
                                ||view.apply_assistant_proposal(client,ctx,approval).is_ok(){
                                return Err("Stale approval revived after source restoration".into());
                            }
                            view.assistant.dismiss_proposal();
                            if view.assistant.select_proposal(&view.editor,old_turn,1).is_ok(){
                                return Err("Old proposal was reselected after source restoration".into());
                            }
                            view.assistant.capture_source(&view.editor)?;
                            view.assistant.set_prompt("revision retry");
                            view.assistant.submit_current_prompt(&view.editor,&view.history)?;
                            self.phase=31;
                        }
                        31 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.len()==4)
                            &&root.join("peer.revision_verified").is_file()=>{
                            let turn=snapshot.turns.last().ok_or("Fresh revision turn missing")?;
                            if view.assistant.has_context()||turn.events!=vec![Event::Text(ASSISTANT_ANSWER.into()),Event::Ended]
                                ||!turn.completion.as_ref().is_some_and(|c|c.normal()){
                                return Err("Fresh revision did not receive an eligible response".into());
                            }
                            view.assistant.select_proposal(&view.editor,turn.id,1)?;
                            self.phase=32;
                        }
                        32 if view.assistant.rendered_review().is_some_and(|(_,section,current)|section==1&&current)=>{
                            let approval=view.assistant.approval_id(&view.editor).ok_or("Fresh approval identity missing")?;
                            if view.apply_assistant_proposal(client,ctx,approval+1).is_ok(){
                                return Err("Wrong approval identity accepted".into());
                            }
                            view.fixture_check_approval_guards(client,ctx,approval)?;
                            let tab=view.editor.active_id();
                            let path=view.editor.path().to_owned();
                            view.apply_assistant_proposal(client,ctx,approval)?;
                            if view.editor.text()!=PROPOSAL_A||!view.editor.dirty()||view.editor.active_id()!=tab
                                ||view.editor.path()!=path||view.assistant.proposal_text(&view.editor).is_some()
                                ||view.apply_assistant_proposal(client,ctx,approval).is_ok(){
                                return Err("Approval did not apply exactly once to the active editor".into());
                            }
                            self.phase=13;
                        }
                        13 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready)=>{
                            view.assistant.capture_source(&view.editor)?;
                            view.assistant.set_prompt("cancel context");
                            view.assistant.submit_current_prompt(&view.editor,&view.history)?;
                            self.phase=14;
                        }
                        14 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Prompting&&s.turns.len()==5
                            &&s.turns[4].events.iter().any(|e|matches!(e,Event::Text(_))))=>{
                            view.assistant.submit(Acp::Cancel)?;self.phase=15;
                        }
                        15 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.len()==5)
                            &&root.join("peer.context_cancelled").is_file()=>{
                            let turn=snapshot.turns.last().ok_or("Cancelled context turn missing")?;
                            if !turn.completion.as_ref().is_some_and(|c|c.locally_cancelled&&c.stop_reason=="end_turn"&&!c.normal())
                                ||view.assistant.has_context()||view.assistant.select_proposal(&view.editor,turn.id,0).is_ok(){
                                return Err("Locally cancelled context became an eligible proposal".into());
                            }
                            if self.assistant_model{
                                view.assistant.disconnect();self.phase=16;
                            }else{
                                // Test-only retained failure records; no actual CAD is connected here.
                                let source=Rc::new(view.editor.capture_source());
                                let kind=super::history::Kind::Run;
                                view.history.start(101,source.clone(),kind,Default::default());
                                view.history.fail(101,"Unselected failure");
                                view.history.start(102,source.clone(),kind,Default::default());
                                view.history.fail(102,"Synthetic failure: café");
                                view.history.start(103,source,kind,Default::default());
                                if view.add_run_result_to_assistant(103).is_ok(){
                                    return Err("Pending result was accepted".into());
                                }
                                view.history.select(view.editor.active_id(),Some(102));
                                view.dock.select(Tab::Runs);
                                view.assistant.set_prompt("Explain failed run");
                                self.phase=21;
                            }
                        }
                        21 if view.history_rendered==Some(102)&&rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready)=>{
                            view.add_run_result_to_assistant(102)?;
                            view.editor.set_text("Changed after result selection".into());
                            let rejected=view.assistant.submit_current_prompt(&view.editor,&view.history);
                            view.editor.set_text(PROPOSAL_A.into());
                            if !rejected.is_err_and(|e|e.contains("Selected Run result no longer matches"))||!view.assistant.has_context()
                                ||!view.assistant.submit_current_prompt(&view.editor,&view.history).is_err_and(|e|e.contains("Selected Run result no longer matches")){
                                return Err("Stale retained result revived after source restoration".into());
                            }
                            view.history.start(104,Rc::new(view.editor.capture_source()),super::history::Kind::Run,Default::default());
                            view.history.fail(104,"Synthetic failure: café");
                            self.phase=33;
                        }
                        33 if view.history_rendered==Some(104)&&rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready)=>{
                            view.add_run_result_to_assistant(104)?;
                            self.phase=22;
                        }
                        22 if view.assistant.rendered_prompt().is_some()=>{
                            let preview=view.assistant.rendered_prompt().unwrap().strip_prefix("CBPF context (JSON):\n")
                                .ok_or("Run context preview prefix missing")?;
                            let actual:serde_json::Value=serde_json::from_str(preview).map_err(|e|e.to_string())?;
                            let expected:serde_json::Value=serde_json::from_str(&std::fs::read_to_string(root.join("peer.run_context"))
                                .map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
                            if actual!=expected{return Err("Run context preview differs from expected selection".into());}
                            view.assistant.submit_current_prompt(&view.editor,&view.history)?;
                            self.phase=23;
                        }
                        23 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.len()==6)
                            &&root.join("peer.run_context_verified").is_file()&&root.join("peer.complete").is_file()=>{
                            let turn=snapshot.turns.last().ok_or("Run context turn missing")?;
                            if view.assistant.has_context()||!turn.events.contains(&Event::Text("Run context received".into()))
                                ||view.assistant.select_proposal(&view.editor,turn.id,0).is_ok()
                                ||view.history.records(view.editor.active_id()).count()!=4
                                ||view.history.selected(view.editor.active_id()).map(|r|r.id)!=Some(104){
                                return Err("Run context changed retained history or remained attached".into());
                            }
                            view.assistant.disconnect();self.phase=16;
                        }
                        16 if snapshot.phase==Phase::Disconnected&&!view.assistant.busy()=>{
                            if view.assistant.proposal_text(&view.editor).is_some(){return Err("Proposal survived disconnect".into());}
                            view.assistant.close();self.phase=17;
                        }
                        17 if !view.assistant.open&&view.assistant.rendered.is_none()&&self.assistant_model=>{
                            // This test mode executes only the exact fixed fixture, never arbitrary agent output.
                            if view.editor.text()!=PROPOSAL_A||view.history.records(view.editor.active_id()).next().is_some(){
                                return Err("Unexpected source or prior Run before explicit CAD connection".into());
                            }
                            view.connect(client);self.phase=18;
                        }
                        18 if client.state()==State::Connected&&!client.pending()=>{
                            let trace=client.trace().snapshot().ok_or("Connection trace missing")?;
                            let ops:Vec<_>=trace.rows.iter().map(|row|row.operation).collect();
                            if ops!=["document.revision","document.list","document.revision"]||trace.omitted!=0
                                ||trace.rows.iter().any(|row|row.status!=cbpf_remote_control::ExchangeStatus::Success)
                                ||view.model_result.is_some()||view.history.records(view.editor.active_id()).next().is_some()
                                ||view.editor.text()!=PROPOSAL_A||view.assistant.open||view.assistant.busy(){
                                return Err("Unexpected CAD write, source or Assistant activity before explicit Run".into());
                            }
                            self.history_trace=Some(trace_signature(&trace));
                            // Separate user-equivalent action, after the peer is disconnected.
                            view.run_model(client);self.phase=19;
                        }
                        19 if client.state()==State::Connected&&!client.pending()&&view.model_result.is_some()=>{
                            let result=view.model_result.as_ref().unwrap();
                            let tab=view.editor.active_id();
                            let records:Vec<_>=view.history.records(tab).collect();
                            let record=records.first().ok_or("Explicit Run history missing")?;
                            if records.len()!=1||record.kind!=super::history::Kind::Run
                                ||!view.editor.matches_run(&record.source)||record.source.text()!=PROPOSAL_A
                                ||record.result().map(|r|r.document_id.as_str())!=Some(result.document_id.as_str())
                                ||view.history.records(self.background_tab).next().is_some(){
                                return Err("Run result not bound to the exact accepted source".into());
                            }
                            let trace=client.trace().snapshot().ok_or("Run trace missing")?;
                            let operations:Vec<_>=trace.rows.iter().filter(|row|row.action_id==record.id).map(|row|row.operation).collect();
                            if trace.omitted!=0||trace.rows.iter().any(|row|row.status!=cbpf_remote_control::ExchangeStatus::Success)
                                ||operations.iter().filter(|op|**op=="file.new").count()!=1
                                ||operations.iter().filter(|op|**op=="solid.box").count()!=1
                                ||!operations.contains(&"inspect.measure")||!operations.contains(&"document.activate"){
                                return Err("Expected one ordinary model Run with actual CAD commands".into());
                            }
                            self.feedback_trace=Some(trace_signature(&trace));
                            view.assistant.configure_fixture(self.assistant_python.clone().ok_or("Fixture Python missing")?,
                                root.join("feedback"))?;
                            view.assistant.open();
                            self.phase=24;
                        }
                        24 if view.assistant.rendered.is_some()=>{
                            if root.join("feedback/peer.launched").exists(){return Err("Opening feedback panel launched agent".into());}
                            view.assistant.connect()?;self.phase=25;
                        }
                        25 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.is_empty())=>{
                            let tab=view.editor.active_id();
                            let id=view.history.records(tab).next().ok_or("Retained Run missing")?.id;
                            view.history.select(tab,Some(id));
                            view.dock.select(Tab::Runs);
                            view.assistant.set_prompt("Explain the measured model");
                            self.phase=26;
                        }
                        26 if view.history_rendered==view.history.selected(view.editor.active_id()).map(|r|r.id)
                            &&view.history_rendered.is_some()=>{
                            let id=view.history_rendered.unwrap();
                            view.add_run_result_to_assistant(id)?;
                            self.phase=27;
                        }
                        27 if view.assistant.rendered_prompt().is_some()=>{
                            let preview=view.assistant.rendered_prompt().unwrap();
                            let text=preview.strip_prefix("CBPF context (JSON):\n").ok_or("Feedback preview missing")?;
                            let data:serde_json::Value=serde_json::from_str(text).map_err(|e|e.to_string())?;
                            if data.as_object().map(|o|o.len())!=Some(2)||data["question"]!="Explain the measured model"
                                ||data["run_result"]["kind"]!="Run"||data["run_result"]["outcome"]!="succeeded"{
                                return Err("Result-only preview differs from selected Run".into());
                            }
                            self.feedback_preview=Some(preview.to_owned());
                            view.assistant.submit_current_prompt(&view.editor,&view.history)?;
                            self.phase=28;
                        }
                        28 if rendered.as_ref().is_some_and(|(s,ready)|*ready&&s.phase==Phase::Ready&&s.turns.len()==1)
                            &&root.join("feedback/peer.complete").is_file()=>{
                            let turn=snapshot.turns.last().ok_or("Feedback turn missing")?;
                            let received=std::fs::read_to_string(root.join("feedback/peer.received")).map_err(|e|e.to_string())?;
                            if self.feedback_preview.as_deref()!=Some(received.as_str())||view.assistant.has_context()
                                ||!turn.completion.as_ref().is_some_and(|c|c.normal())
                                ||!turn.events.contains(&Event::Text("Feedback received\n```python\nmodel = Box(9, 9, 9)\n```".into()))
                                ||view.assistant.select_proposal(&view.editor,turn.id,1).is_ok(){
                                return Err("Feedback was changed or gained source proposal authority".into());
                            }
                            view.assistant.disconnect();self.phase=29;
                        }
                        29 if snapshot.phase==Phase::Disconnected&&!view.assistant.busy()=>{
                            view.assistant.close();self.phase=30;
                        }
                        30 if !view.assistant.open&&view.assistant.rendered.is_none()=>{
                            let result=view.model_result.as_ref().ok_or("Run result lost during feedback")?;
                            let tab=view.editor.active_id();
                            let records:Vec<_>=view.history.records(tab).collect();
                            let record=records.first().ok_or("Retained Run missing after feedback")?;
                            if records.len()!=1||record.kind!=super::history::Kind::Run
                                ||!view.editor.matches_run(&record.source)||record.source.text()!=PROPOSAL_A
                                ||!record.result().is_some_and(|r|std::ptr::eq(r,result.as_ref()))
                                ||view.history.selected(tab).map(|r|r.id)!=Some(record.id)
                                ||view.history.records(self.background_tab).next().is_some(){
                                return Err("Feedback changed retained Run or source".into());
                            }
                            let trace=client.trace().snapshot().ok_or("Run trace missing after feedback")?;
                            println!("{}",json!({"assistant_disconnected":true,"no_cad_before_connect":true,
                                "pre_run_read_only":self.history_trace.is_some(),"history_source_matches":true,
                                "approved_source":view.editor.text(),"run_action_id":record.id,
                                "document_id":result.document_id,"measurement":result.measurement,"design":result.execution.value,
                                "native_calls":result.native_calls,"total_ms":result.elapsed.as_secs_f64()*1000.0,
                                "background_source_preserved":true,"source_tabs":view.editor.tab_count(),
                                "dirty_source_tabs":view.editor.dirty_count(),
                                "feedback_preview_verified":true,"feedback_trace_unchanged":true,
                                "feedback_history_unchanged":true,"feedback_no_proposal_authority":true,
                                "feedback_context_cleared":true,"feedback_disconnected":true,
                                "run_diagnostic":result.execution.diagnostic,
                                "parameter_observation":result.parameters.as_ref().ok().map(|s|s.observation()),
                                "communication":trace.rows.iter().map(|row|json!({"action_id":row.action_id,
                                    "request_id":row.request_id,"operation":row.operation,"status":row.status.label(),
                                    "duration_ms":row.elapsed.as_secs_f64()*1000.0})).collect::<Vec<_>>()}));
                            self.completed.set(true);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        18 | 19 if client.state()==State::Failed||(client.state()==State::Disconnected&&!view.message.is_empty())=>{
                            return Err(format!("Reviewed model workflow failed: {}",view.message));
                        }
                        17 if !view.assistant.open&&view.assistant.rendered.is_none()=>{
                            println!("{}",json!({"explicit_connect":true,"native_dock_verified":!self.assistant_model,"configuration_confirmed":true,
                                "stream_rendered":true,"permission_denial_rendered":true,"cancel_drained":true,
                                "disconnected":true,"panel_closed":true,"source_unchanged":true,"no_cad":true,
                                "oversize_refused":true,"stale_context_refused":true,"context_preview_verified":true,"context_cleared":true,
                                "proposal_reviewed":true,"proposal_alternate_selected":true,"proposal_stale_detected":true,
                                "proposal_ineligible_refused":true,"proposal_overwrite_refused":true,"proposal_dismissed":true,
                                "proposal_applied":true,"approval_stale_refused":true,"approval_wrong_id_refused":true,
                                "approval_replay_refused":true,"background_source_preserved":true,"cancelled_context_refused":true,
                                "approval_modal_refused":true,"approval_parameter_draft_refused":true,
                                "run_result_selected":true,"run_result_pending_refused":true,"run_result_stale_refused":true,
                                "run_result_preview_verified":true,"run_result_cleared":true,"run_history_unchanged":true}));
                            self.completed.set(true);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        _=>{}
                    }
                    Ok(())
                })();
                if let Err(error)=result{
                    eprintln!("Assistant GUI smoke phase {}: {error}",self.phase);
                    view.assistant.close();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Kind::Project => {
                let root = self.project_root.as_ref().unwrap().clone();
                let result: Result<(), String> = (|| {
                    match self.phase {
                        0 => { view.workspace_path(WorkspaceDialog::Folder, root.clone(), ctx); self.phase = 1; }
                        1 if !view.explorer.busy() && view.explorer.root() == Some(root.as_path()) => {
                            if !view.explorer.contains_entry(&root.join("model.py"))
                                || !view.explorer.contains_entry(&root.join("helpers/helper.py"))
                                || !view.explorer.contains_entry(&root.join("proj.yml")) {
                                return Err("Explorer inventory is missing fixture entries".into());
                            }
                            view.explorer_action(ExplorerAction::OpenSource(root.join("model.py")), ctx);
                            if view.editor.tab_count() != 2 || view.editor.identity() != Some(root.join("model.py").as_path()) {
                                return Err("Explorer did not open the model in a new tab".into());
                            }
                            view.editor.set_text("# unsaved model edit".into());
                            view.set_dark(ctx,true);
                            self.phase = 7;
                        }
                        7 => {
                            if self.capture.take(ctx,"workbench-dark")?{view.set_dark(ctx,false);self.phase=8;}
                        }
                        8 => {if self.capture.take(ctx,"workbench-light")?{self.phase=2;}}
                        2 => { view.explorer_action(ExplorerAction::OpenProject(root.join("proj.yml")), ctx); self.phase = 3; }
                        3 if !view.project.busy() && view.project.path() == Some(root.join("proj.yml").as_path()) => {
                            view.project.set_folder(None, &root.join("helpers"))?;
                            if !view.project.dirty() { return Err("Project draft was not changed".into()); }
                            view.project.save(ctx)?;
                            self.phase = 4;
                        }
                        4 if !view.project.busy() && !view.project.dirty() && !view.explorer.busy() => {
                            if !view.project_run_ready().is_err_and(|error| error.contains("Project import execution")) {
                                return Err("Project Run was not refused for configured import paths".into());
                            }
                            view.explorer_action(ExplorerAction::OpenSource(root.join("helpers/helper.py")), ctx);
                            if view.editor.tab_count() != 3 || !view.editor.contains_dirty_source("# unsaved first tab")
                                || !view.editor.contains_dirty_source("# unsaved model edit") {
                                return Err("Explorer lost an independent dirty source".into());
                            }
                            let marker = root.join("refresh-marker.txt");
                            if view.explorer.contains_entry(&marker) {
                                return Err("Refresh marker already in inventory".into());
                            }
                            std::fs::OpenOptions::new().write(true).create_new(true).open(&marker)
                                .map_err(|error| error.to_string())?;
                            view.explorer_action(ExplorerAction::Refresh, ctx);
                            self.phase = 5;
                        }
                        5 if !view.explorer.busy() => {
                            if !view.explorer.contains_entry(&root.join("refresh-marker.txt")) {
                                return Err("Explicit refresh did not show the new file".into());
                            }
                            view.workspace_path(WorkspaceDialog::Folder, root.join("missing"), ctx);
                            self.phase = 6;
                        }
                        6 if !view.explorer.busy() => {
                            if view.explorer.root() != Some(root.as_path())
                                || !view.explorer.contains_entry(&root.join("refresh-marker.txt"))
                                || !view.dock.problem_text().contains("Explorer scan") {
                                return Err("Failed scan did not preserve the inventory and report a problem".into());
                            }
                            println!("{}", json!({"source_tabs":view.editor.tab_count(),
                                "dirty_tabs":view.editor.dirty_count(),"project_saved":true,
                                "project_run_refused":true,"refresh_verified":true,"failed_scan_preserved":true}));
                            self.completed.set(true);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        _ => {}
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    eprintln!("Project GUI smoke: {error}");
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Kind::Model => {
                if self.phase > 0 && (client.state() == State::Failed
                    || (client.state() == State::Disconnected && !view.message.is_empty())) {
                    eprintln!("GUI model smoke failed: {}", view.message);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                match self.phase {
                    0 => { view.connect(client); self.phase = 1; }
                    1 if client.state() == State::Connected => {
                        view.run_model(client);
                        self.phase = 2;
                    }
                    2 if self.parameter_model && client.state() == State::Connected && view.model_result.is_some() => {
                        view.dock.select(Tab::Parameters);
                        view.set_dark(ctx, true);
                        self.phase = 3;
                    }
                    3 if self.parameter_model && view.parameter_rows_rendered == 5 => {
                        let result = view.model_result.as_ref().unwrap();
                        self.parameter_documents.push(parameter_document(result));
                        let snapshot = result.parameters.as_ref().unwrap();
                        if view.parameter_draft.set(snapshot, "width_mm", 90.0).is_err() { return; }
                        view.set_dark(ctx, false);
                        self.phase = 4;
                    }
                    4 if self.parameter_model && view.parameter_rows_rendered == 5 && view.parameter_draft.dirty() => {
                        view.parameter_draft.revert();
                        let snapshot = view.model_result.as_ref().unwrap().parameters.as_ref().unwrap();
                        if view.parameter_draft.dirty() || view.parameter_draft.set(snapshot, "width_mm", 90.0).is_err()
                            || view.parameter_draft.set(snapshot, "wall_mm", 4.0).is_err() { return; }
                        if view.apply_parameters(client) { self.phase = 5; }
                    }
                    5 if self.parameter_model && client.state() == State::Connected && view.model_result.as_ref().is_some_and(|r|r.applied_parameters.is_some()) => {
                        let result = view.model_result.as_ref().unwrap();
                        self.parameter_documents.push(parameter_document(result));
                        let snapshot = result.parameters.as_ref().unwrap();
                        if view.parameter_draft.dirty() || view.parameter_draft.set(snapshot, "wall_mm", 5.0).is_err() { return; }
                        if view.apply_parameters(client) { self.phase = 6; }
                    }
                    6 if self.parameter_model && client.state() == State::Connected && view.model_result.as_ref().is_some_and(|r|r.applied_parameters.is_some()) => {
                        self.parameter_documents.push(parameter_document(view.model_result.as_ref().unwrap()));
                        self.phase = 7;
                    }
                    7 if self.parameter_model && !client.pending() => {
                        let tab = view.editor.active_id();
                        let Some(trace) = client.trace().snapshot() else { return; };
                        let documents: Vec<_> = view.history.records(tab).map(|record| {
                            record.result().map(parameter_document)
                        }).collect();
                        if documents.len() != 3 || documents.iter().any(Option::is_none) { return; }
                        self.history_documents = documents.into_iter().rev().flatten().collect();
                        if self.history_documents != self.parameter_documents { return; }
                        let Some(first) = view.history.records(tab).last().map(|record| record.id) else { return; };
                        self.history_tab = tab;
                        self.history_source = view.editor.text().to_owned();
                        self.history_trace = Some(trace_signature(&trace));
                        view.history.select(tab, Some(first));
                        view.dock.select(Tab::Runs);
                        self.phase = 8;
                    }
                    8 if self.parameter_model => {
                        let Some(record) = view.history.selected(self.history_tab) else { return; };
                        if view.history_rendered != Some(record.id)
                            || record.kind != super::history::Kind::Run
                            || !view.editor.matches_run(&record.source)
                            || record.result().map(parameter_document).as_ref() != self.parameter_documents.first() { return; }
                        if view.editor.select(self.background_tab).is_ok() { self.phase = 9; }
                    }
                    9 if self.parameter_model && view.history_rendered.is_none() => {
                        if view.history.records(self.background_tab).next().is_some() { return; }
                        if view.editor.select(self.history_tab).is_err() { return; }
                        view.editor.set_text(format!("{}\n# Later edit", self.history_source));
                        self.phase = 10;
                    }
                    10 if self.parameter_model => {
                        let Some(record) = view.history.selected(self.history_tab) else { return; };
                        if view.history_rendered != Some(record.id)
                            || record.kind != super::history::Kind::Apply
                            || view.editor.matches_run(&record.source)
                            || record.result().map(parameter_document).as_ref() != self.parameter_documents.last() { return; }
                        view.editor.set_text(self.history_source.clone());
                        self.phase = 11;
                    }
                    11 if self.parameter_model => {
                        let Some(record) = view.history.selected(self.history_tab) else { return; };
                        if view.history_rendered != Some(record.id) || view.editor.matches_run(&record.source)
                            || view.editor.text() != record.source.text() { return; }
                        let Some(trace) = client.trace().snapshot() else { return; };
                        if self.history_trace != Some(trace_signature(&trace)) || client.pending()
                            || view.model_result.as_ref().map(|r| parameter_document(r)).as_ref() != self.parameter_documents.last()
                            || view.parameter_draft.dirty() { return; }
                        self.phase = 12;
                    }
                    2 | 12 if client.state() == State::Connected && view.model_result.is_some()
                        && elapsed >= Duration::from_millis(250) => {
                        let result = view.model_result.as_ref().unwrap();
                        let Some(trace) = client.trace().snapshot() else { return; };
                        let operations: Vec<_> = trace.rows.iter().map(|row| row.operation).collect();
                        let trace_ok = operations.contains(&"solid.box") && operations.contains(&"file.new")
                            && operations.contains(&"inspect.measure") && operations.contains(&"document.activate")
                            && trace.rows.iter().all(|row| row.status == cbpf_remote_control::ExchangeStatus::Success);
                        let output_ok = view.dock.output_text().contains("Created document") && view.dock.output_text().contains("Run source:");
                        if !view.editor.dirty() || view.editor.tab_count() != 2
                            || view.editor.dirty_count() != 2
                            || !view.editor.contains_dirty_source("# unsaved first tab") || !trace_ok || !output_ok {
                            eprintln!("GUI model smoke lost independent unsaved source tabs");
                        } else {
                            println!("{}", json!({
                                "document_id": result.document_id,
                                "design": result.execution.value,
                                "measurement": result.measurement,
                                "native_calls": result.native_calls,
                                "parameter_observation": result.parameters.as_ref().ok().map(|snapshot| snapshot.observation()),
                                "parameter_draft_verified": self.parameter_model && self.phase == 12 && !view.parameter_draft.dirty(),
                                "parameter_documents": self.parameter_documents,
                                "run_history_verified": self.parameter_model && self.phase == 12,
                                "run_history_documents": self.history_documents,
                                "parameter_rows_rendered": view.parameter_rows_rendered,
                                "parameter_themes_rendered": view.rendered_themes,
                                "native_ms": result.native_duration.as_secs_f64() * 1000.0,
                                "total_ms": result.elapsed.as_secs_f64() * 1000.0,
                                "unsaved_source": true,
                                "source_tabs": view.editor.tab_count(),
                                "dirty_source_tabs": view.editor.dirty_count(),
                                "background_source_preserved": true,
                                "workbench_output_verified": output_ok,
                                "communication_verified": trace_ok,
                                "communication": trace.rows.iter().map(|row| json!({"action_id":row.action_id,"request_id":row.request_id,"operation":row.operation,"status":row.status.label(),"duration_ms":row.elapsed.as_secs_f64()*1000.0})).collect::<Vec<_>>()
                            }));
                            self.completed.set(true);
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    _ => {}
                }
            }
        }
    }
}

fn parameter_document(result: &crate::model_run::ModelResult) -> serde_json::Value {
    json!({"document_id":result.document_id,"measurement":result.measurement,
        "parameter_observation":result.parameters.as_ref().ok().map(|snapshot|snapshot.observation()),
        "applied_parameters":result.applied_parameters})
}

fn trace_signature(trace: &cbpf_remote_control::TraceSnapshot) -> (usize, usize, Option<u64>) {
    (trace.rows.len(), trace.omitted, trace.rows.last().map(|row| row.request_id))
}
