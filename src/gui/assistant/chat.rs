//! Local Assistant view. Transcript, paths and provider options stay in the window.
use eframe::egui;
// Adapted from Forge CAD Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 (MIT).
use crate::assistant::{ConfigStatus,Phase,connection::{Command,Connection,Launch,Snapshot}};
use std::time::Duration;
use super::{context::Draft, transcript};
use super::super::editor::Editor;

#[derive(Default)]
pub(super) struct Chat {
    connection:Option<Connection>,
    prompt:String,
    pending:Option<(u64,bool)>,
    message:Option<String>,
    context:Draft,
    pub(super) rendered_prompt:Option<String>,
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
        Ok(())
    }
    pub(super) fn disconnect(&self){
        if let Some(c)=&self.connection{c.disconnect();}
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
    pub(super) fn set_prompt(&mut self,text:&str){self.prompt=text.to_owned();}
    pub(super) fn submit_current_prompt(&mut self,editor:&Editor)->Result<(),String>{
        if !self.context_ready(){return Err("Assistant is not ready".into());}
        if self.prompt.trim().is_empty(){return Err("Enter a question".into());}
        let text=self.context.compose(&self.prompt,editor)?;
        let size=self.snapshot().prompt_frame_size(&text).ok_or("Assistant is not ready")?;
        if size>crate::assistant::MAX_REQUEST{return Err("Serialized request exceeds 32 KiB. Shorten the question or remove context.".into());}
        self.submit(Command::Prompt(text))
    }
    pub(super) fn submit(&mut self,command:Command)->Result<(),String>{
        if self.pending.is_some(){return Err("Awaiting agent acknowledgement".into());}
        let clear=matches!(&command,Command::Prompt(_));
        let id=self.connection.as_mut().ok_or("Agent is disconnected")?.submit(command)?;
        self.pending=Some((id,clear)); self.message=None; Ok(())
    }
    pub(super) fn show(&mut self,ui:&mut egui::Ui,editor:&Editor)->std::sync::Arc<Snapshot>{
        self.rendered_prompt=None;
        self.repaint(ui.ctx());
        let snap=self.snapshot();
        if let Some((id,clear))=self.pending{
            if let Some((ack,ok))=snap.acknowledged{
                if ack==id{
                    self.pending=None;
                    if ok&&clear{self.prompt.clear();self.clear_context();}
                }
            }
            if !self.active(){self.pending=None;}
        }
        let active=self.active();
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
        if self.connection.is_none(){return snap;}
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
                ui.small("Add API entries from Help > CBPF API reference.");
            });
            let r=ui.add_enabled(ready,egui::TextEdit::multiline(&mut self.prompt).font(egui::FontId::proportional(15.0))
                .desired_rows(3).desired_width(f32::INFINITY).char_limit(4096).hint_text("Message the Assistant…"));
            let shortcut=r.has_focus()&&ui.input(|i|i.modifiers.command&&i.key_pressed(egui::Key::Enter));
            let composed=self.context.compose(&self.prompt,editor);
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
        transcript::show(ui,&snap);
        if send_prompt{
            if let Err(error)=self.submit_current_prompt(editor){self.message=Some(error);}
        }else if let Some(command)=command{
            if let Err(error)=self.submit(command){self.message=Some(error);}
        }
        snap
    }
    pub(super) fn snapshot(&self)->std::sync::Arc<Snapshot>{
        self.connection.as_ref().map(Connection::snapshot).unwrap_or_default()
    }
}
