//! Local Assistant view. Transcript, paths and provider options stay in the window.
use eframe::egui;
// Adapted from Forge CAD Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 (MIT).
use crate::assistant::{ConfigStatus,Phase,connection::{Command,Connection,Launch,Snapshot}};
use std::time::Duration;
use super::{changed_range, context::Draft, proposal::Proposals, transcript};
use super::super::{editor::{Editor,RunSource},history::History};

struct Pending {
    id: u64,
    clear_prompt: bool,
    bind_source: bool,
}

#[derive(Default)]
pub(super) struct Chat {
    connection:Option<Connection>,
    prompt:String,
    pending:Option<Pending>,
    message:Option<String>,
    context:Draft,
    proposals:Proposals,
    pub(super) rendered_prompt:Option<String>,
    pub(super) rendered_review:Option<(u64,usize,bool)>,
}
impl Chat {
    pub(super) fn active(&self)->bool{
        self.connection.as_ref().is_some_and(|c|!c.finished())
    }
    pub(super) fn start(&mut self,launch:Launch) -> Result<(),String>{
        if self.active(){return Err("Disconnect before reconnecting".into());}
        let connection=Connection::start(launch)?;
        self.connection=Some(connection);self.pending=None;self.message=None;
        self.prompt.clear();
        self.clear_context();
        self.proposals=Proposals::default();self.rendered_review=None;
        Ok(())
    }
    pub(super) fn disconnect(&mut self){
        if let Some(c)=&self.connection{c.disconnect();}
        self.pending=None;self.clear_context();
        self.proposals=Proposals::default();self.rendered_review=None;
    }
    pub(super) fn repaint(&self,ctx:&egui::Context){
        if self.active(){ctx.request_repaint_after(Duration::from_millis(50));}
    }
    pub(super) fn can_submit(&self)->bool{self.active()&&self.pending.is_none()}
    pub(super) fn context_ready(&self)->bool {
        self.can_submit() && self.snapshot().phase == Phase::Ready
    }
    pub(super) fn clear_context(&mut self) {
        self.context = Draft::default();
        self.rendered_prompt = None;
    }
    pub(super) fn has_context(&self)->bool { self.context.has_context() }
    pub(super) fn capture_source(&mut self,editor:&Editor)->Result<(),String>{
        if !self.context_ready(){return Err("Assistant is not ready".into());}
        self.context.capture_source(editor)
    }
    pub(super) fn add_reference(&mut self,id:&str)->Result<(),String>{
        if !self.context_ready(){return Err("Assistant is not ready".into());}
        self.context.add_reference(id)
    }
    pub(super) fn add_run_result(&mut self,history:&History,editor:&Editor,id:u64)->Result<(),String>{
        if !self.context_ready(){return Err("Assistant is not ready".into());}
        let run=history.capture_assistant_result(editor,id)?;
        let snapshot=self.snapshot();
        self.context.add_run_result(run,&self.prompt,|text|snapshot.prompt_frame_size(text))
    }
    pub(super) fn set_prompt(&mut self,text:&str){self.prompt=text.to_owned();}
    pub(super) fn submit_current_prompt(&mut self,editor:&Editor,history:&History)->Result<(),String>{
        if !self.context_ready(){return Err("Assistant is not ready".into());}
        if self.prompt.trim().is_empty(){return Err("Enter a question".into());}
        let text=self.context.compose(&self.prompt,editor,history)?;
        let size=self.snapshot().prompt_frame_size(&text).ok_or("Assistant is not ready")?;
        if size>crate::assistant::MAX_REQUEST{return Err("Serialized request exceeds 32 KiB. Shorten the question or remove context.".into());}
        self.enqueue(Command::Prompt(text),true)
    }
    pub(super) fn submit(&mut self,command:Command)->Result<(),String>{
        self.enqueue(command,false)
    }
    fn enqueue(&mut self,command:Command,bind_source:bool)->Result<(),String>{
        if self.pending.is_some(){return Err("Awaiting agent acknowledgement".into());}
        let clear=matches!(&command,Command::Prompt(_));
        let id=self.connection.as_mut().ok_or("Agent is disconnected")?.submit(command)?;
        self.pending=Some(Pending{id,clear_prompt:clear,bind_source}); self.message=None; Ok(())
    }
    pub(super) fn show(&mut self,ui:&mut egui::Ui,editor:&Editor,history:&History,can_edit:bool)->(std::sync::Arc<Snapshot>,Option<u64>){
        self.rendered_prompt=None;
        self.rendered_review=None;
        self.repaint(ui.ctx());
        let snap=self.snapshot();
        if let Some(pending)=self.pending.as_ref(){
            if let Some((ack,ok))=snap.acknowledged{
                if ack==pending.id{
                    let pending=self.pending.take().expect("matched command");
                    if ok&&pending.clear_prompt{
                        if pending.bind_source{
                            if let Some(source)=self.context.take_source(){self.proposals.bind(ack,source,&snap);}
                        }
                        self.prompt.clear();self.clear_context();
                    }
                }
            }
        }
        let active=self.active();
        if !active||matches!(snap.phase,Phase::Disconnected|Phase::Failed){
            self.pending=None;
            self.proposals=Proposals::default();
        }
        self.proposals.reconcile(&snap);
        ui.separator();
        let mut command=None;
        let mut send_prompt=false;
        ui.horizontal(|ui|{
            let label=match snap.phase{Phase::Prompting=>"Working",Phase::Ready=>"Ready",Phase::Failed=>"Connection failed",Phase::Cancelling=>"Stopping",Phase::Configuring=>"Updating settings",Phase::Disconnected=>"Disconnected",_=>"Connecting"};
            ui.label(label);
            let r=ui.add_enabled(active,egui::Button::new("Disconnect"));
            if r.clicked(){self.disconnect();}
        });
        if let Some(error)=snap.error.as_ref().or(self.message.as_ref()){
            ui.colored_label(ui.visuals().error_fg_color,error);
        }
        if self.connection.is_none(){return (snap,None);}
        let ready=self.can_submit()&&snap.phase==Phase::Ready;
        if !snap.config.is_empty(){
            ui.add_enabled_ui(ready,|ui|ui.horizontal_wrapped(|ui|{
                for (i,option) in snap.config.iter().enumerate(){
                    let name=option.options.iter().find(|c|c.value==option.current_value)
                        .map(|c|c.name.as_str()).unwrap_or(&option.current_value);
                    egui::ComboBox::from_id_salt(("assistant_config",i))
                        .width(140.0).selected_text(format!("{} · {}",option.name,name))
                        .show_ui(ui,|ui|{
                            for choice in &option.options{
                                let r=ui.selectable_label(choice.value==option.current_value,&choice.name)
                                    .on_hover_text(&choice.description);
                                if r.clicked()&&choice.value!=option.current_value{
                                    command=Some(Command::Config(option.id.clone(),choice.value.clone()));
                                }
                            }
                        }).response.on_hover_text(format!("{} · {}\n{}",option.name,name,option.description));
                }
            }));
            if snap.config_status==ConfigStatus::Pending{ui.small("Waiting for agent confirmation…");}
            if snap.config_status==ConfigStatus::Rejected{ui.small("Agent did not accept the requested setting.");}
        }
        // Like SolidCraft, the composer occupies a bottom panel; only the
        // conversation scrolls. A resize changes available transcript height.
        egui::Panel::bottom("assistant_composer").resizable(false).show(ui,|ui|{
            ui.add_enabled_ui(ready,|ui|{
                ui.horizontal_wrapped(|ui|{
                    if ui.button(if self.context.source_info().is_some(){"Recapture source"}else{"Include active source"}).clicked(){
                        self.message=self.capture_source(editor).err();
                    }
                    if self.context.source_info().is_some()&&ui.small_button("Remove source").clicked(){
                        self.context.remove_source();self.message=None;
                    }
                });
                if let Some((title,dirty))=self.context.source_info(){
                    ui.small(format!("Captured: {title}{}",if dirty{" (unsaved)"}else{""}));
                }
                let mut remove=None;
                if !self.context.entries().is_empty(){
                    egui::ScrollArea::vertical().id_salt("assistant_selected_entries").max_height(75.0).show(ui,|ui|{
                        for (i,id) in self.context.entries().iter().enumerate(){
                            ui.horizontal_wrapped(|ui|{
                                ui.small(id);
                                if ui.small_button("Remove").clicked(){remove=Some(i);}
                            });
                        }
                    });
                }
                if let Some(i)=remove{self.context.remove_reference(i);self.message=None;}
                if let Some((id,kind))=self.context.run_info(){
                    ui.horizontal_wrapped(|ui|{
                        ui.small(format!("Selected {kind} #{id}"));
                        if ui.small_button("Remove result").clicked(){self.context.remove_run_result();self.message=None;}
                    });
                    ui.small("Diagnostics may contain local paths or source text. Review the exact preview before sending.");
                }
                ui.small("Add API entries from Help > CBPF API reference, or a retained result from Runs.");
            });
            let r=ui.add_enabled(ready,egui::TextEdit::multiline(&mut self.prompt).font(egui::FontId::proportional(15.0))
                .desired_rows(3).desired_width(f32::INFINITY).char_limit(4096).hint_text("Message the Assistant…"));
            let shortcut=r.has_focus()&&ui.input(|i|i.modifiers.command&&i.key_pressed(egui::Key::Enter));
            let composed=self.context.compose(&self.prompt,editor,history);
            let frame_bytes=composed.as_ref().ok().and_then(|text|snap.prompt_frame_size(text));
            if self.context.has_context(){
                match &composed{
                    Ok(text)=>{
                        ui.small(format!("Exact message preview · {} / {} UTF-8 bytes",text.len(),crate::assistant::MAX_PROMPT));
                        if let Some(size)=frame_bytes{ui.small(format!("Serialized request: {size} / {} bytes",crate::assistant::MAX_REQUEST));}
                        egui::ScrollArea::vertical().id_salt("assistant_context_preview").max_height(100.0)
                            .show(ui,|ui|{
                                ui.add(egui::Label::new(egui::RichText::new(text).monospace()).wrap().selectable(true));
                            });
                        self.rendered_prompt=Some(text.clone());
                    }
                    Err(error)=>{ui.colored_label(ui.visuals().error_fg_color,error);}
                }
            }
            if frame_bytes.is_some_and(|size|size>crate::assistant::MAX_REQUEST){
                ui.colored_label(ui.visuals().error_fg_color,"Serialized request exceeds 32 KiB.");
            }
            let can_send=ready&&!self.prompt.trim().is_empty()&&composed.is_ok()
                &&frame_bytes.is_some_and(|size|size<=crate::assistant::MAX_REQUEST);
            ui.horizontal(|ui|{
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if snap.phase==Phase::Prompting||snap.phase==Phase::Cancelling{
                        let r=ui.add_enabled(self.can_submit()&&snap.phase==Phase::Prompting,egui::Button::new("Stop"));
                        if r.clicked(){command=Some(Command::Cancel);}
                    }else{
                        let r=ui.add_enabled(can_send,egui::Button::new("Send"));
                        if r.clicked()||(can_send&&shortcut){send_prompt=true;}
                    }
                });
            });
        });
        let selected=transcript::show(ui,&snap,&self.proposals,editor,ready);
        if let Some((id,section))=selected{
            if let Err(error)=self.select_proposal(editor,id,section){self.message=Some(error);}
        }
        let approval=self.show_review(ui.ctx(),editor,ready&&can_edit);
        if send_prompt{
            if let Err(error)=self.submit_current_prompt(editor,history){self.message=Some(error);}
        }else if let Some(command)=command{
            if let Err(error)=self.submit(command){self.message=Some(error);}
        }
        (snap,approval)
    }
    pub(super) fn select_proposal(&mut self,editor:&Editor,id:u64,section:usize)->Result<(),String>{
        if !self.context_ready(){return Err("Assistant is not ready.".into());}
        let snap=self.snapshot();
        self.proposals.select(&snap,editor,id,section)
    }
    pub(super) fn proposal_text(&self,editor:&Editor)->Option<(&str,&str,bool)>{
        self.proposals.review(editor).map(|r|(r.original,r.replacement,r.current))
    }
    pub(super) fn dismiss_proposal(&mut self){self.proposals.dismiss();self.rendered_review=None;}
    pub(super) fn approval_id(&self,editor:&Editor)->Option<u64>{self.proposals.review(editor).map(|r|r.approval_id)}
    pub(super) fn take_approved(&mut self,editor:&Editor,id:u64)->Result<(RunSource,String),String>{
        if !self.context_ready(){return Err("Assistant is not ready.".into());}
        let snap=self.snapshot();
        let approved=self.proposals.take_approved(&snap,editor,id)?;
        self.rendered_review=None;
        Ok(approved)
    }
    fn show_review(&mut self,ctx:&egui::Context,editor:&Editor,can_edit:bool)->Option<u64>{
        let Some(review)=self.proposals.review(editor) else{return None;};
        let identity=(review.turn,review.section,review.current);
        let mut open=true;let mut dismiss=false;let mut rendered=false;let mut approval=None;
        egui::Window::new("Assistant source proposal").id(egui::Id::new("assistant-source-proposal"))
            .open(&mut open).default_width(620.0).resizable(true).show(ctx,|ui|{
                rendered=true;
                ui.label("Review before applying. No save or Run follows acceptance.");
                if editor.dirty(){ui.strong("Applying replaces unsaved text in the active source tab.");}
                let delta=changed_range::changed_range(review.original,review.replacement);
                ui.small(format!("Changed range (not a minimal diff): {} identical lines before, {} after; {} old / {} new lines in between.",
                    changed_range::lines(delta.prefix),changed_range::lines(delta.suffix),
                    changed_range::lines(delta.original),changed_range::lines(delta.replacement)));
                if !review.current{
                    ui.colored_label(ui.visuals().warn_fg_color,"The active source differs from the original capture. Dismiss this proposal or return to that exact source.");
                }
                ui.strong("Original source");
                egui::ScrollArea::both().id_salt("proposal-original").max_height(150.0).show(ui,|ui|{
                    ui.add(egui::Label::new(egui::RichText::new(review.original).monospace()).selectable(true));
                });
                ui.separator();ui.strong("Proposed replacement");
                egui::ScrollArea::both().id_salt("proposal-replacement").max_height(150.0).show(ui,|ui|{
                    ui.add(egui::Label::new(egui::RichText::new(review.replacement).monospace()).selectable(true));
                });
                ui.separator();
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Dismiss").clicked(){dismiss=true;}
                    if ui.add_enabled(can_edit&&review.current,egui::Button::new("Apply to editor (without save or run)")).clicked(){
                        approval=Some(review.approval_id);
                    }
                });
            });
        if rendered{self.rendered_review=Some(identity);}
        if !open||dismiss{self.dismiss_proposal();return None;}
        approval
    }
    pub(super) fn snapshot(&self)->std::sync::Arc<Snapshot>{
        self.connection.as_ref().map(Connection::snapshot).unwrap_or_default()
    }
}
