//! Optional local Assistant workbench, adapted from the previous Remote (MIT).
// Source: 6a236ac32bbc6cfce22b17c67fce7bf1191732b3; see LICENSES/forge-cad-remote-MIT.txt.
mod chat;
mod changed_range;
mod context;
mod fences;
mod proposal;
mod transcript;

use crate::assistant::{connection::{self, Launch, Command, Snapshot}, discovery::{self,Candidate}};
use eframe::egui;
use super::{editor::{Editor,RunSource},history::History};
use std::path::PathBuf;
use std::sync::{Arc,mpsc::{self,Receiver,TryRecvError}};

#[derive(Clone,Default)]
struct Form { name:String, executable:String, arguments:String }
#[derive(Clone)]
struct Profile { name:String, executable:PathBuf, arguments:Vec<String> }

impl Form {
    fn profile(&self)->Option<Profile>{
        let executable=PathBuf::from(&self.executable);
        let arguments=self.arguments.lines().filter(|line|!line.is_empty()).map(str::to_owned).collect::<Vec<_>>();
        if self.name.trim().is_empty()||self.name.chars().any(char::is_control)
            ||!connection::executable_supported(&executable)||self.executable.chars().any(char::is_control)
            ||arguments.len()>64||arguments.iter().any(|a|a.len()>4096||a.chars().any(char::is_control)){return None;}
        Some(Profile{name:self.name.trim().into(),executable,arguments})
    }
}

#[derive(Default)]
pub(super) struct Setup {
    pub(super) open:bool,
    native:bool,
    candidates:Vec<Candidate>,
    profiles:Vec<Profile>,
    selected:Option<usize>,
    scan:Option<Receiver<Vec<Candidate>>>,
    form:Option<Form>,
    directory:String,
    message:Option<String>,
    chat:chat::Chat,
    pub(super) rendered:Option<(Arc<Snapshot>,bool)>,
    pub(super) rendered_setup:Option<(bool,bool)>,
}

impl Setup {
    pub(super) fn open(&mut self){self.open=true;}
    pub(super) fn set_native(&mut self,native:bool,ctx:&egui::Context){
        self.native=native;
        ctx.request_repaint();
    }
    pub(super) fn close(&mut self){self.open=false;self.form=None;self.chat.clear_context();self.chat.disconnect();}
    pub(super) fn disconnect(&mut self){self.chat.disconnect();}
    pub(super) fn snapshot(&self)->Arc<Snapshot>{self.chat.snapshot()}
    pub(super) fn busy(&self)->bool{self.chat.active()}
    pub(super) fn submit(&mut self,command:Command)->Result<(),String>{self.chat.submit(command)}
    pub(super) fn context_ready(&self)->bool{self.open&&self.chat.context_ready()}
    pub(super) fn add_reference(&mut self,id:&str)->Result<(),String>{
        let result=if self.open{self.chat.add_reference(id)}else{Err("Assistant is closed".into())};
        self.message=result.as_ref().err().cloned();result
    }
    pub(super) fn add_run_result(&mut self,history:&History,editor:&Editor,id:u64)->Result<(),String>{
        let result=if self.open{self.chat.add_run_result(history,editor,id)}else{Err("Assistant is closed".into())};
        self.message=result.as_ref().err().cloned();result
    }
    pub(super) fn capture_source(&mut self,editor:&Editor)->Result<(),String>{self.chat.capture_source(editor)}
    pub(super) fn set_prompt(&mut self,text:&str){self.chat.set_prompt(text);}
    pub(super) fn submit_current_prompt(&mut self,editor:&Editor,history:&History)->Result<(),String>{self.chat.submit_current_prompt(editor,history)}
    pub(super) fn rendered_prompt(&self)->Option<&str>{self.chat.rendered_prompt.as_deref()}
    pub(super) fn has_context(&self)->bool{self.chat.has_context()}
    pub(super) fn select_proposal(&mut self,editor:&Editor,id:u64,section:usize)->Result<(),String>{self.chat.select_proposal(editor,id,section)}
    pub(super) fn proposal_text(&self,editor:&Editor)->Option<(&str,&str,bool)>{self.chat.proposal_text(editor)}
    pub(super) fn rendered_review(&self)->Option<(u64,usize,bool)>{self.chat.rendered_review}
    pub(super) fn dismiss_proposal(&mut self){self.chat.dismiss_proposal();}
    pub(super) fn approval_id(&self,editor:&Editor)->Option<u64>{self.chat.approval_id(editor)}
    pub(super) fn take_approved(&mut self,editor:&Editor,id:u64)->Result<(RunSource,String),String>{
        if !self.open{return Err("Assistant is closed".into());}
        self.chat.take_approved(editor,id)
    }
    fn selected_name(&self)->Option<&str>{
        let index=self.selected?;
        if index<self.candidates.len(){Some(self.candidates[index].name)}
        else{self.profiles.get(index-self.candidates.len()).map(|row|row.name.as_str())}
    }
    fn supported(row:&Candidate)->bool{
        row.executable.as_ref().is_some_and(|p|connection::executable_supported(p))
    }
    fn selected_launch(&self)->Option<Launch>{
        let index=self.selected?;
        let (executable,arguments)=if index<self.candidates.len(){
            let row=&self.candidates[index];(row.executable.clone()?,row.args.clone())
        }else{
            let row=self.profiles.get(index-self.candidates.len())?;(row.executable.clone(),row.arguments.clone())
        };
        if !connection::executable_supported(&executable){return None;}
        let directory=PathBuf::from(&self.directory);
        if !self.directory.is_empty()&&!directory.is_absolute(){return None;}
        Some(Launch{executable,arguments,directory})
    }
    pub(super) fn connect(&mut self)->Result<(),String>{
        let launch=self.selected_launch().ok_or("Select an executable profile and an absolute working directory")?;
        self.chat.start(launch)
    }
    fn add_profile(&mut self,form:&Form)->Result<(),String>{
        if self.profiles.len()>=32{return Err("Profile limit reached".into());}
        let profile=form.profile().ok_or("An absolute executable and valid arguments are required")?;
        self.profiles.push(profile);
        self.selected=Some(self.candidates.len()+self.profiles.len()-1);
        Ok(())
    }
    pub(super) fn configure_fixture(&mut self,python:PathBuf,root:PathBuf)->Result<(),String>{
        self.directory=root.to_str().ok_or("Fixture directory is not UTF-8")?.into();
        let script=root.join("peer.py");
        self.add_profile(&Form{name:"Local verification peer".into(),
            executable:python.to_str().ok_or("Fixture executable is not UTF-8")?.into(),
            arguments:format!("-u\n{}",script.to_str().ok_or("Fixture script is not UTF-8")?)})
    }
    fn refresh(&mut self,ctx:&egui::Context){
        let (tx,rx)=mpsc::channel();
        let repaint=ctx.clone();
        match std::thread::Builder::new().name("assistant-discovery".into()).spawn(move||{
            let _=tx.send(discovery::scan());repaint.request_repaint();
        }){
            Ok(_)=>{self.scan=Some(rx);self.message=None;}
            Err(_)=>self.message=Some("Could not start agent discovery".into()),
        }
    }
    fn poll(&mut self){
        if let Some(scan)=&self.scan{
            match scan.try_recv(){
                Ok(rows)=>{
                    let selected_profile=self.selected.and_then(|i|i.checked_sub(self.candidates.len()));
                    let selected_agent=self.selected.and_then(|i|self.candidates.get(i)).map(|row|row.id);
                    self.candidates=rows;
                    self.selected=selected_profile.filter(|i|*i<self.profiles.len()).map(|i|self.candidates.len()+i)
                        .or_else(||self.candidates.iter().position(|row|Some(row.id)==selected_agent&&Self::supported(row)))
                        .or_else(||self.candidates.iter().position(Self::supported));
                    self.scan=None;
                }
                Err(TryRecvError::Disconnected)=>{self.scan=None;self.message=Some("Agent discovery failed".into());}
                Err(TryRecvError::Empty)=>{}
            }
        }
    }
    pub(super) fn show(&mut self,root:&mut egui::Ui,ctx:&egui::Context,editor:&Editor,history:&History,can_edit:bool)->Option<u64>{
        let mut approval=None;
        self.poll();
        self.chat.repaint(ctx);
        self.rendered=None;
        self.rendered_setup=None;
        if !self.open{return None;}
        if ctx.embed_viewports(){self.native=false;}
        if self.native{
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("cbpf-assistant"),
                egui::ViewportBuilder::default().with_title("CBPF Assistant").with_inner_size([560.0,580.0]).with_min_inner_size([360.0,400.0]),
                |ui,_|{
                    if ui.input(|input|input.viewport().close_requested()){self.close();return;}
                    approval=self.body(ui,true,editor,history,can_edit);
                });
        }else{
            let available=root.available_width();
            if available<600.0&&!ctx.embed_viewports(){self.native=true;ctx.request_repaint();return None;}
            let max=(available-300.0).max(180.0);
            egui::Panel::right("assistant_dock").resizable(true).default_size(420.0_f32.min(max))
                .size_range(180.0..=max).show(root,|ui|{approval=self.body(ui,false,editor,history,can_edit);});
        }
        approval
    }
    fn body(&mut self,ui:&mut egui::Ui,native:bool,editor:&Editor,history:&History,can_edit:bool)->Option<u64>{
        ui.horizontal(|ui|{
            ui.strong("Assistant");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                if ui.add(egui::Button::new("×").frame_when_inactive(false).min_size(egui::vec2(20.0,20.0))).on_hover_text("Close Assistant").clicked(){self.close();}
                if ui.add_enabled(!ui.ctx().embed_viewports(),egui::Button::new(if native{"Dock"}else{"Undock"}).frame_when_inactive(false)).clicked(){
                    self.set_native(!native,ui.ctx());
                }
            });
        });
        if !self.open{return None;}
        ui.small("Chat preview · no document tools · not sandboxed.").on_hover_text(
            "Remote supplies ForgeScript guidance and explicitly selected context. It does not grant filesystem, terminal or CAD tools. The external agent retains your ordinary OS permissions and may have its own tools. Guidance is not containment.");
        if !self.busy(){
            // The connection action stays outside all optional scrolling settings.
            ui.horizontal_wrapped(|ui|{
                let selected=self.selected_name().unwrap_or("Choose agent").to_owned();
                egui::ComboBox::from_id_salt("assistant-agent")
                    .selected_text(selected).width((ui.available_width()-100.0).clamp(100.0,260.0))
                    .show_ui(ui,|ui|{
                        for (i,row) in self.candidates.iter().enumerate().filter(|(_,r)|Self::supported(r)){
                            ui.selectable_value(&mut self.selected,Some(i),row.name);
                        }
                        for (i,row) in self.profiles.iter().enumerate(){
                            ui.selectable_value(&mut self.selected,Some(self.candidates.len()+i),&row.name);
                        }
                        if !self.candidates.iter().any(Self::supported)&&self.profiles.is_empty(){
                            ui.small("No available agent. Refresh or add a profile.");
                        }
                    });
                let connect=ui.add_enabled(self.form.is_none()&&self.selected_launch().is_some(),egui::Button::new("Connect"));
                self.rendered_setup=Some((ui.ctx().viewport_id()!=egui::ViewportId::ROOT,
                    connect.enabled()&&ui.clip_rect().contains_rect(connect.rect)));
                if connect.clicked(){self.message=self.connect().err();}
            });
            if !self.busy(){
                egui::ScrollArea::vertical().id_salt("assistant_setup").max_height((ui.available_height()-32.0).max(0.0)).show(ui,|ui|{
                    egui::CollapsingHeader::new("Agent setup").default_open(self.selected.is_none()).show(ui,|ui|{
                    ui.horizontal_wrapped(|ui|{
                        if ui.add_enabled(self.scan.is_none(),egui::Button::new("Refresh")).clicked(){self.refresh(ui.ctx());}
                        if ui.add_enabled(self.profiles.len()<32,egui::Button::new("Add agent…")).clicked(){self.form=Some(Form::default());}
                        if self.scan.is_some(){ui.spinner();}
                    });
                    if let Some(i)=self.selected{
                        if let Some(row)=self.candidates.get(i).filter(|r|Self::supported(r)){
                            if self.profiles.len()<32&&ui.button("Copy selected profile").clicked(){
                                self.form=Some(Form{name:format!("{} (copy)",row.name),executable:row.executable.as_ref().unwrap().to_string_lossy().into_owned(),arguments:row.args.join("\n")});
                            }
                        }else if let Some(i)=i.checked_sub(self.candidates.len()).filter(|i|*i<self.profiles.len()){
                            if ui.button("Remove selected profile").clicked(){
                                self.profiles.remove(i);
                                self.selected=self.candidates.iter().position(Self::supported)
                                    .or_else(||(!self.profiles.is_empty()).then_some(self.candidates.len()));
                            }
                        }
                    }else if self.candidates.is_empty(){ui.small("Refresh to find installed agents.");}
                    if self.candidates.iter().any(|r|!Self::supported(r)){
                        egui::CollapsingHeader::new("Unavailable agents").default_open(false).show(ui,|ui|{
                            for row in self.candidates.iter().filter(|r|!Self::supported(r)){
                                ui.label(row.name);
                                if row.found{ui.small("Explicit executable required");}
                                else{ui.add(egui::Label::new(egui::RichText::new(row.install).monospace()).wrap().selectable(true));}
                            }
                        });
                    }
                    egui::CollapsingHeader::new("Advanced settings").default_open(false).show(ui,|ui|{
                        ui.small("Session profiles only. No automatic installation or login.");
                        ui.label("Working directory (optional, absolute)");
                        ui.add(egui::TextEdit::singleline(&mut self.directory).char_limit(4096).hint_text("Application directory if empty").desired_width(f32::INFINITY));
                        if let Some(launch)=self.selected_launch(){
                            ui.add(egui::Label::new(format!("Executable: {}",launch.executable.display())).wrap().selectable(true));
                            ui.small(format!("{} argument(s)",launch.arguments.len()));
                        }else if !self.directory.is_empty()&&!PathBuf::from(&self.directory).is_absolute(){
                            ui.colored_label(ui.visuals().error_fg_color,"Working directory must be absolute.");
                        }
                    });
                    });
                });
            }
        }
        if let Some(message)=&self.message{ui.colored_label(ui.visuals().error_fg_color,message);}
        self.show_form(ui.ctx());
        let (snap,approval)=self.chat.show(ui,editor,history,can_edit);
        self.rendered=Some((snap,self.chat.can_submit()));
        approval
    }
    fn show_form(&mut self,ctx:&egui::Context){
        let Some(form)=self.form.as_mut() else{return;};
        let mut open=true;let mut save=false;let mut cancel=false;
        egui::Window::new("Add agent").id(egui::Id::new("assistant-profile")).open(&mut open)
            .collapsible(false).resizable(true).default_width(430.0).show(ctx,|ui|{
                ui.label("Name");ui.add(egui::TextEdit::singleline(&mut form.name).char_limit(80));
                ui.label("Absolute executable path");ui.add(egui::TextEdit::singleline(&mut form.executable).char_limit(4096).desired_width(f32::INFINITY));
                ui.label("Arguments (one per line, not a shell command)");ui.add(egui::TextEdit::multiline(&mut form.arguments).char_limit(4096).desired_rows(3));
                ui.small("Do not enter passwords or tokens. Adding a profile does not start it.");
                ui.horizontal(|ui|{
                    cancel=ui.button("Cancel").clicked();
                    save=ui.add_enabled(form.profile().is_some(),egui::Button::new("Add")).clicked();
                });
            });
        if save{
            let form=self.form.take().unwrap();
            self.message=self.add_profile(&form).err();
        }else if cancel||!open{self.form=None;}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn candidate(id:&'static str,found:bool)->Candidate{
        let executable=if cfg!(windows){PathBuf::from(r"C:\tools\agent.exe")}else{PathBuf::from("/usr/bin/agent")};
        Candidate{id,name:id,found,executable:found.then_some(executable),args:Vec::new(),install:"install"}
    }
    fn rescan(setup:&mut Setup,rows:Vec<Candidate>){
        let (tx,rx)=mpsc::channel();
        tx.send(rows).unwrap();
        setup.scan=Some(rx);
        setup.poll();
    }
    #[test]
    fn refresh_preserves_available_identity_and_never_connects(){
        let mut setup=Setup::default();
        rescan(&mut setup,vec![candidate("missing",false),candidate("codex",true),candidate("copilot",true)]);
        assert_eq!(setup.selected_name(),Some("codex"));
        setup.selected=Some(2);
        rescan(&mut setup,vec![candidate("copilot",true),candidate("codex",true)]);
        assert_eq!(setup.selected_name(),Some("copilot"));
        rescan(&mut setup,vec![candidate("copilot",false),candidate("codex",true)]);
        assert_eq!(setup.selected_name(),Some("codex"));
        assert!(!setup.busy());
        rescan(&mut setup,vec![candidate("codex",false)]);
        assert!(setup.selected_launch().is_none());
        assert!(!setup.busy());
    }
    #[test]
    fn profile_requires_absolute_executable_and_no_shell_wrapper(){
        let mut form=Form{name:"test".into(),executable:"relative".into(),arguments:"a\nb".into()};
        assert!(form.profile().is_none());
        form.executable=if cfg!(windows){r"C:\tools\agent.exe".into()}else{"/usr/bin/agent".into()};
        assert_eq!(form.profile().unwrap().arguments,vec!["a","b"]);
        form.arguments="a\tb".into();assert!(form.profile().is_none());
        #[cfg(windows)]{form.executable=r"C:\tools\agent.cmd".into();assert!(form.profile().is_none());}
    }
}
