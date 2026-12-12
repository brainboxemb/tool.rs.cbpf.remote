//! Automated checks exercise the same View actions as ordinary users.

use super::{view::{View, WorkspaceDialog}, diagnostics::Tab, explorer::Action as ExplorerAction};
use std::path::{Path, PathBuf};
use crate::connection::{Client, State};
use super::commands::WorkbenchCommand;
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
    McpSmoke,
    ModelSmoke { input: ModelInput },
    ProjectSmoke { root: PathBuf },
    #[cfg(any(target_os="linux",windows))]
    AssistantSmoke { python:PathBuf, root:PathBuf, run_model:bool },
}

#[derive(Clone, Copy)]
enum Kind { Connection, Mcp, Model, NamedModel, Project, #[cfg(any(target_os="linux",windows))] Assistant }

pub(super) struct Smoke {
    kind: Kind,
    phase: u8,
    started: Option<Instant>,
    completed: Rc<Cell<bool>>,
    external_clipboard: bool,
    last_frame: Option<u64>,
    project_root: Option<PathBuf>,
    parameter_model: bool,
    catalog_model: bool,
    named_action_started: Option<Instant>,
    named_failure_reported: bool,
    assistant_model: bool,
    parameter_documents: Vec<serde_json::Value>,
    background_tab: u64,
    history_tab: u64,
    history_source: String,
    history_trace: Option<(usize, usize, Option<u64>)>,
    history_documents: Vec<serde_json::Value>,
    capture:super::smoke_capture::Capture,
    mcp:super::smoke_mcp::Fixture,
    mcp_observations:Vec<serde_json::Value>,
}

impl Smoke {
    pub(super) fn prepare(
        mode: Mode, view: &mut View, completed: Rc<Cell<bool>>,
    ) -> Result<Option<Self>, String> {
        let background_tab = view.editor.active_id();
        let mut project_root = None;
        let mut parameter_model = false;
        let mut catalog_model = false;
        let mut assistant_model = false;
        let kind = match mode {
            Mode::Normal => return Ok(None),
            Mode::McpSmoke => Kind::Mcp,
            Mode::ConnectionSmoke => {
                view.manual_connection = true;
                view.port = "1".into();
                view.token_file = std::env::temp_dir().to_string_lossy().into_owned();
                Kind::Connection
            }
            Mode::ProjectSmoke { root } => {
                let root=root.canonicalize().map_err(|error| error.to_string())?;
                view.recent=super::recent::Recent::at(root.join("recent-smoke.json")).0;
                project_root = Some(root);
                view.editor.set_text("# unsaved first tab".into());
                Kind::Project
            }
            #[cfg(any(target_os="linux",windows))]
            Mode::AssistantSmoke { python,root,run_model } => {
                assistant_model=run_model;
                let root=root.canonicalize().map_err(|error|error.to_string())?;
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
                if path.file_name().and_then(|n|n.to_str())==Some(crate::project::FILE_NAME){
                    let project=crate::project::Project::load(&path)?;
                    if project.settings.schema!=2||project.settings.targets.len()!=2{
                        return Err("Expected two named catalog fixture targets".into());
                    }
                    view.editor.open_path(&project.entry()?.to_string_lossy())?;
                    view.editor.set_text(format!("{}\n# Unsaved catalog entry",view.editor.text()));
                    project_root=project.path.parent().map(Path::to_owned);
                    catalog_model=true;
                    Kind::NamedModel
                }else{
                view.editor.open_path(&path.to_string_lossy())?;
                parameter_model = view.editor.text().contains("width_mm = 60");
                let edited = if parameter_model { view.editor.text().replacen("width_mm = 60", "width_mm = 80", 1) }
                    else { view.editor.text().replacen("Box(60,", "Box(45,", 1) };
                if edited == view.editor.text() { return Err("Unexpected model smoke fixture".into()); }
                view.editor.set_text(edited);
                let descriptor=path.parent().ok_or("Model has no parent")?.join("proj.yml");
                if descriptor.is_file(){
                    let project=crate::project::Project::load(&descriptor)?;
                    if project.settings.schema==2{
                        if !parameter_model || project.settings.targets.len()!=2
                            || view.editor.identity()!=Some(project.target_entry(0)?.as_path()){
                            return Err("Unexpected named project fixture".into());
                        }
                        project_root=project.path.parent().map(Path::to_owned);
                        Kind::NamedModel
                    }else{Kind::Model}
                }else{Kind::Model}
                }
            }
        };
        Ok(Some(Self { kind, phase: 0, started: None, completed,
            external_clipboard: std::env::var_os("CBPF_CLIPBOARD_SMOKE_EXTERNAL").is_some(), last_frame: None, project_root, parameter_model, catalog_model, named_action_started: None, named_failure_reported: false, assistant_model, parameter_documents: Vec::new(), background_tab,
            history_tab: 0, history_source: String::new(), history_trace: None, history_documents: Vec::new(),capture:Default::default(),mcp:Default::default(),mcp_observations:Vec::new() }))
    }

    pub(super) fn advance(&mut self, view: &mut View, client: &mut Client, ctx: &egui::Context) {
        // A viewport close is asynchronous; do not emit another result next frame.
        if self.completed.get() { return; }
        let frame = ctx.cumulative_frame_nr();
        if self.last_frame == Some(frame) { return; }
        self.last_frame = Some(frame);
        let elapsed = self.started.get_or_insert_with(Instant::now).elapsed();
        let limit = match self.kind { Kind::Connection => 15, Kind::Mcp => 35, Kind::NamedModel if self.catalog_model => 375, Kind::Model | Kind::NamedModel => 45, Kind::Project => 20, #[cfg(any(target_os="linux",windows))] Kind::Assistant => 85 };
        if elapsed >= Duration::from_secs(limit) {
            if self.catalog_model {
                if self.named_failure_reported {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                self.named_failure_reported = true;
                self.report_named_action(client, "deadline");
            }
            eprintln!("GUI smoke deadline: phase={}, panels={}, themes={}, collapsed={}, focused={}, source_bytes={}, paste_matches={}, copy_matches={}, message={}",
                self.phase, view.rendered_panels, view.rendered_themes, view.rendered_collapsed,
                ctx.memory(|memory| memory.has_focus(view.editor.widget_id())), view.editor.text().len(),
                view.editor.text() == PASTE_TEXT, view.editor.text() == COPY_TEXT, view.message);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        match self.kind {
            Kind::Mcp => match self.mcp.advance(view,client,ctx,false){
                Ok(Some(observed))=>{
                    println!("{}",observed);
                    self.completed.set(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Ok(None)=>{},
                Err(error)=>{
                    eprintln!("Local MCP GUI smoke: {error}");
                    view.local_mcp.stop();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            },
            Kind::Connection => {
                let prior = self.phase;
                match self.phase {
                    0 => { let _=view.dispatch_workbench(client,WorkbenchCommand::Connect.id(),&json!({})); self.phase = 1; }
                    1 if client.state() == State::Failed && !view.message.is_empty() => {
                        if view.dock.problem_count() == 0 || !view.dock.problem_text().contains("Connect") { return; }
                        let _=view.dispatch_workbench(client,WorkbenchCommand::Disconnect.id(),&json!({}));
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
                let root=self.project_root.as_ref().unwrap().clone();
                let result:Result<(),String>=(||{
                    use crate::assistant::connection::SANDBOX_REQUIRED;
                    if view.editor.text()!=ASSISTANT_SOURCE||!view.editor.dirty()
                        ||!view.editor.contains_dirty_source("# Unshared background source")
                        ||view.editor.tab_count()!=2||view.editor.dirty_count()!=2{
                        return Err("Blocked Assistant changed source".into());
                    }
                    if client.state()!=State::Disconnected||client.pending()
                        ||!client.trace().snapshot().is_some_and(|trace|trace.rows.is_empty()){
                        return Err("Blocked Assistant changed CAD state".into());
                    }
                    if root.join("peer.launched").exists()||root.join("peer.started").exists()||view.assistant.busy(){
                        return Err("Uncontained agent was launched".into());
                    }
                    match self.phase{
                        0=>{
                            view.assistant.open();
                            view.set_dark(ctx,true);
                            self.phase=1;
                        }
                        1 if view.assistant.rendered_setup==Some((false,true,false))=>{
                            if !view.assistant.connect().is_err_and(|e|e==SANDBOX_REQUIRED){
                                return Err("Docked direct Connect did not refuse".into());
                            }
                            if !view.apply_assistant_proposal(client,ctx,1).is_err_and(|e|e==SANDBOX_REQUIRED){
                                return Err("Assistant source application did not refuse".into());
                            }
                            if !self.assistant_model&&!self.capture.take(ctx,"assistant-setup-dark")?{return Ok(());}
                            view.assistant.set_native(true,ctx);self.phase=2;
                        }
                        2 if view.assistant.rendered_setup==Some((true,true,false))=>{
                            if !view.assistant.connect().is_err_and(|e|e==SANDBOX_REQUIRED){
                                return Err("Native direct Connect did not refuse".into());
                            }
                            view.assistant.set_native(false,ctx);self.phase=3;
                        }
                        3 if view.assistant.rendered_setup==Some((false,true,false))=>{
                            view.assistant.close();self.phase=4;
                        }
                        4 if !view.assistant.open&&view.assistant.rendered.is_none()=>{
                            println!("{}",json!({"sandbox_required":true,"direct_connect_refused":true,
                                "native_dock_verified":true,"approval_refused":true,"no_process":true,
                                "source_unchanged":true,"no_cad":true,"panel_closed":true}));
                            self.completed.set(true);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        _=>{}
                    }
                    Ok(())
                })();
                if let Err(error)=result{
                    eprintln!("Assistant admission GUI smoke phase {}: {error}",self.phase);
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
                            let (input, _) = view.capture_model_run()?;
                            let ModelSource::Project { text, imports, .. } = input.source else {
                                return Err("Project Run did not capture the configured imports".into());
                            };
                            if text != "# unsaved model edit" || imports.patterns != ["helpers"]
                                || Path::new(&imports.root) != root.as_path() {
                                return Err("Incorrect project source or import settings".into());
                            }
                            view.explorer_action(ExplorerAction::OpenSource(root.join("helpers/helper.py")), ctx);
                            if view.editor.tab_count() != 3 || !view.editor.contains_dirty_source("# unsaved first tab")
                                || !view.editor.contains_dirty_source("# unsaved model edit") {
                                return Err("Explorer lost an independent dirty source".into());
                            }
                            if !view.project_run_ready().is_err_and(|error| error.contains("project entry script")) {
                                return Err("Run from a non-entry project tab was not refused".into());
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
                            use super::recent::{Kind,Item};
                            let workspace=view.recent.workspace();
                            let files=view.recent.files();
                            if workspace!=[Item{kind:Kind::Project,path:root.join("proj.yml")},Item{kind:Kind::Folder,path:root.clone()}]
                                ||files!=[Item{kind:Kind::File,path:root.join("helpers/helper.py")},Item{kind:Kind::File,path:root.join("model.py")}]
                                {return Err("Recent history order differs from successful opens".into());}
                            view.recent_open(files[1].clone(),ctx);
                            if view.editor.text()!="# unsaved model edit"{return Err("Recent file lost unsaved source".into());}
                            view.recent_open(Item{kind:Kind::Folder,path:root.clone()},ctx);
                            self.phase=9;
                        }
                        9 if !view.explorer.busy()=>{
                            use super::recent::{Kind,Item};
                            if view.recent.workspace().first().map(|item|item.kind)!=Some(Kind::Folder){
                                return Err("Recent folder did not move to top".into());
                            }
                            view.recent_open(Item{kind:Kind::Project,path:root.join("proj.yml")},ctx);
                            self.phase=10;
                        }
                        10 if !view.project.busy()&&!view.explorer.busy()=>{
                            use super::recent::{Recent,Kind};
                            if view.recent.workspace().first().map(|item|item.kind)!=Some(Kind::Project)
                                ||view.editor.text()!="# unsaved model edit"||view.editor.tab_count()!=3||view.editor.dirty_count()!=2{
                                return Err("Recent project did not preserve the editor".into());
                            }
                            let (reopened,warning)=Recent::at(root.join("recent-smoke.json"));
                            if warning.is_some()||reopened.workspace()!=view.recent.workspace()||reopened.files()!=view.recent.files(){
                                return Err("Recent history could not be loaded again".into());
                            }
                            view.recent.clear()?;
                            let (empty,warning)=Recent::at(root.join("recent-smoke.json"));
                            if warning.is_some()||!empty.workspace().is_empty()||!empty.files().is_empty()
                                ||client.pending()||client.state()!=State::Disconnected
                                ||!client.trace().snapshot().is_some_and(|trace|trace.rows.is_empty()){
                                return Err("Recent clear or no-CAD verification failed".into());
                            }
                            if view.editor.tab_count()!=3||view.editor.dirty_count()!=2{
                                return Err("Schema 1 project changed editor tabs".into());
                            }
                            view.workspace_path(WorkspaceDialog::Project,root.join("named/proj.yml"),ctx);
                            self.phase=11;
                        }
                        11 if !view.project.busy()&&!view.explorer.busy()
                            && view.target_rendered.as_deref()==Some("Center")=>{
                            let named=root.join("named");
                            if view.editor.identity()!=Some(named.join("center.py").as_path())
                                ||view.project.targets().iter().map(|t|t.name.as_str()).collect::<Vec<_>>()!=["Center","Edge"]{
                                return Err("Named project default target differs".into());
                            }
                            view.editor.set_text("# unsaved center".into());
                            view.explorer_action(ExplorerAction::OpenSource(named.join("helper.py")),ctx);
                            if view.editor.identity()!=Some(named.join("helper.py").as_path()){
                                return Err("Named project helper did not open".into());
                            }
                            view.editor.set_text("# unsaved named helper".into());
                            if !view.project_run_ready().is_err_and(|e|e.contains("project entry script")){
                                return Err("Direct capture of helper was not refused".into());
                            }
                            view.focus_named_target()?;
                            let (input,source)=view.capture_model_run()?;
                            let ModelSource::Project { imports, .. }=input.source else{return Err("Named project input missing".into());};
                            if imports.entry!="center.py" || source.text()!="# unsaved center"
                                || imports.descriptor!=std::fs::read_to_string(named.join("proj.yml")).map_err(|e|e.to_string())?{
                                return Err("Named target capture differs".into());
                            }
                            view.select_project_target(1)?;
                            self.phase=12;
                        }
                        12 if view.target_rendered.as_deref()==Some("Edge")=>{
                            if view.editor.identity()!=Some(root.join("named/edge.py").as_path()){
                                return Err("Named target did not open expected editor".into());
                            }
                            let (input,_)=view.capture_model_run()?;
                            let ModelSource::Project { imports, .. }=input.source else{return Err("Named Edge input missing".into());};
                            if imports.entry!="edge.py"{return Err("Wrong named Edge capture".into());}
                            view.select_project_target(0)?;
                            self.phase=13;
                        }
                        13 if view.target_rendered.as_deref()==Some("Center")=>{
                            if view.editor.text()!="# unsaved center"
                                ||!view.editor.contains_dirty_source("# unsaved named helper")
                                ||!view.editor.contains_dirty_source("# unsaved first tab")
                                ||!view.editor.contains_dirty_source("# unsaved model edit")
                                ||view.editor.tab_count()!=6||view.editor.dirty_count()!=4
                                ||client.pending()||client.state()!=State::Disconnected
                                ||!client.trace().snapshot().is_some_and(|trace|trace.rows.is_empty()){
                                return Err("Named target selection lost source or issued CAD traffic".into());
                            }
                            view.recent.clear()?;
                            println!("{}", json!({"source_tabs":3,
                                "dirty_tabs":2,"project_saved":true,
                                "project_input_verified":true,"non_entry_refused":true,"refresh_verified":true,"failed_scan_preserved":true,
                                "recent_order_verified":true,"recent_reopen_verified":true,"recent_reload_verified":true,
                                "recent_clear_verified":true,"recent_no_cad":true,
                                "named_targets_verified":true,"named_target_dropdown_rendered":true,
                                "named_dirty_tabs_preserved":true,"named_target_capture_verified":true,
                                "named_no_cad":true,"named_source_tabs":view.editor.tab_count(),
                                "named_dirty_tabs":view.editor.dirty_count()}));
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
            Kind::NamedModel => {
                if self.named_failure_reported {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                let descriptor=self.project_root.as_ref().unwrap().join("proj.yml");
                let result:Result<(),String>=(||{
                    if client.state()==State::Failed{return Err(view.message.clone());}
                    match self.phase{
                        0=>{
                            view.workspace_path(WorkspaceDialog::Project,descriptor,ctx);
                            self.phase=1;
                        }
                        1 if !view.project.busy()&&!view.explorer.busy()=>{
                            if view.project.selected_target()!=0||view.editor.tab_count()!=2
                                ||if self.catalog_model{!view.editor.text().ends_with("# Unsaved catalog entry")}
                                    else{!view.editor.text().contains("width_mm = 80")}{
                                return Err("Named project did not preserve the edited first entry".into());
                            }
                            view.dispatch_workbench(client,WorkbenchCommand::Connect.id(),&json!({}))?;
                            self.phase=2;
                        }
                        2 if client.state()==State::Connected&&!client.pending()=>{
                            self.named_action_started = Some(Instant::now());
                            view.dispatch_workbench(client,WorkbenchCommand::Run.id(),&json!({}))?;
                            self.phase=3;
                        }
                        3 if client.state()==State::Connected&&!client.pending()=>{
                            let result=view.model_result.as_ref().ok_or("First target failed")?;
                            self.parameter_documents.push(parameter_document(result));
                            let snapshot=result.parameters.as_ref().map_err(|e|e.clone())?;
                            let changes:&[(&str,f64)]=if self.catalog_model{
                                &[("size_mm",60.0),("wall_mm",2.0),("base_depth_mm",2.0),("guide_depth_mm",4.0)]
                            }else{&[("width_mm",90.0),("wall_mm",4.0)]};
                            for &(name,value) in changes{view.parameter_draft.set(snapshot,name,value)?;}
                            self.report_named_action(client, "completed");
                            self.named_action_started = Some(Instant::now());
                            view.dispatch_workbench(client,WorkbenchCommand::Apply.id(),&json!({}))?;
                            self.phase=4;
                        }
                        4 if client.state()==State::Connected&&!client.pending()=>{
                            let result=view.model_result.as_ref().ok_or("First target Apply failed")?;
                            if result.applied_parameters.is_none(){return Err("Expected first target Apply".into());}
                            self.report_named_action(client, "completed");
                            self.parameter_documents.push(parameter_document(result));
                            self.history_tab=view.editor.active_id();
                            self.history_source=view.editor.text().to_owned();
                            view.select_project_target(1)?;
                            let trace=client.trace().snapshot().ok_or("Trace busy")?;
                            let snapshot=view.model_result.as_ref().ok_or("Missing retained Apply")?
                                .parameters.as_ref().map_err(|e|e.clone())?;
                            view.parameter_draft.set(snapshot,"wall_mm",5.0)?;
                            let refused=view.dispatch_workbench(client,WorkbenchCommand::Apply.id(),&json!({}))
                                .is_err_and(|e|e.contains("Source changed since Run"));
                            if !refused||client.pending()||client.trace().snapshot().as_ref().map(trace_signature)!=Some(trace_signature(&trace)){
                                return Err("Stale target Apply reached CAD".into());
                            }
                            view.parameter_draft.revert();
                            self.named_action_started = Some(Instant::now());
                            view.dispatch_workbench(client,WorkbenchCommand::Run.id(),&json!({}))?;
                            self.phase=5;
                        }
                        5 if client.state()==State::Connected&&!client.pending()=>{
                            let result=view.model_result.as_ref().ok_or("Second target Run failed")?;
                            if view.project.selected_target()!=1||view.editor.identity()!=Some(view.project.target_path(1)?.as_path())
                                ||view.editor.tab_count()!=3||view.editor.dirty_count()!=2
                                ||!view.editor.contains_dirty_source(&self.history_source)
                                ||!view.editor.contains_dirty_source("# unsaved first tab")
                                ||view.history.records(self.history_tab).count()!=2
                                ||view.history.records(view.editor.active_id()).count()!=1{
                                return Err("Named Run lost target or source history".into());
                            }
                            let trace=client.trace().snapshot().ok_or("Trace busy")?;
                            if (!self.catalog_model&&trace.omitted!=0)||trace.rows.iter().any(|row|row.status!=cbpf_remote_control::ExchangeStatus::Success){
                                return Err("Unexpected named target CAD traffic".into());
                            }
                            self.report_named_action(client, "completed");
                            let second=parameter_document(result);
                            println!("{}",json!({"first":self.parameter_documents[0],"applied":self.parameter_documents[1],"second":second,
                                "stale_apply_refused":true,"dirty_source_preserved":true,"separate_history":true,
                                "source_tabs":view.editor.tab_count(),"dirty_tabs":view.editor.dirty_count(),
                                "active_target":"Edge","catalog_model":self.catalog_model,"trace_omitted":trace.omitted}));
                            self.completed.set(true);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        _=>{}
                    }
                    Ok(())
                })();
                if let Err(error)=result{
                    if !self.named_failure_reported {
                        self.report_named_action(client, "failed");
                        eprintln!("Named model GUI smoke: {error}");
                        self.named_failure_reported = true;
                    }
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
                    0 => { let _=view.dispatch_workbench(client,WorkbenchCommand::Connect.id(),&json!({})); self.phase = 1; }
                    1 if client.state() == State::Connected => {
                        let _=view.dispatch_workbench(client,WorkbenchCommand::Run.id(),&json!({}));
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
                        if view.dispatch_workbench(client,WorkbenchCommand::Apply.id(),&json!({})).is_ok() { self.phase = 5; }
                    }
                    5 if self.parameter_model && client.state() == State::Connected && view.model_result.as_ref().is_some_and(|r|r.applied_parameters.is_some()) => {
                        let result = view.model_result.as_ref().unwrap();
                        self.parameter_documents.push(parameter_document(result));
                        let snapshot = result.parameters.as_ref().unwrap();
                        if view.parameter_draft.dirty() || view.parameter_draft.set(snapshot, "wall_mm", 5.0).is_err() { return; }
                        if view.dispatch_workbench(client,WorkbenchCommand::Apply.id(),&json!({})).is_ok() { self.phase = 6; }
                    }
                    6 if self.parameter_model && client.state() == State::Connected && view.model_result.as_ref().is_some_and(|r|r.applied_parameters.is_some()) => {
                        self.parameter_documents.push(parameter_document(view.model_result.as_ref().unwrap()));
                        self.phase = 15;
                    }
                    15 if self.parameter_model => {
                        match self.mcp.advance(view,client,ctx,true){
                            Ok(Some(observed))=>{
                                self.mcp_observations.push(observed);
                                self.mcp=Default::default();
                                self.phase=7;
                            }
                            Ok(None)=>{},
                            Err(error)=>{
                                eprintln!("MCP Apply observation: {error}");
                                view.local_mcp.stop();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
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
                        if view.dispatch_workbench(client,WorkbenchCommand::Run.id(),&json!({})).is_ok() { self.phase = 12; }
                    }
                    12 if self.parameter_model && !client.pending() && client.state() == State::Connected && view.model_result.is_some() => {
                        let result = view.model_result.as_ref().unwrap();
                        if result.applied_parameters.is_some() { return; }
                        let rerun = parameter_document(result);
                        let mut expected = self.history_documents.clone();
                        if expected.iter().any(|doc| doc["document_id"] == rerun["document_id"]) { return; }
                        expected.push(rerun);
                        let mut records = view.history.records(self.history_tab);
                        let Some(latest) = records.next() else { return; };
                        if latest.kind != super::history::Kind::Run || !view.editor.matches_run(&latest.source) { return; }
                        let actual: Vec<_> = view.history.records(self.history_tab).map(|record| record.result().map(parameter_document)).collect();
                        if actual.len() != 4 || actual.iter().any(Option::is_none)
                            || actual.into_iter().rev().flatten().collect::<Vec<_>>() != expected { return; }
                        view.dock.select(Tab::Parameters);
                        self.phase = 13;
                    }
                    13 if self.parameter_model && view.parameter_rows_rendered == 5 && !client.pending() => {
                        match self.mcp.advance(view,client,ctx,true){
                            Ok(Some(observed))=>{
                                self.mcp_observations.push(observed);
                                self.phase=14;
                            }
                            Ok(None)=>{},
                            Err(error)=>{
                                eprintln!("MCP Run observation: {error}");
                                view.local_mcp.stop();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                    2 | 14 if client.state() == State::Connected && view.model_result.is_some()
                        && elapsed >= Duration::from_millis(250) => {
                        let result = view.model_result.as_ref().unwrap();
                        let Some(trace) = client.trace().snapshot() else { return; };
                        let operations: Vec<_> = trace.rows.iter().map(|row| row.operation.as_str()).collect();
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
                                "parameter_draft_verified": self.parameter_model && self.phase == 14 && !view.parameter_draft.dirty(),
                                "parameter_documents": self.parameter_documents,
                                "run_history_verified": self.parameter_model && self.phase == 14,
                                "run_history_documents": self.history_documents,
                                "rerun_history_verified": self.parameter_model && self.phase == 14,
                                "rerun_document": self.parameter_model.then(|| parameter_document(result)),
                                "mcp_observations":self.mcp_observations,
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
                                "communication": trace.rows.iter().map(|row| json!({"action_id":row.action_id,"action":row.action.label(),"request_id":row.request_id,"operation":row.operation,"status":row.status.label(),"duration_ms":row.elapsed.as_secs_f64()*1000.0})).collect::<Vec<_>>()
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

    fn report_named_action(&self, client: &Client, outcome: &str) {
        if self.catalog_model {
            let trace = client.trace().snapshot();
            eprintln!("I084_CAD_ACTION {}", named_action_evidence(
                self.phase, outcome, self.named_action_started.map(|start| start.elapsed()), trace.as_ref()));
        }
    }
}

/// Report only the bounded communication metadata of the last action.
/// A busy trace is explicitly unavailable rather than an empty success.
fn named_action_evidence(phase: u8, outcome: &str, elapsed: Option<Duration>,
                         trace: Option<&cbpf_remote_control::TraceSnapshot>) -> serde_json::Value {
    let action_id = trace.and_then(|trace| trace.rows.last()).map(|row| row.action_id);
    let rows: Vec<_> = trace.into_iter().flat_map(|trace| trace.rows.iter())
        .filter(|row| Some(row.action_id) == action_id)
        .map(|row| json!({"request_id":row.request_id,"action":row.action.label(),
            "operation":row.operation,"status":row.status.label(),
            "duration_ms":row.elapsed.as_secs_f64()*1000.0})).collect();
    json!({"phase":phase,"outcome":outcome,"action_elapsed_ms":elapsed.map(|time|time.as_secs_f64()*1000.0),
        "trace_available":trace.is_some(),"trace_omitted":trace.map(|trace|trace.omitted),
        "action_id":action_id,"rows":rows})
}

fn parameter_document(result: &crate::model_run::ModelResult) -> serde_json::Value {
    let mut observation=json!({"document_id":result.document_id,"measurement":result.measurement,
        "parameter_observation":result.parameters.as_ref().ok().map(|snapshot|snapshot.observation()),
        "applied_parameters":result.applied_parameters});
    if let Some(value)=result.execution.value["project_import_fingerprint"].as_str(){
        observation["project_import_fingerprint"]=json!(value);
    }
    observation
}

fn trace_signature(trace: &cbpf_remote_control::TraceSnapshot) -> (usize, usize, Option<u64>) {
    (trace.rows.len(), trace.omitted, trace.rows.last().map(|row| row.request_id))
}


#[cfg(test)]
mod tests {
    use super::*;
    use cbpf_remote_control::{Exchange, ExchangeStatus, TraceAction, TraceSnapshot};

    #[test]
    fn named_action_evidence_reports_last_action_only_and_uncertain_status() {
        let row = |action_id, action, request_id, operation: &str, status, ms| Exchange {
            action_id, action, request_id, operation: operation.into(), status,
            elapsed: Duration::from_millis(ms),
        };
        let trace = TraceSnapshot { omitted: 7, rows: vec![
            row(1, TraceAction::Connect, 1, "document.revision", ExchangeStatus::Success, 12),
            row(2, TraceAction::Run, 2, "solid.box", ExchangeStatus::Success, 200),
            row(2, TraceAction::Run, 3, "construct.plane.offset", ExchangeStatus::PossiblySent, 500),
        ] };
        let evidence = named_action_evidence(3, "failed", Some(Duration::from_secs(30)), Some(&trace));
        assert_eq!(evidence, json!({"phase":3,"outcome":"failed","action_elapsed_ms":30000.0,
            "trace_available":true,"trace_omitted":7,"action_id":2,"rows":[
                {"request_id":2,"action":"Run","operation":"solid.box","status":"Success","duration_ms":200.0},
                {"request_id":3,"action":"Run","operation":"construct.plane.offset",
                    "status":"Outcome uncertain","duration_ms":500.0}
            ]}));
    }

    #[test]
    fn named_action_evidence_distinguishes_unavailable_and_empty() {
        let unavailable = named_action_evidence(3, "deadline", None, None);
        assert_eq!(unavailable["trace_available"], false);
        assert_eq!(unavailable["trace_omitted"], serde_json::Value::Null);
        let empty = named_action_evidence(3, "deadline", None, Some(&TraceSnapshot::default()));
        assert_eq!(empty["trace_available"], true);
        assert_eq!(empty["trace_omitted"], 0);
        assert_eq!(empty["rows"], json!([]));
        assert_eq!(empty["action_id"], serde_json::Value::Null);
    }
}
