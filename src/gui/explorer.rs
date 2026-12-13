//! Resizable local folder pane. Reuses the established workbench Explorer layout.

use crate::explorer::{Entry, Scan, PROJECT_FILENAME};
use eframe::egui;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct ExplorerPane {
    pub(super) visible: bool,
    scan: Scan,
}

pub(super) enum Action {
    OpenFolder,
    Refresh,
    OpenSource(PathBuf),
    OpenProject(PathBuf),
}

impl ExplorerPane {
    pub(super) fn root(&self) -> Option<&Path> { self.scan.inventory().map(|tree| tree.root.as_path()) }
    pub(super) fn busy(&self) -> bool { self.scan.busy() }

    pub(super) fn contains_entry(&self, path: &Path) -> bool {
        fn contains(entries: &[Entry], path: &Path) -> bool {
            entries.iter().any(|entry| entry.path == path ||
                entry.children.as_ref().is_some_and(|children| contains(children, path)))
        }
        self.scan.inventory().is_some_and(|tree| contains(&tree.entries, path))
    }
    pub(super) fn poll(&mut self) -> Option<Result<(), String>> { self.scan.poll() }

    pub(super) fn start(&mut self, root: PathBuf, ctx: &egui::Context) -> Result<(), String> {
        self.visible = true;
        let wake = ctx.clone();
        self.scan.start(root, move || wake.request_repaint())
    }

    pub(super) fn source_path(&self, path: &Path) -> Result<PathBuf, String> {
        self.scan.inventory().ok_or("Explorer folder not selected".to_owned())?.source_path(path)
    }

    pub(super) fn project_path(&self, path: &Path) -> Result<PathBuf, String> {
        self.scan.inventory().ok_or("Explorer folder not selected".to_owned())?.project_path(path)
    }

    pub(super) fn draw(&mut self, root: &mut egui::Ui, active: Option<&Path>, enabled: bool) -> Option<Action> {
        if !self.visible { return None; }
        let can_open = enabled && !self.busy();
        let mut action = None;
        let mut hide = false;
        egui::Panel::left("local-explorer").resizable(true).default_size(230.0)
            .size_range(150.0..=450.0).show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Explorer");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        hide=ui.add(egui::Button::new("×").frame_when_inactive(false).min_size(egui::vec2(20.0,20.0)))
                            .on_hover_text("Hide Explorer").clicked();
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(can_open, egui::Button::new("Open…").frame_when_inactive(false)).clicked() {
                        action = Some(Action::OpenFolder);
                    }
                    if ui.add_enabled(can_open && self.root().is_some(), egui::Button::new("Refresh").frame_when_inactive(false)).on_hover_text("Refresh folder inventory").clicked() {
                        action = Some(Action::Refresh);
                    }
                });
                if self.busy() { ui.spinner(); }
                if let Some(tree) = self.scan.inventory() {
                    let name=tree.root.file_name().unwrap_or(tree.root.as_os_str()).to_string_lossy();
                    ui.add(egui::Label::new(egui::RichText::new(name.as_ref()).strong()).truncate())
                        .on_hover_text(tree.root.display().to_string());
                    if tree.incomplete { ui.colored_label(ui.visuals().warn_fg_color, "Some entries were skipped or the scan limit was reached."); }
                    ui.separator();
                    egui::ScrollArea::vertical().id_salt("explorer-tree").auto_shrink([false,false]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y=0.0;
                        for entry in &tree.entries { show_entry(ui, entry, active, can_open, 0, &mut action); }
                    });
                } else { ui.label("Open a folder to browse local CAD source."); }
            });
        if hide { self.visible = false; }
        action
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum RowKind { Folder, Source, Project, Other }
fn kind(entry:&Entry)->RowKind{
    if entry.children.is_some(){RowKind::Folder}
    else if entry.path.extension().and_then(|v|v.to_str())==Some("py"){RowKind::Source}
    else if entry.path.file_name().and_then(|v|v.to_str())==Some(PROJECT_FILENAME){RowKind::Project}
    else if matches!(entry.path.extension().and_then(|v|v.to_str()),Some("yml" | "yaml")){RowKind::Source}
    else{RowKind::Other}
}

// Lapce's interaction pattern: one row with a reserved disclosure slot, a
// separate semantic icon, consistent indentation and full-width selection.
// Icons are small native egui strokes, not copied assets or font glyphs.
fn tree_row(ui:&mut egui::Ui,name:&str,kind:RowKind,depth:usize,open:bool,
            selected:bool,enabled:bool)->egui::Response{
    let interactive=enabled&&kind!=RowKind::Other;
    let (rect,response)=ui.allocate_exact_size(egui::vec2(ui.available_width(),22.0),
        if interactive{egui::Sense::click()}else{egui::Sense::hover()});
    response.widget_info(||egui::WidgetInfo::selected(egui::Role::Button,interactive,selected,name));
    if !ui.is_rect_visible(rect){return response;}
    let painter=ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let visual=ui.visuals();
    if selected{
        painter.rect_filled(rect,egui::CornerRadius::same(3),visual.selection.bg_fill);
    }else if interactive&&(response.hovered()||response.has_focus()){
        painter.rect_filled(rect,egui::CornerRadius::same(3),visual.widgets.hovered.bg_fill);
    }
    let ink=if !enabled||kind==RowKind::Other{visual.weak_text_color()}else{visual.text_color()};
    // Keep disclosure, icon and part of the name visible even in a deeply
    // nested tree at the minimum Explorer width.
    let indent=(depth as f32*12.0).min((rect.width()-90.0).max(0.0));
    let x=rect.left()+5.0+indent;
    let y=rect.center().y;
    let point=|dx:f32,dy:f32|egui::pos2(x+dx,y+dy);
    if kind==RowKind::Folder{
        let points=if open{[point(1.0,-2.0),point(5.0,2.0),point(9.0,-2.0)]}
            else{[point(3.0,-4.0),point(7.0,0.0),point(3.0,4.0)]};
        for pair in points.windows(2){painter.line_segment([pair[0],pair[1]],egui::Stroke::new(1.25,ink));}
    }
    let icon_ink=if enabled&&matches!(kind,RowKind::Source|RowKind::Project){visual.hyperlink_color}else{ink};
    let stroke=egui::Stroke::new(1.1,icon_ink);
    let icon=if kind==RowKind::Folder{
        vec![point(16.0,-4.0),point(16.0,-6.0),point(21.0,-6.0),point(23.0,-4.0),
             point(30.0,-4.0),point(30.0,5.0),point(16.0,5.0),point(16.0,-4.0)]
    }else{
        vec![point(17.0,-6.0),point(24.0,-6.0),point(28.0,-2.0),point(28.0,6.0),
             point(17.0,6.0),point(17.0,-6.0)]
    };
    painter.add(egui::Shape::line(icon,stroke));
    if kind!=RowKind::Folder{
        painter.add(egui::Shape::line(vec![point(24.0,-6.0),point(24.0,-2.0),point(28.0,-2.0)],stroke));
        if matches!(kind,RowKind::Source|RowKind::Project){
            for offset in [0.0,3.0]{painter.line_segment([point(19.0,offset),point(25.0,offset)],stroke);}
        }
    }
    let left=x+36.0;
    let width=(rect.right()-left-4.0).max(0.0);
    if width>0.0{
        let mut job=egui::text::LayoutJob::simple_singleline(name.to_owned(),egui::TextStyle::Body.resolve(ui.style()),ink);
        job.wrap.max_width=width;
        job.wrap.max_rows=1;
        job.wrap.break_anywhere=true;
        let galley=painter.layout_job(job);
        let top=y-galley.size().y*0.5;
        painter.galley(egui::pos2(left,top),galley,ink);
    }
    if interactive{response.on_hover_cursor(egui::CursorIcon::PointingHand)}else{response}
}

fn show_entry(ui:&mut egui::Ui,entry:&Entry,active:Option<&Path>,enabled:bool,depth:usize,action:&mut Option<Action>){
    let name=entry.path.file_name().unwrap_or(entry.path.as_os_str()).to_string_lossy();
    let kind=kind(entry);
    if let Some(children)=&entry.children{
        let id=ui.make_persistent_id(("tree-folder",&entry.path));
        let mut state=egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),id,
            active.is_some_and(|path|path.starts_with(&entry.path)));
        let response=ui.push_id(&entry.path,|ui|tree_row(ui,&name,kind,depth,state.is_open(),false,true)).inner
            .on_hover_text(entry.path.display().to_string());
        if response.clicked(){state.toggle(ui);}
        let open=state.is_open();
        state.store(ui.ctx());
        if open{for child in children{show_entry(ui,child,active,enabled,depth+1,action);}}
    }else{
        let response=ui.push_id(&entry.path,|ui|tree_row(ui,&name,kind,depth,false,
            active==Some(entry.path.as_path()),enabled)).inner
            .on_hover_text(entry.path.display().to_string());
        if enabled && kind == RowKind::Project {
            response.context_menu(|ui| {
                if ui.button("Open Project").clicked() { *action=Some(Action::OpenProject(entry.path.clone())); ui.close(); }
            });
        }
        if enabled&&response.double_clicked(){
            *action=match kind{
                RowKind::Source=>Some(Action::OpenSource(entry.path.clone())),
                RowKind::Project=>Some(Action::OpenSource(entry.path.clone())),
                _=>None,
            };
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn flat_rows_keep_width_height_and_nested_indentation_in_both_themes(){
        for dark in [false,true]{
            let ctx=egui::Context::default();
            crate::gui::theme::apply(&ctx,dark);
            let mut rows=Vec::new();
            let mut output=ctx.run_ui(egui::RawInput::default(),|ui|{
                ui.set_max_width(170.0);
                ui.spacing_mut().item_spacing.y=0.0;
                rows.push(tree_row(ui,"components",RowKind::Folder,0,true,false,true).rect);
                rows.push(tree_row(ui,"a very long Python model filename.py",RowKind::Source,1,false,true,true).rect);
                rows.push(tree_row(ui,"ci.yml",RowKind::Other,0,false,false,true).rect);
            });
            output.textures_delta.clear(); // Headless layout test; no renderer.
            assert_eq!(rows.len(),3);
            assert!(rows.iter().all(|r|(r.height()-22.0).abs()<0.1));
            assert!(rows.iter().all(|r|(r.width()-rows[0].width()).abs()<0.1));
            assert!((rows[1].top()-rows[0].bottom()).abs()<0.1);
            // Inspect the actual laid-out glyphs, not an estimated indentation.
            let texts:Vec<_>=output.shapes.iter().filter_map(|s|match &s.shape{
                egui::Shape::Text(t)=>Some((t.galley.text().to_owned(),t.pos.x,t.galley.elided)),
                _=>None,
            }).collect();
            let folder=texts.iter().find(|t|t.0=="components").unwrap();
            let source=texts.iter().find(|t|t.0.starts_with("a very long")).unwrap();
            assert!((source.1-folder.1-12.0).abs()<0.1);
            assert!(source.2,"long label must be elided");
        }
    }

    #[test]
    fn only_source_and_project_rows_are_openable(){
        for (name,expected) in [("model.py",RowKind::Source),("proj.yml",RowKind::Project),("ci.yml",RowKind::Source),("model.yaml",RowKind::Source),("image.png",RowKind::Other)]{
            assert_eq!(kind(&Entry{path:PathBuf::from(name),children:None}),expected);
        }
        assert_eq!(kind(&Entry{path:PathBuf::from("dir.py"),children:Some(vec![])}),RowKind::Folder);
    }
}
