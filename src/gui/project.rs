//! Typed project settings form and asynchronous descriptor operations.

use crate::project::{Project, Settings};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct ProjectPane {
    pub(super) visible: bool,
    project: Option<Project>,
    form: Option<Settings>,
    pending: Option<Receiver<Result<Project, String>>>,
    open_entry: bool,
    select_source: Option<PathBuf>,
    selected_target: usize,
}

impl ProjectPane {
    pub(super) fn dirty(&self) -> bool {
        self.project.as_ref().is_some_and(|project| self.form.as_ref() != Some(&project.settings))
    }
    pub(super) fn busy(&self) -> bool { self.pending.is_some() }
    pub(super) fn path(&self) -> Option<&Path> { self.project.as_ref().map(|project| project.path.as_path()) }

    pub(super) fn targets(&self)->&[crate::project::Target]{
        self.project.as_ref().map(|p|p.settings.targets.as_slice()).unwrap_or_default()
    }
    pub(super) fn selected_target(&self)->usize{self.selected_target}
    pub(super) fn target_path(&self,index:usize)->Result<PathBuf,String>{
        if self.busy()||self.dirty(){return Err("Save or revert project settings first".into());}
        let loaded=self.project.as_ref().ok_or("No project open")?;
        let current=Project::load(&loaded.path)?;
        if current.source!=loaded.source{return Err("Project descriptor changed on disk; reopen it before selecting a target".into());}
        current.target_entry(index)
    }
    pub(super) fn commit_target(&mut self,index:usize){self.selected_target=index;}

    /// Identity of a target in the saved descriptor; used to retain the user's
    /// requested entry across an explicit draft save and target reorder.
    pub(super) fn saved_target_source(&self, index: usize) -> Result<PathBuf, String> {
        self.project.as_ref().ok_or("No project open")?.target_entry(index)
    }

    pub(super) fn saved_target_index(&self, source: &Path) -> Option<usize> {
        self.project.as_ref()?.target_index(source)
    }

    pub(super) fn association_needs_decision(&self, descriptor: &Path, source: &Path) -> bool {
        self.dirty() && match self.project.as_ref().filter(|project| project.path == descriptor) {
            Some(project) => project.target_index(source).is_some_and(|index| index != self.selected_target),
            None => true,
        }
    }

    pub(super) fn revert(&mut self) {
        if !self.busy() { self.form = self.project.as_ref().map(|project| project.settings.clone()); }
    }

    fn start(&mut self, open_entry: bool, ctx: &egui::Context,
             task: impl FnOnce() -> Result<Project, String> + Send + 'static) -> Result<(), String> {
        if self.busy() { return Err("Project action already pending".into()); }
        let (send, receive) = mpsc::sync_channel(1);
        let wake = ctx.clone();
        std::thread::Builder::new().name("project-config".into()).spawn(move || {
            let _ = send.send(task());
            wake.request_repaint();
        }).map_err(|error| error.to_string())?;
        self.pending = Some(receive);
        self.open_entry = open_entry;
        self.select_source = None;
        Ok(())
    }

    pub(super) fn open(&mut self, path: PathBuf, open_entry: bool, ctx: &egui::Context) -> Result<(), String> {
        if self.dirty() { self.visible = true; return Err("Save or revert the existing project settings first".into()); }
        self.start(open_entry, ctx, move || Project::load(&path))
    }

    /// Associate an explicitly opened Python source without opening another tab
    /// or displaying the settings form. Return true when a load was started.
    pub(super) fn associate_source(&mut self, path: PathBuf, source: PathBuf, ctx: &egui::Context) -> Result<bool, String> {
        if self.busy() { return Err("Project action already pending".into()); }
        if let Some(project) = self.project.as_ref().filter(|project| project.path == path) {
            // The loaded project and unsaved form remain the owners. Opening a
            // helper or the already-selected entry must not reload the form.
            if let Some(index) = project.target_index(&source).filter(|index| *index != self.selected_target) {
                if self.dirty() { self.visible = true; }
                if self.target_path(index)? != source { return Err("Project target identity changed".into()); }
                self.commit_target(index);
            }
            return Ok(false);
        }
        if self.dirty() {
            self.visible = true;
            return Err("Save or revert the existing project settings before changing project".into());
        }
        self.start(false, ctx, move || Project::load(&path))?;
        self.select_source = Some(source);
        Ok(true)
    }

    pub(super) fn create(&mut self, source: PathBuf, ctx: &egui::Context) -> Result<(), String> {
        if self.dirty() { self.visible = true; return Err("Save or revert the existing project settings first".into()); }
        self.start(false, ctx, move || Project::create(&source))
    }

    /// A successful open may request the ordinary editor Open action.
    pub(super) fn poll(&mut self) -> Option<Result<Option<PathBuf>, String>> {
        let result = match self.pending.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Project operation stopped".into()),
        };
        self.pending = None;
        let source = self.select_source.take();
        Some(result.and_then(|project| {
            let previous=self.project.as_ref().filter(|p|p.path==project.path)
                .and_then(|p|p.settings.targets.get(self.selected_target));
            let selected = source.as_deref().and_then(|path| project.target_index(path))
                .or_else(|| previous.and_then(|target|project.settings.targets.iter().position(|t|t==target)))
                .unwrap_or(0);
            let entry = if self.open_entry { Some(project.target_entry(selected)?) } else { None };
            self.selected_target=selected;
            self.form = Some(project.settings.clone());
            self.project = Some(project);
            Ok(entry)
        }))
    }

    pub(super) fn set_folder(&mut self, index: Option<usize>, folder: &Path) -> Result<(), String> {
        if self.busy() { return Err("Project action already pending".into()); }
        let path = self.project.as_ref().ok_or("No project open")?.relative_folder(folder)?;
        let form = self.form.as_mut().ok_or("No project settings")?;
        if let Some(index) = index {
            *form.import_paths.get_mut(index).ok_or("Import path no longer exists")? = path;
        } else {
            if form.import_paths.len() >= 128 { return Err("Project supports at most 128 import paths".into()); }
            form.import_paths.push(path);
        }
        Ok(())
    }

    pub(super) fn save(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let mut project = self.project.clone().ok_or("No project open")?;
        let settings = self.form.clone().ok_or("No project settings")?;
        self.start(false, ctx, move || { project.save_settings(&settings)?; Ok(project) })
    }

    pub(super) fn draw(&mut self, root: &mut egui::Ui, enabled: bool) -> Result<Option<Option<usize>>, String> {
        if !self.visible { return Ok(None); }
        let ctx = root.ctx().clone();
        let mut visible = true;
        let mut browse = None;
        let mut save = false;
        let mut revert = false;
        let dirty = self.dirty();
        let busy = self.busy();
        egui::Panel::left("project-settings").resizable(true).default_size(340.0).size_range(230.0..=550.0).show(root, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Project");
                if ui.button("Hide").clicked() { visible = false; }
            });
            egui::ScrollArea::vertical().id_salt("project-settings-scroll").show(ui, |ui| {
            if busy { ui.spinner(); }
            if let Some(project) = &self.project {
                ui.add(egui::Label::new(display_path(&project.path)).wrap());
                ui.small("Relative paths use the directory containing proj.yml. Project import execution is not yet supported.");
                if let Some(form) = &mut self.form {
                    ui.add_enabled_ui(enabled && !busy, |ui| {
                        if form.schema==1{
                            ui.label("Entry");
                            ui.add(egui::TextEdit::singleline(&mut form.entry).desired_width(ui.available_width()));
                            if ui.button("Use named targets").clicked(){
                                form.schema=2;
                                form.targets=vec![crate::project::Target{name:"Default".into(),entry:std::mem::take(&mut form.entry)}];
                            }
                        }else{
                            ui.strong("Targets");
                            let mut remove=None;
                            let mut swap=None;
                            let count=form.targets.len();
                            egui::ScrollArea::vertical().id_salt("project-targets").max_height(180.0).show(ui,|ui|{
                                for (index,target) in form.targets.iter_mut().enumerate(){
                                    ui.push_id(("target",index),|ui|{
                                        ui.vertical(|ui|{
                                            ui.label("Name");
                                            ui.add(egui::TextEdit::singleline(&mut target.name).desired_width(ui.available_width()));
                                            ui.label("Entry");
                                            ui.add(egui::TextEdit::singleline(&mut target.entry).desired_width(ui.available_width()));
                                            ui.horizontal_wrapped(|ui| {
                                            if ui.add_enabled(index>0,egui::Button::new("Up")).clicked(){swap=Some((index,index-1));}
                                            if ui.add_enabled(index+1<count,egui::Button::new("Down")).clicked(){swap=Some((index,index+1));}
                                            if ui.add_enabled(count>1,egui::Button::new("Remove")).clicked(){remove=Some(index);}
                                            });
                                        });
                                    });
                                }
                            });
                            if let Some(index)=remove{form.targets.remove(index);}
                            else if let Some((a,b))=swap{form.targets.swap(a,b);}
                            if ui.add_enabled(count<128,egui::Button::new("Add target")).clicked(){
                                form.targets.push(crate::project::Target{name:String::new(),entry:String::new()});
                            }
                        }
                        ui.separator();
                        ui.strong("Import paths");
                        let mut remove = None;
                        let mut swap = None;
                        let count = form.import_paths.len();
                        egui::ScrollArea::vertical().id_salt("project-imports").max_height(240.0).show(ui, |ui| {
                            for (index, path) in form.import_paths.iter_mut().enumerate() {
                                ui.push_id(index, |ui| {
                                    ui.vertical(|ui| {
                                        ui.add(egui::TextEdit::singleline(path).desired_width(ui.available_width()));
                                        ui.horizontal_wrapped(|ui| {
                                        if ui.button("Browse…").clicked() { browse = Some(Some(index)); }
                                        if ui.add_enabled(index > 0, egui::Button::new("Up")).clicked() { swap = Some((index, index - 1)); }
                                        if ui.add_enabled(index + 1 < count, egui::Button::new("Down")).clicked() { swap = Some((index, index + 1)); }
                                        if ui.button("Remove").clicked() { remove = Some(index); }
                                        });
                                    });
                                });
                            }
                        });
                        if let Some(index) = remove { form.import_paths.remove(index); }
                        else if let Some((a,b)) = swap { form.import_paths.swap(a,b); }
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(form.import_paths.len() < 128, egui::Button::new("Add path")).clicked() {
                                form.import_paths.push(".".into());
                            }
                            if ui.add_enabled(form.import_paths.len() < 128, egui::Button::new("Add folder…")).clicked() {
                                browse = Some(None);
                            }
                        });
                    });
                }
                if dirty { ui.small("Saving rewrites proj.yml in standard YAML format; comments are not retained."); }
                ui.horizontal_wrapped(|ui| {
                    save = ui.add_enabled(enabled && !busy && dirty, egui::Button::new("Save")).clicked();
                    revert = ui.add_enabled(enabled && !busy && dirty, egui::Button::new("Revert")).clicked();
                    if dirty { ui.label("Unsaved project settings"); }
                });
            } else { ui.label("Open a proj.yml to configure a project."); }
            });
        });
        self.visible = visible;
        if revert { self.revert(); }
        if save { self.save(&ctx)?; }
        Ok(browse)
    }
}

fn display_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_open_and_idle_render_do_not_edit_settings() {
        for schema in ["schema: 1\nentry: model.py\n", "schema: 2\ntargets:\n  - {name: Default, entry: model.py}\n"] {
            let dir = tempfile::tempdir().unwrap();
            let descriptor = dir.path().join("proj.yml");
            std::fs::write(dir.path().join("model.py"), "# model").unwrap();
            std::fs::write(&descriptor, schema).unwrap();
            let ctx = egui::Context::default();
            let mut pane = ProjectPane::default();
            pane.open(descriptor.clone(), true, &ctx).unwrap();
            let start = std::time::Instant::now();
            let entry = loop {
                if let Some(result) = pane.poll() { break result.unwrap().unwrap(); }
                assert!(start.elapsed() < std::time::Duration::from_secs(5));
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            assert_eq!(entry, dir.path().join("model.py").canonicalize().unwrap());
            assert!(!pane.visible);
            assert!(!pane.dirty());
            for dark in [false, true] {
                crate::gui::theme::apply(&ctx, dark);
                pane.visible = true;
                for _ in 0..3 {
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                        assert!(pane.draw(ui, true).unwrap().is_none());
                    });
                    output.textures_delta.clear(); // Headless layout test; no renderer.
                    assert!(!pane.dirty());
                }
            }
            assert_eq!(std::fs::read_to_string(&descriptor).unwrap(), schema);
            pane.set_folder(None, dir.path()).unwrap();
            assert!(pane.dirty());
            assert!(pane.open(descriptor.clone(), true, &ctx).is_err());
            assert_eq!(std::fs::read_to_string(&descriptor).unwrap(), schema);
        }
    }

    #[test]
    fn display_paths_preserve_drive_and_unc_roots() {
        assert_eq!(display_path(Path::new(r"\\?\C:\CAD\proj.yml")), r"C:\CAD\proj.yml");
        assert_eq!(display_path(Path::new(r"\\?\UNC\server\share\proj.yml")), r"\\server\share\proj.yml");
        assert_eq!(display_path(Path::new("/cad/proj.yml")), "/cad/proj.yml");
    }
}
