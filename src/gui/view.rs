//! Connection controls and observed model results.

use super::editor::{Editor, RunSource};
use super::commands::WorkbenchCommand;
use serde_json::{Value,json};
use super::{diagnostics::{Dock, Tab}, explorer::{Action as ExplorerAction, ExplorerPane}, project::{ProjectPane, display_path}, theme};
use crate::connection::{BoxResult, Client, Command, Config, Event, Outcome, Snapshot, State};
use crate::model_run::ModelResult;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use super::history::{History, Kind as RunKind};

// Failed retains both recovery choices. Transitional states show status.
fn connection_actions(state: State) -> (bool, bool) {
    (matches!(state, State::Disconnected | State::Failed),
     matches!(state, State::Connected | State::Failed))
}

// Draw icons with ordinary egui strokes: no font glyph or image dependency.
fn activity_icon(ui: &mut egui::Ui, name: &str, kind: u8, selected: bool, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(34.0, 38.0),
        if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, name));
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, egui::CornerRadius::same(3), ui.visuals().selection.bg_fill);
    } else if enabled && (response.hovered() || response.has_focus()) {
        painter.rect_filled(rect, egui::CornerRadius::same(3), ui.visuals().widgets.hovered.bg_fill);
    }
    let ink = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let stroke = egui::Stroke::new(1.5, ink);
    let point = |x: f32, y: f32| rect.center() + egui::vec2(x, y);
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(points.iter().map(|&(x,y)| point(x,y)).collect(), stroke));
    };
    match kind {
        0 => {
            line(&[(-10.0,-6.0),(-10.0,-9.0),(-3.0,-9.0),(0.0,-6.0),(10.0,-6.0),(10.0,8.0),(-10.0,8.0),(-10.0,-6.0),(10.0,-6.0)]);
        }
        1 => {
            line(&[(-9.0,-5.0),(0.0,-10.0),(9.0,-5.0),(9.0,5.0),(0.0,10.0),(-9.0,5.0),(-9.0,-5.0),(0.0,0.0),(9.0,-5.0)]);
            line(&[(0.0,0.0),(0.0,10.0)]);
        }
        _ => {
            for (y, x) in [(-7.0,-4.0),(0.0,4.0),(7.0,-2.0)] {
                painter.line_segment([point(-10.0,y),point(10.0,y)],stroke);
                painter.circle_filled(point(x,y),2.8,ink);
            }
        }
    }
    response.on_hover_text(name)
}

#[derive(Clone, Copy)]
pub(super) enum WorkspaceDialog { Folder, Project, ImportFolder(Option<usize>) }

enum ProjectAction {
    Open(PathBuf),
    Create(PathBuf),
    Associate { descriptor: PathBuf, source: PathBuf },
    Target(PathBuf),
}

impl ProjectAction {
    fn destination(&self) -> String {
        match self {
            Self::Open(path) => format!("Open project: {}", display_path(path)),
            Self::Create(path) => format!("Create project for: {}", display_path(path)),
            Self::Associate { descriptor, .. } => format!("Associate project: {}", display_path(descriptor)),
            Self::Target(path) => format!("Select target: {}", display_path(path)),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum ProjectDecision { Save, Discard, Cancel }

#[derive(Default)]
pub(super) struct View {
    #[cfg(any(target_os="linux",windows))]
    pub(super) assistant: super::assistant::Setup,
    pub(super) local_mcp: super::local_mcp::LocalMcp,
    pub(super) port: String,
    pub(super) token_file: String,
    pub(super) message: String,
    pub(super) snapshot: Option<Snapshot>,
    pub(super) box_result: Option<BoxResult>,
    pub(super) model_result: Option<Rc<ModelResult>>,
    pub(super) editor: Editor,
    run_source: Option<Rc<RunSource>>,
    pub(super) history: History,
    pub(super) history_rendered: Option<u64>,
    pub(super) parameter_draft: crate::parameters::Draft,
    parameter_filter: super::parameters::Filter,
    pub(super) parameter_rows_rendered: usize,
    parameter_apply_pending: bool,
    pub(super) dock: Dock,
    pub(super) explorer: ExplorerPane,
    pub(super) project: ProjectPane,
    pub(super) target_rendered: Option<String>,
    pub(super) recent: super::recent::Recent,
    recent_folder_pending: bool,
    recent_project_pending: bool,
    source_project_pending: bool,
    project_switch: Option<ProjectAction>,
    project_switch_saving: bool,
    project_switch_error: String,
    #[cfg(not(windows))]
    workspace_prompt: Option<(WorkspaceDialog, String)>,
    pub(super) dark: bool,
    theme_ready: bool,
    pub(super) rendered_panels: u8,
    pub(super) rendered_themes: u8,
    pub(super) observed_palettes: [Option<serde_json::Value>; 2],
    pub(super) rendered_collapsed: bool,
    pending_action: Option<String>,
    about_open: bool,
    pub(super) reference: super::reference::Browser,
    pub(super) manual_connection: bool,
    settings_open: bool,
    close_prompt: bool,
    close_approved: bool,
    tab_close_prompt: Option<u64>,
    #[cfg(not(windows))]
    tab_close_path: String,
    #[cfg(not(windows))]
    path_prompt: Option<(bool, String)>,
}

impl View {
    pub(super) fn load_recent(&mut self){
        let (history,warning)=super::recent::Recent::local();
        self.recent=history;
        if let Some(warning)=warning{self.dock.record("Open Recent",&warning,true);}
    }
    fn recent_record(&mut self,kind:super::recent::Kind,path:&Path){
        if let Err(error)=self.recent.record(kind,path){self.dock.record("Open Recent",&error,true);}
    }
    pub(super) fn recent_open(&mut self,item:super::recent::Item,ctx:&egui::Context){
        use super::recent::Kind;
        match item.kind{
            Kind::File=>match item.path.to_str(){
                Some(path)=>self.open_user_path(false,path,ctx),
                None=>self.dock.record("Open Recent","Non-UTF-8 source path",true),
            },
            Kind::Folder=>self.workspace_path(WorkspaceDialog::Folder,item.path,ctx),
            Kind::Project=>self.workspace_path(WorkspaceDialog::Project,item.path,ctx),
        }
    }
    fn recent_menu(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
        let mut selected=None;
        let mut remove=None;
        let mut clear=false;
        ui.menu_button("Open Recent",|ui|{
            if self.recent.workspace().is_empty()&&self.recent.files().is_empty(){ui.label("No recent items");}
            for (heading,items) in [("Projects and folders",self.recent.workspace()),("Files",self.recent.files())]{
                if items.is_empty(){continue;}
                ui.strong(heading);
                for item in items{
                    ui.horizontal(|ui|{
                        let path=item.path.display().to_string();
                        let label=if path.chars().count()>90{
                            let end=path.chars().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect::<String>();
                            format!("{}…{end}",path.chars().take(24).collect::<String>())
                        }else{path.clone()};
                        let kind=match item.kind{super::recent::Kind::Project=>"Project",super::recent::Kind::Folder=>"Folder",super::recent::Kind::File=>"File"};
                        if ui.button(format!("{kind}: {label}")).on_hover_text(path).clicked(){selected=Some(item.clone());ui.close();}
                        if ui.small_button("×").on_hover_text("Remove from recent items").clicked(){remove=Some(item.clone());}
                    });
                }
                ui.separator();
            }
            clear=ui.button("Clear Recently Opened").clicked();
        });
        if let Some(item)=selected{self.recent_open(item,ctx);}
        let result=if clear{self.recent.clear()}else if let Some(item)=remove{self.recent.remove(&item)}else{Ok(())};
        if let Err(error)=result{self.dock.record("Open Recent",&error,true);}
    }
    /// Dispatch the same workbench action for the UI and executable checks.
    /// No external caller is authorized by this internal method.
    pub(super) fn dispatch_workbench(&mut self, client:&mut Client, name:&str, args:&Value)
        -> Result<Value,String> {
        let command = WorkbenchCommand::parse(name,args)?;
        match command {
            WorkbenchCommand::Commands => return Ok(WorkbenchCommand::catalogue()),
            WorkbenchCommand::ConnectionStatus => return Ok(json!({
                "state":match client.state() {
                    State::Disconnected=>"disconnected",State::Connecting=>"connecting",
                    State::Connected=>"connected",State::Checking=>"checking",
                    State::Modeling=>"modeling",State::Disconnecting=>"disconnecting",
                    State::Failed=>"failed",
                },
                "pending_action_id":client.pending_id(),
                "observation":if client.state()==State::Connected&&!client.pending(){
                    self.snapshot.as_ref().map(|snapshot|json!({
                        "document_id":snapshot.document_id(),"revision":snapshot.revision(),
                        "document_count":snapshot.document_count(),"stable":snapshot.stable()
                    }))
                }else{None},
            })),
            WorkbenchCommand::Communication => {
                let trace=client.trace().snapshot().ok_or("Communication snapshot busy")?;
                return Ok(json!({"omitted":trace.omitted,"exchanges":trace.rows.iter().map(|row|json!({
                    "action_id":row.action_id,"action":row.action.label(),"request_id":row.request_id,"operation":row.operation,
                    "status":row.status.label(),"duration_ms":row.elapsed.as_secs_f64()*1000.0
                })).collect::<Vec<_>>()}));
            }
            WorkbenchCommand::Parameters | WorkbenchCommand::RunResult => {
                if !self.run_source.as_ref().is_some_and(|source|self.editor.matches_run(source)) {
                    return Err("No result for the current source revision".into());
                }
                let result=self.model_result.as_ref().ok_or("No retained model result")?;
                return if command==WorkbenchCommand::Parameters {
                    Ok(result.parameters.as_ref().map_err(|_|"No confirmed parameters")?.observation())
                } else {
                    Ok(json!({"document_id":result.document_id,"measurement":result.measurement,
                        "parameters_available":result.parameters.is_ok(),"native_calls":result.native_calls,
                        "duration_ms":result.elapsed.as_secs_f64()*1000.0}))
                };
            }
            _ => {}
        }
        if client.pending() || self.close_approved || self.close_prompt || self.project.busy() || self.project_switch.is_some() {
            return Err("Finish the pending workbench action first".into());
        }
        // The local connection settings panel may initiate connection actions.
        // An external grant must enforce its own modal and authority checks.
        if self.parameter_draft.dirty() && command != WorkbenchCommand::Apply {
            self.dock.select(Tab::Parameters);
            return Err("Revert pending parameter edits before changing the CAD context".into());
        }
        let available=match command {
            WorkbenchCommand::Connect=>matches!(client.state(),State::Disconnected|State::Failed),
            WorkbenchCommand::Disconnect=>matches!(client.state(),State::Connected|State::Failed),
            _=>client.state()==State::Connected,
        };
        if !available { return Err("Command not allowed in current connection state".into()); }
        self.message.clear();
        match command {
            WorkbenchCommand::Connect => self.connect(client),
            WorkbenchCommand::Check => self.submit(client,Command::Check),
            WorkbenchCommand::Disconnect => self.submit(client,Command::Disconnect),
            WorkbenchCommand::Run => {
                if !self.can_edit(client) || client.state()!=State::Connected
                    || self.editor.text().trim().is_empty() {
                    return Err("Run requires an idle connected workbench and nonempty source".into());
                }
                self.run_model(client);
            }
            WorkbenchCommand::Apply => {
                if !self.apply_parameters(client) {
                    return Err(if self.message.is_empty() {"Apply is not available".into()} else {self.message.clone()});
                }
            }
            _ => unreachable!("read commands handled above"),
        }
        client.pending_id().map(|id|json!({"action_id":id,"status":"submitted"}))
            .ok_or_else(|| if self.message.is_empty() {"Action was not submitted".into()} else {self.message.clone()})
    }

    fn local_command(&mut self,client:&mut Client,command:WorkbenchCommand) {
        if let Err(error)=self.dispatch_workbench(client,command.id(),&json!({})) {
            // Existing action handlers already record their own failure.
            if self.message != error {
                self.message=error;
                self.dock.record(command.id(),&self.message,true);
            }
        }
    }

    pub(super) fn config(&self) -> Result<Config, &'static str> {
        let port = self.port.trim().parse::<u16>().ok().filter(|port| *port != 0)
            .ok_or("Enter a port between 1 and 65535")?;
        if self.token_file.trim().is_empty() {
            return Err("Enter the token-file path");
        }
        Ok(Config { port, token_file: PathBuf::from(&self.token_file) })
    }

    pub(super) fn connect(&mut self, client: &mut Client) {
        if self.parameter_draft.dirty() { self.dock.select(Tab::Parameters); return; }
        let config = if self.manual_connection { self.config().map_err(str::to_owned) }
            else { crate::connection::discover() };
        match config {
            Ok(config) => {
                self.snapshot = None;
                self.box_result = None;
                self.model_result = None;
                self.submit(client, Command::Connect(config));
            }
            Err(error) => { self.message = error.into(); self.dock.record("Connect", &self.message, true); }
        }
    }

    pub(super) fn submit(&mut self, client: &mut Client, command: Command) {
        if self.parameter_draft.dirty() {
            self.message = "Revert pending parameter edits before changing the CAD context".into();
            self.dock.record("Parameters", &self.message, true);
            self.dock.select(Tab::Parameters);
            return;
        }
        let action = match &command { Command::Connect(_) => "Connect", Command::Check => "Check", Command::CreateBox => "Create box", Command::RunModel(_) => "Run", Command::ApplyParameters(_, _) => "Apply parameters", Command::Disconnect => "Disconnect" };
        self.message = match client.submit(command) {
            Ok(id) => {
                self.pending_action = Some(format!("{action} #{id}"));
                self.dock.record(self.pending_action.as_deref().unwrap(), "Submitted", false);
                self.run_source = None;
                self.model_result = None;
                String::new()
            }
            Err(error) => { self.dock.record(action, &error.to_string(), true); error.to_string() },
        };
    }

    pub(super) fn create_box(&mut self, client: &mut Client) {
        if self.parameter_draft.dirty() { self.dock.select(Tab::Parameters); return; }
        if client.state() == State::Connected {
            self.box_result = None;
            self.model_result = None;
            self.submit(client, Command::CreateBox);
        }
    }

    pub(super) fn run_model(&mut self, client: &mut Client) {
        if client.state() != State::Connected { return; }
        if self.parameter_draft.dirty() { self.dock.select(Tab::Parameters); return; }
        if let Err(error) = self.project_run_ready() {
            self.message = error;
            self.dock.record("Run", &self.message, true);
            return;
        }
        match self.editor.capture_run() {
            Ok((input, source)) => {
                match client.submit(Command::RunModel(input)) {
                    Ok(id) => {
                        let action = format!("Run #{id} — {}", self.editor.run_description(&source));
                        self.dock.record(&action, "Submitted", false);
                        self.pending_action = Some(action);
                        self.dock.select(Tab::Output);
                        self.box_result = None;
                        self.model_result = None;
                        let source = Rc::new(source);
                        self.history.start(id, source.clone(), RunKind::Run, Default::default());
                        self.run_source = Some(source);
                        self.message.clear();
                    }
                    Err(error) => { self.message = error.to_string(); self.dock.record("Run", &self.message, true); },
                }
            }
            Err(error) => { self.message = error; self.dock.record("Run", &self.message, true); },
        }
    }

    pub(super) fn apply_parameters(&mut self, client: &mut Client) -> bool {
        if client.state() != State::Connected || client.pending() || self.modal_open() { return false; }
        let prepared = (|| {
            self.project_run_ready()?;
            if !self.run_source.as_ref().is_some_and(|source| self.editor.matches_run(source)) {
                return Err("Source changed since Run".to_owned());
            }
            let snapshot = self.model_result.as_ref().and_then(|r| r.parameters.as_ref().ok())
                .ok_or("No confirmed parameter snapshot")?;
            let edit = self.parameter_draft.prepare(snapshot)?;
            let (input, _) = self.editor.capture_run()?;
            Ok::<_, String>((input, edit))
        })();
        let result = prepared.and_then(|(input, edit)| client.submit(Command::ApplyParameters(input, edit))
            .map_err(|error| error.to_string()));
        match result {
            Ok(id) => {
                let action = format!("Apply parameters #{id}");
                self.dock.record(&action, "Submitted for a new CAD tab", false);
                self.pending_action = Some(action);
                self.parameter_apply_pending = true;
                if let Some(source) = &self.run_source {
                    self.history.start(id, source.clone(), RunKind::Apply, self.parameter_draft.pending().clone());
                }
                self.message.clear();
                true
            }
            Err(error) => {
                self.message = error;
                self.dock.record("Apply parameters", &self.message, true);
                self.dock.select(Tab::Parameters);
                false
            }
        }
    }

    pub(super) fn apply(&mut self, event: Event) {
        let action = self.pending_action.take().unwrap_or_else(|| format!("Action #{}", event.id));
        let applying = std::mem::take(&mut self.parameter_apply_pending);
        let failed_apply = applying && matches!(&event.outcome, Outcome::Failed(_));
        if !failed_apply {
            self.model_result = None;
            self.parameter_draft.revert();
            self.parameter_rows_rendered = 0;
        }
        match event.outcome {
            Outcome::Connected(snapshot) | Outcome::Checked(snapshot) => {
                self.dock.record(&action, &format!("Document {}, revision {}, {} open documents", snapshot.document_id(), snapshot.revision(), snapshot.document_count()), false);
                self.snapshot = Some(snapshot);
                self.box_result = None;
                self.message.clear();
            }
            Outcome::BoxCreated(result) => {
                self.snapshot = None;
                self.dock.record(&action, &format!("Created document {}: {:.3} mm³", result.document_id, result.volume_mm3()), false);
                self.box_result = Some(result);
                self.message.clear();
            }
            Outcome::ModelExecuted(result) => {
                self.snapshot = None;
                self.box_result = None;
                self.dock.record(&action, &format!("Created document {}, {} measured bodies, {:.0} ms", result.document_id, result.measurement["body_count"], result.elapsed.as_secs_f64()*1000.0), false);
                if !result.execution.diagnostic.is_empty() { self.dock.record(&action, &result.execution.diagnostic, false); }
                if let Err(error) = &result.parameters {
                    self.message = format!("Model created; parameter read failed: {error}");
                    self.dock.record(&action, &self.message, true);
                } else {
                    self.message.clear();
                }
                if let Some(applied) = &result.applied_parameters {
                    self.dock.record(&action, &format!("Confirmed parameter changes: {}", applied["changes"]), false);
                    self.dock.select(Tab::Parameters);
                }
                let result = Rc::new(result);
                self.history.succeed(event.id, result.clone());
                self.model_result = Some(result);
            }
            Outcome::BoxFailed(error) => {
                self.snapshot = None;
                self.box_result = None;
                self.message = error.to_string();
                self.dock.record(&action, &self.message, true);
            }
            Outcome::Disconnected => {
                self.dock.record(&action, "Disconnected", false);
                self.snapshot = None;
                self.box_result = None;
                self.message.clear();
            }
            Outcome::Failed(error) => {
                self.history.fail(event.id, &error);
                self.snapshot = None;
                self.box_result = None;
                self.message = error;
                self.dock.record(&action, &self.message, true);
                if failed_apply {
                    self.message.push_str("\nPending edits were not confirmed. Revert pending before reconnecting.");
                    self.dock.record(&action, "Pending edits retained", false);
                    self.dock.select(Tab::Parameters);
                }
            }
        }
    }

    fn file_action(&mut self, save: bool, ctx: &egui::Context) {
        #[cfg(windows)]
        {
            match super::windows::choose_model(save, self.editor.path()) {
                Ok(Some(path)) => self.open_user_path(save, &path, ctx),
                Ok(None) => {},
                Err(error) => { self.editor.notice = error; self.dock.record("File dialog", &self.editor.notice, true); },
            }
        }
        #[cfg(not(windows))]
        {
            let _ = ctx;
            self.path_prompt = Some((save, self.editor.path().to_owned()));
        }
    }

    /// Ordinary Open edits text; only Python source opens associate a project.
    fn open_user_path(&mut self, save: bool, path: &str, ctx: &egui::Context) {
        if self.project_switch.is_some() || self.project.busy() { return; }
        self.use_path(save, path);
        if save || !self.editor.notice.is_empty() { return; }
        self.associate_active_source(ctx);
    }

    pub(super) fn select_source_tab(&mut self, id: u64, ctx: &egui::Context) -> Result<(), String> {
        if self.project_switch.is_some() || self.project.busy() { return Err("Finish the pending project action first".into()); }
        if self.parameter_draft.dirty() { return Err("Apply or revert pending parameters before changing source".into()); }
        self.editor.select(id)?;
        self.associate_active_source(ctx);
        Ok(())
    }

    fn associate_active_source(&mut self, ctx: &egui::Context) {
        if !self.editor.is_model() { return; }
        let Some(source) = self.editor.identity().map(Path::to_owned) else { return; };
        if source.extension().and_then(|ext| ext.to_str()) != Some("py") { return; }
        match self.project_descriptor() {
            Ok(Some(descriptor)) => self.request_project_action(ProjectAction::Associate { descriptor, source }, ctx),
            Ok(None) => {},
            Err(error) => self.dock.record("Associate project", &error, true),
        }
    }

    fn use_path(&mut self, save: bool, path: &str) {
        self.editor.notice = if save { self.save_text_path(path) }
            else { self.editor.open_path(path) }.err().unwrap_or_default();
        if !save && self.editor.notice.is_empty(){
            if let Some(path)=self.editor.identity().map(Path::to_owned){
                self.recent_record(super::recent::Kind::File,&path);
            }
        }
        self.file_feedback(if save { "Save As" } else { "Open" });
    }

    fn guard_text_save(&self, path: &str) -> Result<(), String> {
        if self.project.dirty() && Path::new(path).canonicalize().ok().as_deref() == self.project.path() {
            return Err("Save or revert the graphical project draft before saving proj.yml".into());
        }
        Ok(())
    }

    fn reload_saved_text(&mut self, path: &str) {
        if let Ok(path) = Path::new(path).canonicalize() {
            if let Err(error) = self.project.reload_text(&path) {
                self.dock.record("Reload project settings", &error, true);
            }
        }
    }

    fn save_text_path(&mut self, path: &str) -> Result<(), String> {
        self.guard_text_save(path)?;
        self.editor.save_path(path)?;
        self.reload_saved_text(path);
        Ok(())
    }

    fn save(&mut self, ctx: &egui::Context) {
        if self.editor.path().is_empty() {
            self.file_action(true, ctx);
        } else {
            let path = self.editor.path().to_owned();
            self.editor.notice = self.save_text_path(&path).err().unwrap_or_default();
            self.file_feedback("Save");
        }
    }

    fn new_file(&mut self) {
        self.editor.notice = self.editor.new_buffer().err().unwrap_or_default();
        self.file_feedback("New");
    }

    fn close_file(&mut self, ctx: &egui::Context) {
        self.request_tab_close(self.editor.active_id(), ctx);
    }

    fn request_tab_close(&mut self, id: u64, ctx: &egui::Context) {
        match self.editor.tab_details(id) {
            Some((_, _, true)) => {
                self.tab_close_prompt = Some(id);
                #[cfg(not(windows))]
                { self.tab_close_path.clear(); }
                self.editor.notice.clear();
            }
            Some(_) => self.finish_tab_close(id, false, ctx),
            None => {}
        }
    }

    fn finish_tab_close(&mut self, id: u64, discard: bool, ctx: &egui::Context) {
        let previous = self.editor.active_id();
        self.editor.notice = self.editor.close_tab(id, discard).err().unwrap_or_default();
        if self.editor.notice.is_empty() {
            self.tab_close_prompt = None;
            if self.editor.active_id() != previous { self.associate_active_source(ctx); }
        }
        self.file_feedback("Close tab");
    }

    fn save_and_close_tab(&mut self, id: u64, path: &str, ctx: &egui::Context) {
        match self.guard_text_save(path).and_then(|_| self.editor.save_tab(id, path)) {
            Ok(()) => { self.reload_saved_text(path); self.finish_tab_close(id, false, ctx); }
            Err(error) => {
                self.editor.notice = error;
                self.file_feedback("Save");
            }
        }
    }

    fn draw_tab_close_prompt(&mut self, ctx: &egui::Context) {
        let Some(id) = self.tab_close_prompt else { return; };
        let Some((label, path, _)) = self.editor.tab_details(id) else {
            self.tab_close_prompt = None;
            return;
        };
        let mut save = false;
        let mut discard = false;
        let mut cancel = false;
        egui::Window::new("Close source tab?")
            .id(egui::Id::new("close-source-tab"))
            .collapsible(false).resizable(false).show(ctx, |ui| {
                ui.label(format!("Save changes to {label} before closing?"));
                #[cfg(not(windows))]
                if path.is_empty() {
                    ui.label("New Python filename");
                    ui.text_edit_singleline(&mut self.tab_close_path);
                }
                if !self.editor.notice.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.editor.notice);
                }
                ui.horizontal(|ui| {
                    save = ui.button("Save").clicked();
                    discard = ui.button("Discard").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
        if cancel {
            self.tab_close_prompt = None;
            self.editor.notice.clear();
        } else if discard {
            self.finish_tab_close(id, true, ctx);
        } else if save {
            if !path.is_empty() {
                self.save_and_close_tab(id, &path, ctx);
            } else {
                #[cfg(windows)]
                match super::windows::choose_model(true, "") {
                    Ok(Some(path)) => self.save_and_close_tab(id, &path, ctx),
                    Ok(None) => {}
                    Err(error) => {
                        self.editor.notice = error;
                        self.file_feedback("Save As");
                    }
                }
                #[cfg(not(windows))]
                {
                    let path = self.tab_close_path.trim().to_owned();
                    if path.is_empty() || PathBuf::from(&path).exists() {
                        self.editor.notice = "Choose a new Python filename".into();
                    } else {
                        self.save_and_close_tab(id, &path, ctx);
                    }
                }
            }
        }
    }

    /// Route menu and automated acceptance actions to the selected editor.
    pub(super) fn clipboard_action(&self, ctx: &egui::Context, action: egui::ViewportCommand) {
        ctx.memory_mut(|memory| memory.request_focus(self.editor.widget_id()));
        ctx.send_viewport_cmd(action);
    }

    pub(super) fn set_dark(&mut self, ctx: &egui::Context, dark: bool) {
        self.dark = dark;
        self.theme_ready = true;
        theme::apply(ctx, dark);
    }

    fn file_feedback(&mut self, action: &str) {
        if self.editor.notice.is_empty() { self.dock.record(action, "Completed", false); }
        else { self.dock.record(action, &self.editor.notice, true); }
    }

    fn project_descriptor(&self) -> Result<Option<PathBuf>, String> {
        let Some(source) = self.editor.identity() else { return Ok(None); };
        // Prefer the nearest descriptor, including a nested project, over a
        // loaded ancestor. Keep the loaded descriptor as a fail-closed fallback
        // if it disappeared from disk.
        let loaded = self.project.path().filter(|path| path.parent().is_some_and(|root| source.starts_with(root)));
        let boundary = self.explorer.root().filter(|root| source.starts_with(root))
            .or_else(|| loaded.and_then(Path::parent));
        Ok(crate::project::associated(source, boundary)?.or_else(|| loaded.map(Path::to_owned)))
    }

    pub(super) fn select_project_target(&mut self,index:usize)->Result<(),String>{
        if self.parameter_draft.dirty(){return Err("Apply or revert pending parameters before changing target".into());}
        if self.project.path().is_some_and(|path| self.editor.dirty_file(path)) {
            return Err("Save or discard the YAML editor draft before selecting a target".into());
        }
        let path=self.project.target_path(index)?;
        let path=path.to_str().ok_or("Non-UTF-8 target path")?;
        self.use_path(false,path);
        if !self.editor.notice.is_empty(){return Err(self.editor.notice.clone());}
        self.project.commit_target(index);
        Ok(())
    }

    fn draw_project_target(&mut self,ui:&mut egui::Ui,enabled:bool){
        self.target_rendered=None;
        if self.project.targets().is_empty(){return;}
        let Some(root)=self.project.path().and_then(Path::parent)else{return;};
        let in_project=self.editor.identity().is_some_and(|path|path.starts_with(root));
        let current=self.project.selected_target();
        self.target_rendered=Some(self.project.targets()[current].name.clone());
        let mut selected=None;
        ui.add_enabled_ui(enabled,|ui|{
            egui::ComboBox::from_id_salt("project-target")
                .selected_text(format!("{}: {}",if in_project{"Target"}else{"Project target"},self.project.targets()[current].name))
                .show_ui(ui,|ui|{
                    for (index,target) in self.project.targets().iter().enumerate(){
                        if ui.selectable_label(index==current,&target.name).on_hover_text(&target.entry).clicked(){
                            selected=Some(index);
                            ui.close();
                        }
                    }
                }).response.on_hover_text("Select a model entry; no model is run. Named target execution is not yet available.");
        });
        if let Some(selected)=selected.filter(|index| *index != current) {
            match self.project.saved_target_source(selected) {
                Ok(source) => self.request_project_action(ProjectAction::Target(source), &ui.ctx().clone()),
                Err(error) => self.dock.record("Project target", &error, true),
            }
        }
    }

    pub(super) fn project_run_ready(&self) -> Result<(), String> {
        if !self.editor.is_model() { return Err("Select a Python model before Run".into()); }
        if self.project_switch.is_some() || self.project.busy() { return Err("Finish the pending project action before Run".into()); }
        let Some(path) = self.project_descriptor()? else { return Ok(()); };
        if self.editor.dirty_file(&path) { return Err("Save or discard the YAML editor draft before Run".into()); }
        if self.project.dirty() {
            return Err("Save or revert the project settings before Run".into());
        }
        let project = crate::project::Project::load(&path)?;
        if self.project.path() != Some(path.as_path()) { return Err("Activate the associated project before Run".into()); }
        if project.settings.schema==2 {
            return Err("Named project target execution awaits project import and source admission integration; no model was run".into());
        }
        if !project.settings.import_paths.is_empty() {
            return Err("Project import execution is not yet supported; no model was run".into());
        }
        let source = self.editor.identity().ok_or("Project entry has no saved source identity")?;
        if project.entry()?.as_path() != source { return Err("Select the project entry script before Run".into()); }
        Ok(())
    }

    fn workspace_feedback(&mut self, action: &str, result: Result<(), String>) {
        match result {
            Ok(()) => self.dock.record(action, "Completed", false),
            Err(error) => self.dock.record(action, &error, true),
        }
    }

    fn request_project_action(&mut self, action: ProjectAction, ctx: &egui::Context) {
        if self.project_switch.is_some() || self.project.busy() { return; }
        let needs_decision = match &action {
            ProjectAction::Associate { descriptor, source } => self.project.association_needs_decision(descriptor, source),
            _ => self.project.dirty(),
        };
        if needs_decision {
            self.project_switch = Some(action);
            self.project_switch_error.clear();
        } else {
            self.perform_project_action(action, ctx);
        }
    }

    fn perform_project_action(&mut self, action: ProjectAction, ctx: &egui::Context) {
        let result = match action {
            ProjectAction::Open(path) => {
                let result = self.project.open(path, true, ctx);
                if result.is_ok() { self.recent_project_pending = true; }
                result
            }
            ProjectAction::Create(source) => self.project.create(source, ctx),
            ProjectAction::Associate { descriptor, source } => {
                self.project.associate_source(descriptor, source, ctx).map(|started| {
                    if started { self.source_project_pending = true; }
                })
            }
            ProjectAction::Target(source) => {
                match self.project.saved_target_index(&source) {
                    Some(index) => self.select_project_target(index),
                    None => Err("The requested target no longer exists in the saved project".into()),
                }
            }
        };
        if let Err(error) = result { self.dock.record("Project action", &error, true); }
    }

    pub(super) fn project_switch_pending(&self) -> bool { self.project_switch.is_some() }

    pub(super) fn decide_project_switch(&mut self, decision: ProjectDecision, ctx: &egui::Context) {
        if self.project_switch.is_none() || self.project.busy() || self.project_switch_saving { return; }
        self.project_switch_error.clear();
        match decision {
            ProjectDecision::Cancel => { self.project_switch = None; }
            ProjectDecision::Discard => {
                self.project.revert();
                if let Some(action) = self.project_switch.take() { self.perform_project_action(action, ctx); }
            }
            ProjectDecision::Save if self.project.path().is_some_and(|path| self.editor.dirty_file(path)) => {
                self.project_switch_error = "Save or discard the YAML editor draft first; Cancel returns to the editor".into();
            }
            ProjectDecision::Save => match self.project.save(ctx) {
                Ok(()) => self.project_switch_saving = true,
                Err(error) => self.project_switch_error = error,
            },
        }
    }

    fn draw_project_switch(&mut self, ctx: &egui::Context) {
        let Some(action) = &self.project_switch else { return; };
        let destination = action.destination();
        let mut decision = None;
        let id = egui::Id::new("project-switch-decision");
        egui::Modal::new(id)
            .area(egui::Modal::default_area(id).fade_in(false))
            .show(ctx, |ui| {
                ui.set_max_width(480.0);
                ui.heading("Save project settings?");
                ui.label("The current project has unsaved settings.");
                if let Some(path) = self.project.path() {
                    ui.add(egui::Label::new(display_path(path)).wrap());
                }
                ui.separator();
                ui.add(egui::Label::new(&destination).wrap());
                if !self.project_switch_error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.project_switch_error);
                }
                if self.project_switch_saving { ui.spinner(); }
                ui.add_enabled_ui(!self.project.busy() && !self.project_switch_saving, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() { decision = Some(ProjectDecision::Save); }
                        if ui.button("Discard").clicked() { decision = Some(ProjectDecision::Discard); }
                        if ui.button("Cancel").clicked() { decision = Some(ProjectDecision::Cancel); }
                    });
                });
            });
        if let Some(decision) = decision { self.decide_project_switch(decision, ctx); }
    }

    pub(super) fn workspace_path(&mut self, dialog: WorkspaceDialog, path: PathBuf, ctx: &egui::Context) {
        if self.project_switch.is_some() || self.project.busy() { return; }
        let result = match dialog {
            WorkspaceDialog::Folder => {
                let result=self.explorer.start(path,ctx);
                if result.is_ok(){self.recent_folder_pending=true;}
                result
            },
            WorkspaceDialog::Project => {
                self.request_project_action(ProjectAction::Open(path), ctx);
                Ok(())
            },
            WorkspaceDialog::ImportFolder(index) => self.project.set_folder(index, &path),
        };
        if let Err(error) = result { self.dock.record("Workspace", &error, true); }
    }

    fn workspace_dialog(&mut self, dialog: WorkspaceDialog, ctx: &egui::Context) {
        #[cfg(windows)]
        {
            let selected = match dialog {
                WorkspaceDialog::Project => super::windows::choose_project().map(|path| path.map(PathBuf::from)),
                _ => super::windows::choose_folder(),
            };
            match selected {
                Ok(Some(path)) => self.workspace_path(dialog, path, ctx),
                Ok(None) => {},
                Err(error) => self.dock.record("Workspace dialog", &error, true),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = ctx;
            self.workspace_prompt = Some((dialog, String::new()));
        }
    }

    fn create_project(&mut self, ctx: &egui::Context) {
        if self.editor.path().is_empty() || !self.editor.is_model() {
            self.dock.record("Create project", "Save the Python file before creating a project", true);
        } else {
            self.request_project_action(ProjectAction::Create(PathBuf::from(self.editor.path())), ctx);
        }
    }

    pub(super) fn toggle_explorer(&mut self) {
        self.explorer.visible = !self.explorer.visible || self.project.visible;
        self.project.visible = false;
    }

    pub(super) fn open_project_settings(&mut self, ctx: &egui::Context) {
        self.explorer.visible = false;
        self.project.visible = true;
        if self.project.path().is_some() { return; }
        let result = match self.project_descriptor() {
            Ok(Some(path)) => self.project.open(path, false, ctx),
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        };
        if let Err(error) = result { self.dock.record("Project settings", &error, true); }
    }

    fn poll_workspace(&mut self, ctx: &egui::Context) {
        if let Some(result) = self.explorer.poll() {
            if std::mem::take(&mut self.recent_folder_pending)&&result.is_ok(){
                if let Some(path)=self.explorer.root().map(Path::to_owned){
                    self.recent_record(super::recent::Kind::Folder,&path);
                }
            }
            self.workspace_feedback("Explorer scan", result);
        }
        if let Some(result) = self.project.poll() {
            if result.is_ok() {
                if let Some((path, source)) = self.project.saved_source() { self.editor.refresh_clean_file(path, source); }
            }
            if std::mem::take(&mut self.project_switch_saving) {
                match result {
                    Ok(_) => {
                        self.project_switch_error.clear();
                        let action = self.project_switch.take();
                        if !self.close_prompt && !self.close_approved {
                            if let Some(action) = action { self.perform_project_action(action, ctx); }
                        }
                    }
                    Err(error) => {
                        self.dock.record("Save project settings", &error, true);
                        self.project_switch_error = error;
                    }
                }
                return;
            }
            let recent=std::mem::take(&mut self.recent_project_pending);
            let associated=std::mem::take(&mut self.source_project_pending);
            match result {
                Ok(entry) => {
                    self.dock.record("Project", "Descriptor loaded or saved", false);
                    if recent{
                        if let Some(path)=self.project.path().map(Path::to_owned){
                            self.recent_record(super::recent::Kind::Project,&path);
                        }
                    }
                    if !associated {
                        if let Some(folder) = self.project.path().and_then(Path::parent).map(Path::to_owned) {
                            if !self.explorer.busy() {
                                let root = self.explorer.root().filter(|root| folder.starts_with(root)).map(Path::to_owned).unwrap_or(folder);
                                let result = self.explorer.start(root, ctx);
                                if let Err(error) = result { self.dock.record("Explorer scan", &error, true); }
                            }
                        }
                    }
                    if !self.close_prompt && !self.close_approved {
                        if let Some(path) = entry {
                            if let Some(path) = path.to_str() { self.use_path(false, path); }
                            else { self.dock.record("Open project entry", "Non-UTF-8 path", true); }
                        }
                    }
                }
                Err(error) => self.dock.record("Project", &error, true),
            }
        }
    }

    pub(super) fn explorer_action(&mut self, action: ExplorerAction, ctx: &egui::Context) {
        match action {
            ExplorerAction::OpenFolder => self.workspace_dialog(WorkspaceDialog::Folder, ctx),
            ExplorerAction::Refresh => {
                if let Some(root) = self.explorer.root().map(Path::to_owned) {
                    let result = self.explorer.start(root, ctx);
                    if let Err(error) = result { self.dock.record("Explorer refresh", &error, true); }
                }
            }
            ExplorerAction::OpenSource(path) => {
                match self.explorer.source_path(&path).and_then(|path| path.to_str().map(str::to_owned).ok_or("Non-UTF-8 source path".into())) {
                    Ok(path) => self.open_user_path(false, &path, ctx),
                    Err(error) => self.dock.record("Open source", &error, true),
                }
            }
            ExplorerAction::OpenProject(path) => {
                match self.explorer.project_path(&path) {
                    Ok(path) => self.request_project_action(ProjectAction::Open(path), ctx),
                    Err(error) => self.dock.record("Open project", &error, true),
                }
            }
        }
    }

    fn modal_open(&self) -> bool {
        #[cfg(not(windows))]
        if self.path_prompt.is_some() || self.workspace_prompt.is_some() { return true; }
        self.close_prompt || self.settings_open || self.tab_close_prompt.is_some() || self.project_switch.is_some()
    }

    #[cfg(any(target_os="linux",windows))]
    pub(super) fn add_run_result_to_assistant(&mut self,id:u64)->Result<(),String>{
        self.assistant.add_run_result(&self.history,&self.editor,id)
    }

    #[cfg(any(target_os="linux",windows))]
    pub(super) fn apply_assistant_proposal(&mut self, client: &Client, ctx: &egui::Context, id: u64) -> Result<(), String> {
        if !self.can_edit(client) || self.close_approved {
            return Err("Finish the pending workbench action before applying source.".into());
        }
        crate::assistant::connection::require_containment()?;
        let (capture,replacement)=self.assistant.take_approved(&self.editor,id)?;
        self.editor.replace_captured_source(ctx,&capture,replacement)?;
        self.message="Assistant source applied to editor; not saved or run.".into();
        self.dock.record("Assistant proposal",&self.message,false);
        Ok(())
    }

    // The executable's deterministic GUI check drives the actual approval owner
    // under existing local guards. No CAD commands or agent authority are added.
    #[cfg(any(target_os="linux",windows))]
    pub(super) fn fixture_check_approval_guards(&mut self, client:&Client, ctx:&egui::Context, id:u64)->Result<(),String>{
        if !self.can_edit(client){return Err("Expected idle workbench before guard checks".into());}
        let before=self.editor.capture_source();
        let replacement=self.assistant.proposal_text(&self.editor).ok_or("Missing proposal")?.1.to_owned();
        self.settings_open=true;
        let modal=self.apply_assistant_proposal(client,ctx,id);
        self.settings_open=false;
        if !modal.is_err_and(|e|e.contains("pending workbench action"))||!self.editor.matches_run(&before)
            ||self.assistant.approval_id(&self.editor)!=Some(id){
            return Err("Modal approval guard did not preserve the source and proposal".into());
        }
        let revision=serde_json::json!({"document_id":"guard-fixture","revision":1});
        let table=serde_json::json!({"count":1,"cycles":[],"parameters":[{
            "name":"width","expression":"10 mm","unit":"mm","display_value":10,
            "source":"user","error":null,"comment":"","favorite":false,"uses":[],"used_by":[]
        }]});
        let observed=crate::parameters::Snapshot::from_observation("guard-fixture",&revision,table,&revision)?;
        self.parameter_draft.set(&observed,"width",20.0)?;
        let pending=self.apply_assistant_proposal(client,ctx,id);
        let draft_preserved=self.parameter_draft.pending().get("width")==Some(&20.0);
        self.parameter_draft.revert();
        if !pending.is_err_and(|e|e.contains("pending workbench action"))||!draft_preserved
            ||!self.editor.matches_run(&before)||self.assistant.approval_id(&self.editor)!=Some(id)
            ||self.assistant.proposal_text(&self.editor).map(|(_,text,current)|(text,current))!=Some((replacement.as_str(),true)){
            return Err("Parameter-draft approval guard did not preserve pending work".into());
        }
        Ok(())
    }

    fn can_edit(&self, client: &Client) -> bool {
        !self.modal_open() && !client.pending() && !self.project.busy() && !self.parameter_draft.dirty()
    }

    pub(super) fn draw(&mut self, root: &mut egui::Ui, client: &mut Client, checking: bool) {
        let ctx = root.ctx().clone();
        self.poll_workspace(&ctx);
        if !self.theme_ready { theme::apply(&ctx, self.dark); self.theme_ready = true; }
        self.rendered_themes |= if ctx.global_style().visuals.dark_mode { 2 } else { 1 };
        if let Some(trace) = client.trace().snapshot() { self.dock.trace = trace; }
        if !checking && !self.close_approved && ctx.input(|i| i.viewport().close_requested())
            && (self.editor.any_dirty() || self.project.dirty() || self.parameter_draft.dirty() || self.project.busy() || client.pending()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_prompt = true;
        }

        // Revoke before any new external dispatch when the workbench is closing.
        if self.close_approved || self.close_prompt || ctx.input(|i|i.viewport().close_requested()) {
            self.local_mcp.stop();
        }
        let mut local_mcp=std::mem::take(&mut self.local_mcp);
        local_mcp.poll(&ctx,|name,args|{
            if self.close_approved || self.close_prompt || self.modal_open() || self.project.busy() {
                return Err("Workbench is busy".into());
            }
            self.dispatch_workbench(client,name,args)
        });
        self.local_mcp=local_mcp;

        if self.can_edit(client) {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) { self.new_file(); }
            else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) { self.file_action(false, &ctx); }
            else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::S)) { self.file_action(true, &ctx); }
            else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) { self.save(&ctx); }
            else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::W)) { self.close_file(&ctx); }
        }

        let bar_frame = theme::bar_frame(root.style(), self.dark);
        egui::Panel::top("workbench-toolbar").resizable(false).frame(bar_frame).show(root, |ui| {
            if checking && ui.visuals().dark_mode == self.dark {
                self.observed_palettes[usize::from(self.dark)] = Some(theme::observe(ui, &bar_frame, self.dark));
            }
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    ui.add_enabled_ui(self.can_edit(client), |ui| {
                        if ui.add(egui::Button::new("New").shortcut_text("Ctrl+N")).clicked() { ui.close(); self.new_file(); }
                        if ui.add(egui::Button::new("Open…").shortcut_text("Ctrl+O")).clicked() { ui.close(); self.file_action(false, &ctx); }
                        if ui.add_enabled(!self.explorer.busy(), egui::Button::new("Open Folder…")).clicked() { ui.close(); self.workspace_dialog(WorkspaceDialog::Folder, &ctx); }
                        if ui.button("Open Project…").clicked() { ui.close(); self.workspace_dialog(WorkspaceDialog::Project, &ctx); }
                        self.recent_menu(ui,&ctx);
                        if ui.add_enabled(!self.editor.path().is_empty(), egui::Button::new("Create Project…")).clicked() { ui.close(); self.create_project(&ctx); }
                        if ui.add(egui::Button::new("Save").shortcut_text("Ctrl+S")).clicked() { ui.close(); self.save(&ctx); }
                        if ui.add(egui::Button::new("Save As…").shortcut_text("Ctrl+Shift+S")).clicked() { ui.close(); self.file_action(true, &ctx); }
                        if ui.add_enabled(self.editor.dirty(), egui::Button::new("Discard changes")).clicked() {
                            self.editor.discard(); self.editor.notice.clear(); ui.close();
                        }
                        if ui.add(egui::Button::new("Close tab").shortcut_text("Ctrl+W")).clicked() { ui.close(); self.close_file(&ctx); }
                    });
                    if ui.button("Exit").clicked() { ui.close(); ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                });
                ui.menu_button("Edit", |ui| {
                    for (label,shortcut,redo) in [("Undo","Ctrl+Z",false),("Redo","Ctrl+Y",true)] {
                        if ui.add_enabled(self.can_edit(client)&&self.editor.history_available(&ctx,redo),egui::Button::new(label).shortcut_text(shortcut)).clicked(){
                            ui.close();self.editor.history_action(&ctx,redo);
                        }
                    }
                    ui.separator();
                    for (label, shortcut, action) in [("Cut", "Ctrl+X", egui::ViewportCommand::RequestCut), ("Copy", "Ctrl+C", egui::ViewportCommand::RequestCopy), ("Paste", "Ctrl+V", egui::ViewportCommand::RequestPaste)] {
                        if ui.add_enabled(self.can_edit(client), egui::Button::new(label).shortcut_text(shortcut)).clicked() {
                            ui.close();
                            self.clipboard_action(&ctx, action);
                        }
                    }
                });
                ui.menu_button("View", |ui| {
                    #[cfg(any(target_os="linux",windows))]
                    if ui.button("Assistant…").clicked() { self.assistant.open(); ui.close(); }
                    if ui.add_enabled(self.project_switch.is_none(), egui::Button::new("Toggle Explorer")).clicked() { self.toggle_explorer(); ui.close(); }
                    if ui.add_enabled(self.can_edit(client), egui::Button::new("Project Settings…")).clicked() { self.open_project_settings(&ctx); ui.close(); }
                    for (label, tab) in [("Problems", Tab::Problems), ("Output", Tab::Output), ("Communication", Tab::Communication), ("Parameters", Tab::Parameters), ("Runs", Tab::Runs)] {
                        if ui.button(label).clicked() { self.dock.select(tab); ui.close(); }
                    }
                    if ui.button(if self.dock.expanded { "Collapse diagnostics" } else { "Expand diagnostics" }).clicked() {
                        self.dock.expanded = !self.dock.expanded; ui.close();
                    }
                });
                ui.menu_button("Tools", |ui| {
                    let label=if self.local_mcp.active(){"Local MCP (enabled)…"}else{"Local MCP…"};
                    if !checking && ui.button(label).clicked(){self.local_mcp.open=true;ui.close();}
                    if ui.add_enabled(!self.modal_open(), egui::Button::new("Connection settings…")).clicked() {
                        self.settings_open = true; ui.close();
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("CBPF API reference…").clicked() { self.reference.open(); ui.close(); }
                    if ui.button("About…").clicked() { self.about_open = true; ui.close(); }
                });
                ui.separator();
                if ui.button(if self.dark { "Light" } else { "Dark" }).clicked() {
                    self.set_dark(&ctx, !self.dark);
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_enabled_ui(self.can_edit(client), |ui| {
                    if ui.add(theme::secondary_button("New")).on_hover_text("New source (Ctrl+N)").clicked() { self.new_file(); }
                    if ui.add(theme::secondary_button("Open…")).on_hover_text("Open source (Ctrl+O)").clicked() { self.file_action(false, &ctx); }
                    if ui.add(theme::secondary_button("Save")).on_hover_text("Save source (Ctrl+S)").clicked() { self.save(&ctx); }
                });
                ui.separator();
                let state = client.state();
                let (connect, disconnect) = connection_actions(state);
                if connect && ui.add_enabled(!self.modal_open(), theme::secondary_button("Connect")).clicked() {
                    self.local_command(client, WorkbenchCommand::Connect);
                }
                if disconnect && ui.add_enabled(!self.modal_open(), theme::secondary_button("Disconnect")).clicked() {
                    self.local_command(client, WorkbenchCommand::Disconnect);
                }
                if !connect && !disconnect { ui.small(format!("{state:?}…")); }
                self.draw_project_target(ui,self.can_edit(client));
                let run = self.can_edit(client) && state == State::Connected && self.editor.is_model() && !self.editor.text().trim().is_empty();
                let button = if run {
                    let (fill, ink) = theme::run_colors(self.dark);
                    egui::Button::new(egui::RichText::new("Run").color(ink)).fill(fill)
                } else { theme::secondary_button("Run") };
                if ui.add_enabled(run, button).clicked() {
                    self.local_command(client, WorkbenchCommand::Run);
                }
                if ui.add_enabled(!self.modal_open(), theme::secondary_button("Settings…")).clicked() { self.settings_open = true; }
            });
        });

        let bar_frame = theme::bar_frame(root.style(), self.dark);
        egui::Panel::bottom("status").resizable(false).frame(bar_frame).show(root, |ui| {
            if checking && ui.visuals().dark_mode == self.dark {
                if let Some(observed) = &mut self.observed_palettes[usize::from(self.dark)] {
                    let color = bar_frame.fill;
                    observed["status_bar"] = serde_json::Value::String(format!("#{:02X}{:02X}{:02X}",color.r(),color.g(),color.b()));
                }
            }
            ui.horizontal(|ui| {
                let state = client.state();
                if client.pending() { ui.spinner(); }
                else if state == State::Connected { ui.colored_label(theme::connected_color(self.dark), "●"); }
                ui.label(format!("{state:?}"));
                if self.parameter_draft.dirty() {
                    if ui.button(format!("{} pending parameter edits", self.parameter_draft.pending().len())).clicked() {
                        self.dock.select(Tab::Parameters);
                    }
                }
                ui.separator();
                if ui.add(theme::secondary_button(format!("Problems ({})", self.dock.problem_count()))).clicked() { self.dock.select(Tab::Problems); }
            });
        });
        let active = self.editor.identity().map(Path::to_owned);
        let can_edit = self.can_edit(client);
        egui::Panel::left("activity-bar").resizable(false).exact_size(48.0).show(root, |ui| {
            if activity_icon(ui, "Explorer", 0, self.explorer.visible && !self.project.visible, self.project_switch.is_none()).clicked() {
                self.toggle_explorer();
            }
            if activity_icon(ui, "Project", 1, self.project.visible, self.project_switch.is_none() && !self.project.busy()).clicked() {
                if self.project.visible { self.project.visible = false; }
                else { self.open_project_settings(&ctx); }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                if activity_icon(ui, "Connection settings", 2, self.settings_open, !self.modal_open()).clicked() {
                    self.settings_open = true;
                }
            });
        });
        if self.project.visible {
            use super::project::PaneAction;
            let text_dirty = self.project.path().is_some_and(|path| self.editor.dirty_file(path));
            match self.project.draw(root, can_edit, text_dirty) {
                Ok(Some(PaneAction::Browse(index))) => self.workspace_dialog(WorkspaceDialog::ImportFolder(index), &ctx),
                Ok(Some(PaneAction::OpenText(path))) => {
                    if let Some(path) = path.to_str() { self.open_user_path(false, path, &ctx); }
                    else { self.dock.record("Open proj.yml", "Non-UTF-8 path", true); }
                }
                Ok(Some(PaneAction::SelectTarget(index))) => match self.project.saved_target_source(index) {
                    Ok(source) => self.request_project_action(ProjectAction::Target(source), &ctx),
                    Err(error) => self.dock.record("Project target", &error, true),
                },
                Ok(None) => {},
                Err(error) => self.dock.record("Project settings", &error, true),
            }
        } else if let Some(action) = self.explorer.draw(root, active.as_deref(), can_edit) {
            self.explorer_action(action, &ctx);
        }
        let expanded = self.dock.expanded;
        let maximum=(root.available_height()-150.0).max(155.0);
        let height=self.dock.height(maximum);
        egui::Panel::bottom("diagnostics").resizable(false).exact_size(height).show(root, |ui| {
            self.dock.grip(ui,maximum);
            self.dock.header(ui);
            if !expanded || !self.dock.expanded { self.rendered_collapsed = true; return; }
            if !matches!(self.dock.selected, Tab::Parameters | Tab::Runs) { self.rendered_panels |= 1 << (self.dock.selected as u8); }
            if self.dock.selected == Tab::Runs {
                #[cfg(any(target_os="linux",windows))]
                let assistant_ready=self.assistant.context_ready();
                #[cfg(not(any(target_os="linux",windows)))]
                let assistant_ready=false;
                let (rendered,attachment)=egui::ScrollArea::both().id_salt("run-history-scroll").show(ui, |ui|
                    self.history.draw(ui,&self.editor,&self.dock.trace,assistant_ready)).inner;
                self.history_rendered=rendered;
                #[cfg(any(target_os="linux",windows))]
                if let Some(id)=attachment{
                    if let Err(error)=self.add_run_result_to_assistant(id){self.dock.record("Assistant Run result",&error,true);}
                }
                return;
            }
            if self.dock.selected == Tab::Parameters {
                let enabled = client.state() == State::Connected && !client.pending() && !self.modal_open()
                    && self.run_source.as_ref().is_some_and(|source| self.editor.matches_run(source));
                let mut apply = false;
                egui::ScrollArea::both().id_salt("parameter-scroll").show(ui, |ui| {
                    if !self.message.is_empty() { ui.label(&self.message); }
                    let (rows, requested) = match self.model_result.as_ref().map(|r| &r.parameters) {
                        Some(Ok(snapshot)) => super::parameters::draw(ui, snapshot, &mut self.parameter_draft,
                            &mut self.parameter_filter, enabled, client.pending()),
                        Some(Err(error)) => { ui.label(format!("Parameter observation unavailable: {error}")); (0, false) },
                        None => { ui.label("Run a model to inspect its confirmed parameters."); (0, false) },
                    };
                    self.parameter_rows_rendered = rows;
                    apply = requested;
                });
                if apply { self.local_command(client,WorkbenchCommand::Apply); }
                return;
            }
            ui.horizontal(|ui| {
                if ui.add(theme::secondary_button("Copy")).clicked() {
                    let text = match self.dock.selected {
                        Tab::Problems => self.dock.problem_text(),
                        Tab::Output => self.dock.output_text(),
                        Tab::Communication => self.dock.communication_text(),
                        Tab::Parameters | Tab::Runs => String::new(),
                    };
                    ctx.copy_text(text);
                }
                if ui.add(theme::secondary_button("Clear")).clicked() {
                    if self.dock.selected == Tab::Communication {
                        if client.trace().clear() { self.dock.trace = Default::default(); }
                    } else { self.dock.clear_local(); }
                }
            });
            egui::ScrollArea::both().id_salt(("diagnostics-scroll", self.dock.selected as u8)).show(ui, |ui| {
                match self.dock.selected {
                    Tab::Problems => {
                        ui.label("Recorded action failures. Automatic syntax validation is not enabled.");
                        if self.dock.problem_count() == 0 { ui.label("No recorded problems."); }
                        else { ui.colored_label(ui.visuals().error_fg_color, self.dock.problem_text()); }
                    }
                    Tab::Output => { self.draw_output(ui, client); ui.separator(); ui.label(self.dock.output_text()); }
                    Tab::Communication => self.dock.draw_communication(ui),
                    Tab::Parameters | Tab::Runs => {},
                }
            });
        });
        #[cfg(any(target_os="linux",windows))]
        if let Some(id) = self.reference.show(&ctx, self.assistant.context_ready()) {
            let _ = self.assistant.add_reference(&id);
        }
        #[cfg(not(any(target_os="linux",windows)))]
        let _ = self.reference.show(&ctx, false);
        let mcp_blocked=self.modal_open()||self.close_approved||client.pending()||self.project.busy()||checking;
        self.local_mcp.draw(&ctx,mcp_blocked);
        if self.about_open {
            egui::Window::new("About CBPF Remote").open(&mut self.about_open).collapsible(false).show(&ctx, |ui| {
                ui.label(format!("CBPF Remote {}", env!("CARGO_PKG_VERSION")));
                ui.label("Embedded RustPython and CBPF · SolidCraft desktop");
                ui.label("Trusted local source — not a sandbox");
            });
        }
        #[cfg(any(target_os="linux",windows))]
        let approval={let can_edit=self.can_edit(client)&&!self.close_approved;self.assistant.show(root,&ctx,&self.editor,&self.history,can_edit)};
        let mut tab_action = None;
        egui::CentralPanel::default().show(root, |ui| {
            if checking && ui.visuals().dark_mode == self.dark {
                if let Some(observed) = &mut self.observed_palettes[usize::from(self.dark)] {
                    for (role, color) in [("panel",ui.visuals().panel_fill),("editor",ui.visuals().text_edit_bg_color())] {
                        observed[role] = serde_json::Value::String(format!("#{:02X}{:02X}{:02X}",color.r(),color.g(),color.b()));
                    }
                }
            }
            tab_action = ui.add_enabled_ui(self.can_edit(client), |ui| self.editor.draw_source(ui)).inner;
        });
        if self.can_edit(client) {
            match tab_action {
                Some(super::editor::TabAction::Select(id)) => {
                    if let Err(error) = self.select_source_tab(id, &ctx) { self.dock.record("Select tab", &error, true); }
                }
                Some(super::editor::TabAction::Close(id)) => self.request_tab_close(id, &ctx),
                None => {}
            }
        }
        if !self.close_prompt && !client.pending() && !self.project.busy() {
            self.draw_tab_close_prompt(&ctx);
        }
        if !self.close_prompt && !client.pending() { self.draw_project_switch(&ctx); }

        #[cfg(not(windows))]
        if let Some((dialog, mut path)) = self.workspace_prompt.take() {
            let mut open = true;
            let mut accepted = false;
            egui::Window::new("Select workspace path").id(egui::Id::new("workspace-path-dialog"))
                .open(&mut open).collapsible(false).show(&ctx, |ui| {
                    ui.label(match dialog { WorkspaceDialog::Project => "Enter the full proj.yml filename", _ => "Enter the folder path" });
                    ui.text_edit_singleline(&mut path);
                    accepted = ui.add_enabled(!client.pending() && !self.close_prompt && !path.trim().is_empty(), egui::Button::new("Open")).clicked();
                });
            if accepted { self.workspace_path(dialog, PathBuf::from(path), &ctx); }
            else if open { self.workspace_prompt = Some((dialog, path)); }
        }
        if self.settings_open {
            let mut open = true;
            egui::Window::new("Connection settings").id(egui::Id::new("remote-settings"))
                .open(&mut open).collapsible(false).show(&ctx, |ui| {
                    ui.add_enabled_ui(!self.close_prompt, |ui| self.draw_connection(ui, client));
                    ui.separator();
                    ui.label("Bundled RustPython and CBPF");
                    ui.label("Trusted local source — not a sandbox");
                });
            self.settings_open = open;
        }
        #[cfg(not(windows))]
        if let Some((save, mut path)) = self.path_prompt.take() {
            let mut open = true;
            let mut accepted = false;
            egui::Window::new(if save { "Save model as" } else { "Open model" })
                .id(egui::Id::new("model-path-dialog")).open(&mut open).collapsible(false)
                .show(&ctx, |ui| {
                    ui.label(if save { "Enter the full filename" } else { "Enter a Python or YAML filename" });
                    ui.text_edit_singleline(&mut path);
                    accepted = ui.add_enabled(!self.close_prompt && !client.pending() && !path.trim().is_empty(),
                        egui::Button::new(if save { "Save" } else { "Open" })).clicked();
                });
            if accepted {
                if save && PathBuf::from(&path).exists() && path != self.editor.path() {
                    self.editor.notice = "Choose a new filename; use Save for the current file".into();
                    self.file_feedback("Save As");
                } else { self.open_user_path(save, &path, &ctx); }
            } else if open { self.path_prompt = Some((save, path)); }
        }
        #[cfg(any(target_os="linux",windows))]
        if let Some(id)=approval {
            if let Err(error)=self.apply_assistant_proposal(client,&ctx,id){
                self.message=error;
                self.dock.record("Assistant proposal",&self.message,true);
            }
        }
        if self.close_prompt {
            egui::Window::new("Close CBPF Remote?").collapsible(false).resizable(false)
                .show(&ctx, |ui| {
                    if client.pending() || self.project.busy() {
                        ui.label("An operation is running. Wait for it to finish before closing.");
                    } else {
                        let dirty = self.editor.any_dirty() || self.project.dirty() || self.parameter_draft.dirty();
                        ui.label(if dirty { "One or more source tabs, project settings or parameter drafts contain unsaved changes." } else { "The CAD operation has finished." });
                        if ui.button(if dirty { "Discard and close" } else { "Close" }).clicked() {
                            self.close_approved = true;
                            self.close_prompt = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    if ui.button("Cancel").clicked() { self.close_prompt = false; }
                });
        }
    }

    fn draw_connection(&mut self, ui: &mut egui::Ui, client: &mut Client) {
        ui.heading("SolidCraft connection");
        let state = client.state();
        let editable = matches!(state, State::Disconnected | State::Failed);
        ui.add_enabled_ui(editable, |ui| {
            ui.checkbox(&mut self.manual_connection, "Manual connection (advanced)");
            if self.manual_connection {
                ui.label("Control port");
                ui.text_edit_singleline(&mut self.port);
                ui.label("Token-file path");
                ui.text_edit_singleline(&mut self.token_file);
            } else {
                ui.label("Automatic local session discovery");
            }
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(editable, egui::Button::new("Connect")).clicked() {
                self.local_command(client,WorkbenchCommand::Connect);
            }
            if ui.add_enabled(state == State::Connected, egui::Button::new("Check")).clicked() {
                self.local_command(client,WorkbenchCommand::Check);
            }
            if ui.add_enabled(matches!(state, State::Connected | State::Failed),
                              egui::Button::new("Disconnect")).clicked() {
                self.local_command(client,WorkbenchCommand::Disconnect);
            }
        });
    }

    fn draw_output(&self, ui: &mut egui::Ui, client: &Client) {
        let status = match client.state() {
            State::Disconnected => "Disconnected",
            State::Connecting => "Connecting",
            State::Connected => "Connected (last check succeeded)",
            State::Checking => "Checking",
            State::Modeling => "Executing CAD command",
            State::Disconnecting => "Disconnecting",
            State::Failed => "Failed",
        };
        ui.label(status);
        if let Some(source) = &self.run_source {
            ui.label(self.editor.run_description(source));
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        if let Some(snapshot) = &self.snapshot {
            ui.label(format!("Document: {}", snapshot.document_id()));
            ui.label(format!("Revision: {}", snapshot.revision()));
            ui.label(format!("Open documents: {}", snapshot.document_count()));
            if !snapshot.stable() {
                ui.label("Document changed during read");
            }
        }
        if let Some(result) = &self.box_result {
            ui.label(format!("Created document: {}", result.document_id));
            let [x, y, z] = result.dimensions_mm();
            ui.label(format!("Measured box: {x:.3} × {y:.3} × {z:.3} mm"));
            ui.label(format!("Volume: {:.3} mm³", result.volume_mm3()));
            ui.label("The new tab is open and unsaved. Check to refresh document state.");
        }
        if let Some(result) = &self.model_result {
            ui.label(format!("Created document: {}", result.document_id));
            ui.label(format!("Source evaluation bodies: {}", result.execution.value["bodies"]));
            if let Some(applied) = &result.applied_parameters { ui.label(format!("Confirmed changes: {}", applied["changes"])); }
            ui.label(format!("Measured bodies: {}", result.measurement["body_count"]));
            ui.label(format!("Model run: {:.0} ms", result.elapsed.as_secs_f64() * 1000.0));
            if !result.execution.diagnostic.is_empty() {
                ui.label(&result.execution.diagnostic);
            }
            ui.label("The new tab is open and unsaved.");
        }
    }
}

#[cfg(test)]
mod close_tests {
    use super::*;

    #[test]
    fn connection_toolbar_shows_only_applicable_actions() {
        for (state, expected) in [
            (State::Disconnected, (true, false)), (State::Connected, (false, true)),
            (State::Failed, (true, true)), (State::Connecting, (false, false)),
            (State::Checking, (false, false)), (State::Modeling, (false, false)),
            (State::Disconnecting, (false, false)),
        ] { assert_eq!(connection_actions(state), expected); }
    }

    #[test]
    fn dirty_close_prompt_cancel_and_discard_preserve_the_other_tab() {
        let ctx = egui::Context::default();
        let mut view = View::default();
        let first = view.editor.active_id();
        view.editor.set_text("dirty first".into());
        view.editor.new_buffer().unwrap();
        let active = view.editor.active_id();
        view.editor.set_text("dirty active".into());
        view.request_tab_close(first, &ctx);
        assert!(view.modal_open());
        assert_eq!(view.tab_close_prompt, Some(first));
        assert_eq!(view.editor.active_id(), active);
        assert_eq!(view.editor.tab_count(), 2);
        // Cancelling the modal performs no editor mutation.
        view.tab_close_prompt = None;
        assert!(view.editor.contains_dirty_source("dirty first"));
        assert!(!view.modal_open());
        view.request_tab_close(first, &ctx);
        view.finish_tab_close(first, true, &ctx);
        assert!(view.tab_close_prompt.is_none());
        assert_eq!(view.editor.active_id(), active);
        assert_eq!(view.editor.text(), "dirty active");
        assert!(view.editor.dirty());
        assert_eq!(view.editor.tab_count(), 1);
    }
}

#[cfg(test)]
mod project_target_tests{
    use super::*;
    #[test]
    fn selection_retains_unsaved_entry_and_helper_and_refuses_run_until_integration(){
        let dir=tempfile::tempdir().unwrap();
        let root=dir.path().canonicalize().unwrap();
        for folder in ["center","edge"]{
            std::fs::create_dir(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join("model.py"),"# saved model").unwrap();
        }
        std::fs::write(root.join("helper.py"),"# saved helper").unwrap();
        let descriptor=root.join("proj.yml");
        std::fs::write(&descriptor,"schema: 2\nimport_paths: ['.']\ntargets:\n  - {name: Center, entry: center/model.py}\n  - {name: Edge, entry: edge/model.py}\n").unwrap();
        let ctx=egui::Context::default();
        let mut view=View::default();
        view.workspace_path(WorkspaceDialog::Project,descriptor.clone(),&ctx);
        let start=std::time::Instant::now();
        while view.project.busy()||view.explorer.busy(){
            view.poll_workspace(&ctx);
            assert!(start.elapsed()<std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!view.project.visible);
        assert!(!view.project.dirty());
        assert_eq!(view.project.selected_target(),0);
        assert_eq!(view.editor.identity(),Some(root.join("center/model.py").as_path()));
        view.editor.set_text("# unsaved center".into());
        view.use_path(false,root.join("helper.py").to_str().unwrap());
        view.editor.set_text("# unsaved helper".into());
        assert_eq!(view.project_descriptor().unwrap(),Some(descriptor.clone()));
        assert!(view.project_run_ready().unwrap_err().contains("Named project target"));
        view.select_project_target(1).unwrap();
        assert_eq!(view.editor.identity(),Some(root.join("edge/model.py").as_path()));
        assert_eq!(view.project.selected_target(),1);
        view.select_project_target(0).unwrap();
        assert_eq!(view.editor.text(),"# unsaved center");
        assert!(view.editor.contains_dirty_source("# unsaved helper"));
        assert_eq!(view.editor.dirty_count(),2);
        assert!(view.select_project_target(99).is_err());
        assert_eq!(view.project.selected_target(),0);
        let original=std::fs::read_to_string(&descriptor).unwrap();
        std::fs::write(&descriptor,format!("# external change\n{original}")).unwrap();
        assert!(view.select_project_target(1).unwrap_err().contains("changed on disk"));
        std::fs::write(&descriptor,original).unwrap();
        view.project.set_folder(None,&root).unwrap();
        assert!(view.select_project_target(1).is_err());
        assert_eq!(view.editor.text(),"# unsaved center");
        assert_eq!(std::fs::read_to_string(root.join("center/model.py")).unwrap(),"# saved model");
        assert_eq!(std::fs::read_to_string(root.join("helper.py")).unwrap(),"# saved helper");
    }
}

#[cfg(test)]
mod recent_tests {
    use super::*;
    use super::super::recent::{Recent,Kind,Item};
    fn settle(view:&mut View,ctx:&egui::Context){
        let start=std::time::Instant::now();
        while view.explorer.busy()||view.project.busy(){
            view.poll_workspace(ctx);
            assert!(start.elapsed()<std::time::Duration::from_secs(5),"Workspace operation did not complete");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn recent_reopens_ordinary_items_without_losing_dirty_work(){
        let dir=tempfile::tempdir().unwrap();
        let root=dir.path().canonicalize().unwrap();
        let first=root.join("first");
        let second=root.join("second");
        for folder in [&first,&second]{
            std::fs::create_dir(folder).unwrap();
            std::fs::write(folder.join("model.py"),"# saved").unwrap();
            std::fs::write(folder.join("proj.yml"),"schema: 1\nentry: model.py\n").unwrap();
        }
        let history=root.join("recent.json");
        let ctx=egui::Context::default();
        let mut view=View::default();
        view.recent=Recent::at(history.clone()).0;
        view.workspace_path(WorkspaceDialog::Folder,first.clone(),&ctx);
        settle(&mut view,&ctx);
        view.workspace_path(WorkspaceDialog::Project,first.join("proj.yml"),&ctx);
        settle(&mut view,&ctx);
        let source=first.join("model.py");
        assert_eq!(view.editor.identity(),Some(source.as_path()));
        view.editor.set_text("# unsaved first model".into());
        view.workspace_path(WorkspaceDialog::Project,second.join("proj.yml"),&ctx);
        settle(&mut view,&ctx);
        assert!(view.editor.contains_dirty_source("# unsaved first model"));
        assert_eq!(view.recent.workspace()[0].path,second.join("proj.yml"));
        let item=Item{kind:Kind::File,path:source.clone()};
        view.recent_open(item.clone(),&ctx);
        settle(&mut view,&ctx);
        assert_eq!(view.editor.text(),"# unsaved first model");
        assert_eq!(view.recent.files()[0],item);
        view.recent_open(Item{kind:Kind::Folder,path:first.clone()},&ctx);
        settle(&mut view,&ctx);
        assert_eq!(view.explorer.root(),Some(first.as_path()));
        assert_eq!(view.recent.workspace()[0].kind,Kind::Folder);
        view.recent_open(Item{kind:Kind::Project,path:first.join("proj.yml")},&ctx);
        settle(&mut view,&ctx);
        assert_eq!(view.editor.text(),"# unsaved first model");
        assert_eq!(view.recent.workspace()[0].kind,Kind::Project);
        view.project.set_folder(None,&first).unwrap();
        assert!(view.project.dirty());
        let before=view.recent.workspace().to_vec();
        view.recent_open(Item{kind:Kind::Project,path:second.join("proj.yml")},&ctx);
        settle(&mut view,&ctx);
        assert!(view.project.dirty());
        assert_eq!(view.project.path(),Some(first.join("proj.yml").as_path()));
        assert_eq!(view.recent.workspace(),before);
        assert!(view.project_switch.is_some());
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        let files=view.recent.files().to_vec();
        view.recent_open(Item{kind:Kind::File,path:root.join("missing.py")},&ctx);
        assert!(!view.editor.notice.is_empty());
        assert_eq!(view.recent.files(),files);
        assert_eq!(std::fs::read_to_string(source).unwrap(),"# saved");
        let (reopened,warning)=Recent::at(history);
        assert!(warning.is_none());
        assert_eq!(reopened.files(),view.recent.files());
        assert_eq!(reopened.workspace(),view.recent.workspace());
    }
}

#[cfg(test)]
mod source_project_association_tests {
    use super::*;
    use super::super::recent::{Item, Kind};

    fn settle(view: &mut View, ctx: &egui::Context) {
        let start = std::time::Instant::now();
        while view.explorer.busy() || view.project.busy() {
            view.poll_workspace(ctx);
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn write_project(root: &Path, descriptor: &str, entries: &[&str]) {
        std::fs::create_dir_all(root).unwrap();
        std::fs::write(root.join("proj.yml"), descriptor).unwrap();
        for entry in entries {
            let path = root.join(entry);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "# saved").unwrap();
        }
    }

    #[test]
    fn ordinary_open_routes_project_and_selects_exact_target_without_execution() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let single = root.join("single");
        let multi = root.join("multi");
        let single_yaml = "schema: 1\nentry: model.py\n";
        let multi_yaml = "schema: 2\ntargets:\n  - {name: Center, entry: center/model.py}\n  - {name: Edge, entry: edge/model.py}\n";
        write_project(&single, single_yaml, &["model.py"]);
        write_project(&multi, multi_yaml, &["center/model.py", "edge/model.py", "helper.py"]);
        let standalone = root.join("standalone.py");
        std::fs::write(&standalone, "# saved standalone").unwrap();
        let ctx = egui::Context::default();
        let mut view = View::default();

        view.open_user_path(false, standalone.to_str().unwrap(), &ctx);
        assert!(view.project.path().is_none());
        assert!(!view.project.busy());
        view.editor.set_text("# unsaved standalone".into());

        let model = single.join("model.py");
        view.open_user_path(false, model.to_str().unwrap(), &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(single.join("proj.yml").as_path()));
        assert_eq!(view.editor.identity(), Some(model.as_path()));
        assert!(!view.project.visible);
        assert!(!view.project.dirty());
        assert!(view.explorer.root().is_none());

        view.workspace_path(WorkspaceDialog::Folder, root.clone(), &ctx);
        settle(&mut view, &ctx);
        let edge = multi.join("edge/model.py");
        view.explorer_action(ExplorerAction::OpenSource(edge.clone()), &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(multi.join("proj.yml").as_path()));
        assert_eq!(view.editor.identity(), Some(edge.as_path()));
        assert_eq!(view.project.selected_target(), 1);
        assert_eq!(view.explorer.root(), Some(root.as_path()));
        assert!(!view.project.visible);
        assert!(!view.project.dirty());
        view.editor.set_text("# unsaved edge".into());

        let helper = multi.join("helper.py");
        view.explorer_action(ExplorerAction::OpenSource(helper.clone()), &ctx);
        assert!(!view.project.busy());
        assert_eq!(view.editor.identity(), Some(helper.as_path()));
        assert_eq!(view.project.selected_target(), 1);
        view.editor.set_text("# unsaved helper".into());

        let center = multi.join("center/model.py");
        view.recent_open(Item { kind: Kind::File, path: center.clone() }, &ctx);
        assert!(!view.project.busy());
        assert_eq!(view.project.selected_target(), 0);
        view.recent_open(Item { kind: Kind::File, path: edge.clone() }, &ctx);
        assert_eq!(view.project.selected_target(), 1);
        assert_eq!(view.editor.text(), "# unsaved edge");

        // A genuine unsaved project draft blocks switching target or project,
        // but does not lose the source tab or silently rewrite YAML.
        view.project.set_folder(None, &multi).unwrap();
        view.open_user_path(false, center.to_str().unwrap(), &ctx);
        assert_eq!(view.editor.identity(), Some(center.as_path()));
        assert_eq!(view.project.selected_target(), 1);
        assert!(view.project.dirty());
        assert!(view.project_switch.is_some());
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        view.open_user_path(false, model.to_str().unwrap(), &ctx);
        assert_eq!(view.project.path(), Some(multi.join("proj.yml").as_path()));
        assert_eq!(view.editor.identity(), Some(model.as_path()));
        assert!(view.project.dirty());
        assert!(view.project_run_ready().is_err());
        assert!(view.project_switch.is_some());
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        assert!(view.editor.contains_dirty_source("# unsaved standalone"));
        assert!(view.editor.contains_dirty_source("# unsaved edge"));
        assert!(view.editor.contains_dirty_source("# unsaved helper"));
        assert_eq!(std::fs::read_to_string(single.join("proj.yml")).unwrap(), single_yaml);
        assert_eq!(std::fs::read_to_string(multi.join("proj.yml")).unwrap(), multi_yaml);

        // A direct descriptor open is text only; explicit Open Project activates it.
        let mut fresh = View::default();
        let descriptor = single.join("proj.yml");
        fresh.open_user_path(false, descriptor.to_str().unwrap(), &ctx);
        assert_eq!(fresh.editor.identity(), Some(descriptor.as_path()));
        assert_eq!(fresh.editor.text(), single_yaml);
        assert!(fresh.project.path().is_none());
        assert!(fresh.project_run_ready().is_err());
        fresh.workspace_path(WorkspaceDialog::Project, descriptor.clone(), &ctx);
        settle(&mut fresh, &ctx);
        assert_eq!(fresh.editor.identity(), Some(model.as_path()));
        assert_eq!(fresh.editor.tab_count(), 2);
        assert_eq!(fresh.project.path(), Some(descriptor.as_path()));
        assert!(!fresh.project.dirty());
    }

    #[test]
    fn nearest_nested_project_and_bad_or_missing_descriptor_never_silently_run_standalone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let outer = root.join("outer");
        let inner = outer.join("inner");
        write_project(&outer, "schema: 1\nentry: model.py\n", &["model.py"]);
        write_project(&inner, "schema: 1\nentry: model.py\n", &["model.py"]);
        let bad = outer.join("bad");
        write_project(&bad, "schema: 999\nentry: model.py\n", &["model.py"]);
        let ctx = egui::Context::default();
        let mut view = View::default();
        view.open_user_path(false, outer.join("model.py").to_str().unwrap(), &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(outer.join("proj.yml").as_path()));
        // The loaded project root is the search boundary even without Explorer.
        view.open_user_path(false, inner.join("model.py").to_str().unwrap(), &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(inner.join("proj.yml").as_path()));
        view.open_user_path(false, bad.join("model.py").to_str().unwrap(), &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(inner.join("proj.yml").as_path()));
        assert_eq!(view.editor.identity(), Some(bad.join("model.py").as_path()));
        assert!(view.project_run_ready().is_err());
        view.open_user_path(false, inner.join("model.py").to_str().unwrap(), &ctx);
        std::fs::remove_file(inner.join("proj.yml")).unwrap();
        assert!(view.project_run_ready().is_err());
    }
}

#[cfg(test)]
mod project_switch_tests {
    use super::*;
    use std::fs;

    const SINGLE: &str = "schema: 1\nentry: model.py\n";

    fn project(root: &Path) -> PathBuf {
        fs::create_dir_all(root).unwrap();
        fs::write(root.join("model.py"), "# saved source").unwrap();
        fs::write(root.join("helper.py"), "# helper").unwrap();
        let descriptor = root.join("proj.yml");
        fs::write(&descriptor, SINGLE).unwrap();
        descriptor
    }

    fn settle(view: &mut View, ctx: &egui::Context) {
        let start = std::time::Instant::now();
        while view.project.busy() || view.explorer.busy() {
            view.poll_workspace(ctx);
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn dirty_open_cancel_discard_and_save_preserve_sources_and_recent_history() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let first = project(&root.join("first"));
        let second = project(&root.join("second"));
        let ctx = egui::Context::default();
        let mut view = View::default();
        view.workspace_path(WorkspaceDialog::Folder, root.clone(), &ctx);
        settle(&mut view, &ctx);
        view.workspace_path(WorkspaceDialog::Project, first.clone(), &ctx);
        settle(&mut view, &ctx);
        view.editor.set_text("# unsaved first model".into());
        view.project.set_folder(None, first.parent().unwrap()).unwrap();
        let recent = view.recent.workspace().to_vec();

        view.workspace_path(WorkspaceDialog::Project, second.clone(), &ctx);
        assert!(view.modal_open());
        assert!(!view.project.busy());
        assert!(view.project_run_ready().is_err());
        assert_eq!(view.recent.workspace(), recent);
        assert_eq!(view.project.path(), Some(first.as_path()));
        // Another action cannot replace the decision.
        view.workspace_path(WorkspaceDialog::Folder, second.parent().unwrap().to_owned(), &ctx);
        assert_eq!(view.explorer.root(), Some(root.as_path()));
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        assert!(!view.modal_open());
        assert!(view.project.dirty());
        assert_eq!(fs::read_to_string(&first).unwrap(), SINGLE);

        view.workspace_path(WorkspaceDialog::Project, second.clone(), &ctx);
        view.decide_project_switch(ProjectDecision::Discard, &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(second.as_path()));
        assert!(!view.project.dirty());
        assert_eq!(fs::read_to_string(&first).unwrap(), SINGLE);
        assert!(view.editor.contains_dirty_source("# unsaved first model"));

        view.project.set_folder(None, second.parent().unwrap()).unwrap();
        view.workspace_path(WorkspaceDialog::Project, first.clone(), &ctx);
        view.decide_project_switch(ProjectDecision::Save, &ctx);
        assert!(view.project_switch_saving);
        assert!(view.modal_open());
        settle(&mut view, &ctx);
        assert!(!view.modal_open());
        assert_eq!(view.project.path(), Some(first.as_path()));
        assert_eq!(view.editor.text(), "# unsaved first model");
        assert_eq!(crate::project::Project::load(&second).unwrap().settings.import_paths, ["."]);
        assert_eq!(view.explorer.root(), Some(root.as_path()));
        assert_eq!(fs::read_to_string(first.parent().unwrap().join("model.py")).unwrap(), "# saved source");
    }

    #[test]
    fn failed_save_keeps_decision_draft_and_external_descriptor() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let first = project(&root.join("first"));
        let second = project(&root.join("second"));
        let ctx = egui::Context::default();
        let mut view = View::default();
        view.workspace_path(WorkspaceDialog::Project, first.clone(), &ctx);
        settle(&mut view, &ctx);
        view.project.set_folder(None, first.parent().unwrap()).unwrap();
        let external = format!("# external change\n{SINGLE}");
        fs::write(&first, &external).unwrap();
        view.workspace_path(WorkspaceDialog::Project, second, &ctx);
        view.decide_project_switch(ProjectDecision::Save, &ctx);
        settle(&mut view, &ctx);
        assert!(view.modal_open());
        assert!(!view.project_switch_saving);
        assert!(view.project_switch_error.contains("changed on disk"));
        assert!(view.project.dirty());
        assert_eq!(view.project.path(), Some(first.as_path()));
        assert_eq!(fs::read_to_string(&first).unwrap(), external);
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        assert!(view.project.dirty());
        assert!(!view.modal_open());
    }

    #[test]
    fn helper_and_current_entry_do_not_prompt_but_new_target_does() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let descriptor = root.join("proj.yml");
        fs::write(&descriptor, "schema: 2\ntargets:\n  - {name: First, entry: first.py}\n  - {name: Second, entry: second.py}\n").unwrap();
        for path in ["first.py", "second.py", "helper.py"] {
            fs::write(root.join(path), "# source").unwrap();
        }
        let ctx = egui::Context::default();
        let mut view = View::default();
        view.workspace_path(WorkspaceDialog::Project, descriptor.clone(), &ctx);
        settle(&mut view, &ctx);
        view.project.set_folder(None, &root).unwrap();
        view.open_user_path(false, root.join("helper.py").to_str().unwrap(), &ctx);
        assert!(!view.modal_open());
        view.open_user_path(false, root.join("first.py").to_str().unwrap(), &ctx);
        assert!(!view.modal_open());
        assert!(view.project.dirty());
        view.open_user_path(false, root.join("second.py").to_str().unwrap(), &ctx);
        assert!(view.modal_open());
        assert_eq!(view.project.selected_target(), 0);
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        assert_eq!(view.editor.identity(), Some(root.join("second.py").as_path()));
        assert_eq!(view.project.selected_target(), 0);
        assert!(view.project.dirty());
        view.request_project_action(ProjectAction::Target(root.join("second.py")), &ctx);
        view.decide_project_switch(ProjectDecision::Save, &ctx);
        settle(&mut view, &ctx);
        assert!(!view.modal_open());
        assert_eq!(view.project.selected_target(), 1);
        assert_eq!(view.editor.identity(), Some(root.join("second.py").as_path()));
        assert!(!view.project.dirty());
    }
}

#[cfg(test)]
mod yaml_editor_tests {
    use super::*;
    use super::super::recent::{Item, Kind};
    use std::fs;

    fn settle(view: &mut View, ctx: &egui::Context) {
        let start = std::time::Instant::now();
        while view.project.busy() || view.explorer.busy() {
            view.poll_workspace(ctx);
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn yaml_open_save_and_project_activation_are_separate() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let descriptor = root.join("proj.yml");
        let model = root.join("model.py");
        let other = root.join("model.yml");
        let original = "# comment\nschema: 1\nentry: model.py\n";
        fs::write(&descriptor, original).unwrap();
        fs::write(&model, "# model").unwrap();
        fs::write(&other, "title: Bracket\n").unwrap();
        let ctx = egui::Context::default();
        let mut view = View::default();
        view.workspace_path(WorkspaceDialog::Folder, root.clone(), &ctx);
        settle(&mut view, &ctx);
        view.explorer_action(ExplorerAction::OpenSource(descriptor.clone()), &ctx);
        assert!(view.project.path().is_none());
        assert_eq!(view.editor.identity(), Some(descriptor.as_path()));
        assert!(!view.editor.is_model());
        assert!(view.editor.capture_run().is_err());
        assert!(view.project_run_ready().is_err());
        view.explorer_action(ExplorerAction::OpenSource(other.clone()), &ctx);
        assert_eq!(view.editor.text(), "title: Bracket\n");
        view.editor.set_text("title: New name\n".into());
        view.save(&ctx);
        assert_eq!(fs::read_to_string(&other).unwrap(), "title: New name\n");
        assert!(!view.editor.dirty());
        view.recent_open(Item { kind: Kind::File, path: descriptor.clone() }, &ctx);
        assert_eq!(view.editor.text(), original);
        assert!(view.project.path().is_none());
        view.explorer_action(ExplorerAction::OpenProject(descriptor.clone()), &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(descriptor.as_path()));
        assert_eq!(view.editor.identity(), Some(model.as_path()));
        assert!(view.editor.is_model());
        view.editor.set_text("# unsaved model".into());

        // Valid raw YAML reloads the graphical settings without switching tabs.
        view.open_user_path(false, descriptor.to_str().unwrap(), &ctx);
        let edited = "# keep this comment\nschema: 1\nentry: model.py\nimport_paths: ['.']\n";
        view.editor.set_text(edited.into());
        assert!(view.editor.dirty_file(&descriptor));
        view.open_user_path(false, model.to_str().unwrap(), &ctx);
        assert!(view.project_run_ready().unwrap_err().contains("YAML editor draft"));
        view.open_user_path(false, descriptor.to_str().unwrap(), &ctx);
        view.save(&ctx);
        assert_eq!(fs::read_to_string(&descriptor).unwrap(), edited);
        assert_eq!(view.project.saved_source().unwrap().1, edited);
        assert!(!view.editor.dirty());
        assert!(!view.project.dirty());
        assert_eq!(view.editor.identity(), Some(descriptor.as_path()));

        // An invalid descriptor can be repaired in the same editor.
        view.editor.set_text("schema: 999\n".into());
        view.save(&ctx);
        assert_eq!(fs::read_to_string(&descriptor).unwrap(), "schema: 999\n");
        assert!(view.project.target_path(0).is_err());
        view.open_user_path(false, model.to_str().unwrap(), &ctx);
        assert!(view.project_run_ready().is_err());
        view.open_user_path(false, descriptor.to_str().unwrap(), &ctx);
        view.editor.set_text(original.into());
        view.save(&ctx);
        assert_eq!(view.project.saved_source().unwrap().1, original);
        assert!(view.project.target_path(0).is_ok());

        // Two editors may keep their drafts, but cannot overwrite each other.
        view.project.set_folder(None, &root).unwrap();
        view.editor.set_text(format!("{original}# raw draft\n"));
        view.save(&ctx);
        assert!(view.editor.dirty());
        assert!(view.project.dirty());
        assert_eq!(fs::read_to_string(&descriptor).unwrap(), original);
        view.workspace_path(WorkspaceDialog::Project, descriptor.clone(), &ctx);
        view.decide_project_switch(ProjectDecision::Save, &ctx);
        assert!(view.project_switch_pending());
        assert!(view.project_switch_error.contains("YAML editor draft"));
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        view.editor.discard();
        view.project.save(&ctx).unwrap();
        settle(&mut view, &ctx);
        assert_eq!(view.editor.text(), fs::read_to_string(&descriptor).unwrap());
        assert!(!view.editor.dirty());
        assert!(view.editor.contains_dirty_source("# unsaved model"));

        // An external writer must not be overwritten by a stale YAML tab.
        view.editor.set_text("# stale draft\n".into());
        fs::write(&descriptor, original).unwrap();
        view.save(&ctx);
        assert!(view.editor.notice.contains("changed on disk"));
        assert_eq!(fs::read_to_string(&descriptor).unwrap(), original);
        assert!(view.editor.dirty());
    }
}

#[cfg(test)]
mod tab_association_tests {
    use super::*;
    use std::fs;

    fn settle(view: &mut View, ctx: &egui::Context) {
        let start = std::time::Instant::now();
        while view.project.busy() || view.explorer.busy() {
            view.poll_workspace(ctx);
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn tab_selection_and_close_follow_the_existing_project_owner() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let first = root.join("first");
        let second = root.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        let first_yaml = "schema: 1\nentry: model.py\n";
        let second_yaml = "schema: 2\ntargets:\n  - {name: Center, entry: center.py}\n  - {name: Edge, entry: edge.py}\n";
        fs::write(first.join("proj.yml"), first_yaml).unwrap();
        fs::write(second.join("proj.yml"), second_yaml).unwrap();
        for path in [first.join("model.py"), second.join("center.py"),
                     second.join("edge.py"), second.join("helper.py"), root.join("standalone.py")] {
            fs::write(path, "# saved").unwrap();
        }
        let ctx = egui::Context::default();
        let mut view = View::default();
        view.workspace_path(WorkspaceDialog::Folder, root.clone(), &ctx);
        settle(&mut view, &ctx);
        view.open_user_path(false, first.join("model.py").to_str().unwrap(), &ctx);
        settle(&mut view, &ctx);
        let first_id = view.editor.active_id();
        view.editor.set_text("# unsaved first".into());
        assert!(view.project_run_ready().is_ok());

        view.open_user_path(false, second.join("center.py").to_str().unwrap(), &ctx);
        settle(&mut view, &ctx);
        let center_id = view.editor.active_id();
        view.editor.set_text("# unsaved center".into());
        view.open_user_path(false, second.join("edge.py").to_str().unwrap(), &ctx);
        let edge_id = view.editor.active_id();
        view.open_user_path(false, second.join("helper.py").to_str().unwrap(), &ctx);
        let helper_id = view.editor.active_id();
        view.open_user_path(false, second.join("proj.yml").to_str().unwrap(), &ctx);
        let yaml_id = view.editor.active_id();
        view.open_user_path(false, root.join("standalone.py").to_str().unwrap(), &ctx);
        let standalone_id = view.editor.active_id();
        let recent = view.recent.files().to_vec();
        let recent_workspace = view.recent.workspace().to_vec();

        view.select_source_tab(center_id, &ctx).unwrap();
        assert_eq!(view.project.selected_target(), 0);
        assert_eq!(view.editor.text(), "# unsaved center");
        view.select_source_tab(edge_id, &ctx).unwrap();
        assert_eq!(view.project.selected_target(), 1);
        for id in [helper_id, yaml_id, standalone_id] {
            view.select_source_tab(id, &ctx).unwrap();
            assert_eq!(view.project.path(), Some(second.join("proj.yml").as_path()));
            assert_eq!(view.project.selected_target(), 1);
            assert!(!view.project.busy());
        }
        assert!(view.project_run_ready().is_ok());

        view.select_source_tab(first_id, &ctx).unwrap();
        settle(&mut view, &ctx);
        assert_eq!(view.project.path(), Some(first.join("proj.yml").as_path()));
        assert_eq!(view.editor.text(), "# unsaved first");
        view.select_source_tab(edge_id, &ctx).unwrap();
        settle(&mut view, &ctx);
        assert_eq!(view.project.selected_target(), 1);
        assert_eq!(view.project.path(), Some(second.join("proj.yml").as_path()));

        view.project.set_folder(None, &second).unwrap();
        view.select_source_tab(first_id, &ctx).unwrap();
        assert!(view.project_switch_pending());
        assert!(view.project_run_ready().is_err());
        view.decide_project_switch(ProjectDecision::Cancel, &ctx);
        assert_eq!(view.editor.active_id(), first_id);
        assert!(view.project.dirty());
        assert_eq!(view.project.path(), Some(second.join("proj.yml").as_path()));
        view.project.revert();
        assert!(view.project_run_ready().unwrap_err().contains("Activate the associated project"));
        view.project.set_folder(None, &second).unwrap();
        view.select_source_tab(first_id, &ctx).unwrap();
        view.decide_project_switch(ProjectDecision::Discard, &ctx);
        settle(&mut view, &ctx);
        assert!(view.project_run_ready().is_ok());
        assert_eq!(view.project.path(), Some(first.join("proj.yml").as_path()));

        // Closing an inactive clean tab cannot change the active project.
        view.request_tab_close(helper_id, &ctx);
        assert_eq!(view.editor.active_id(), first_id);
        assert_eq!(view.project.path(), Some(first.join("proj.yml").as_path()));
        // The next tab after the active first tab is the unsaved center entry.
        view.request_tab_close(first_id, &ctx);
        assert_eq!(view.tab_close_prompt, Some(first_id));
        view.finish_tab_close(first_id, true, &ctx);
        settle(&mut view, &ctx);
        assert_eq!(view.editor.active_id(), center_id);
        assert_eq!(view.editor.text(), "# unsaved center");
        assert_eq!(view.project.path(), Some(second.join("proj.yml").as_path()));
        assert_eq!(view.project.selected_target(), 0);
        assert_eq!(view.explorer.root(), Some(root.as_path()));
        assert_eq!(view.recent.files(), recent);
        assert_eq!(view.recent.workspace(), recent_workspace);
        assert_eq!(fs::read_to_string(first.join("proj.yml")).unwrap(), first_yaml);
        assert_eq!(fs::read_to_string(second.join("proj.yml")).unwrap(), second_yaml);
        assert_eq!(fs::read_to_string(first.join("model.py")).unwrap(), "# saved");
        assert_eq!(fs::read_to_string(second.join("center.py")).unwrap(), "# saved");
    }
}
