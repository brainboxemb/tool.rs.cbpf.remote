//! Explicit local MCP test-session lifecycle and UI. No automatic server start.
use super::{incoming_mcp::Server,local_mcp_bridge::{TestOwner,catalogue}};
use eframe::egui;
use serde_json::Value;
use std::time::Duration;

#[derive(Default)]
pub(super) struct LocalMcp {
    pub(super) open:bool,
    owner:Option<TestOwner>,
    server:Option<Server>,
    message:String,
}

impl LocalMcp {
    pub(super) fn active(&self)->bool { self.owner.is_some() }

    pub(super) fn start(&mut self,ctx:&egui::Context) {
        if self.server.is_some(){return;}
        let (owner,client)=TestOwner::new();
        match Server::start(client,catalogue(),ctx.clone()) {
            Ok(server)=>{self.owner=Some(owner);self.server=Some(server);self.message.clear();}
            Err(error)=>{self.message=error;}
        }
    }

    // The deterministic executable check receives the same fresh in-memory
    // grant. No endpoint or credential is persisted or emitted by the check.
    pub(super) fn fixture_endpoint(&self)->Option<(std::net::SocketAddr,String)>{
        let server=self.server.as_ref()?;
        Some((server.ready_address()?,server.copy_token()))
    }

    pub(super) fn stopped(&self)->bool{self.owner.is_none()&&self.server.is_none()}

    pub(super) fn stop(&mut self) {
        if let Some(mut owner)=self.owner.take(){owner.revoke();}
        if let Some(server)=&mut self.server{server.shutdown();}
    }

    pub(super) fn poll(&mut self,ctx:&egui::Context,dispatch:impl FnMut(&str,&Value)->Result<Value,String>){
        let failed=self.server.as_mut().and_then(|server|server.poll().err());
        if let Some(error)=failed{self.message=error;self.stop();}
        if self.server.as_ref().is_some_and(Server::finished){
            if self.owner.is_some(){self.message="Local MCP listener stopped; access revoked.".into();}
            self.stop();
            self.server=None;
        }
        if let Some(owner)=&mut self.owner{
            if owner.poll(dispatch){ctx.request_repaint();}
        }
        if self.server.as_ref().is_some_and(|server|!server.ready()){
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    pub(super) fn draw(&mut self,ctx:&egui::Context,blocked:bool) {
        if !self.open{return;}
        let mut open=self.open;
        egui::Window::new("MCP Server (local)").open(&mut open)
            .collapsible(false).resizable(true).default_width(430.0)
            .show(ctx,|ui|{
                ui.label("Trusted local testing client — explicit grant.");
                ui.label("Connection actions and retained results only. Source editing, model Run and Apply are not granted.");
                if let Some(server)=&self.server{
                    if server.ready(){
                        ui.label("Enabled");
                        ui.monospace(server.url());
                        if ui.button("Copy connection details").clicked(){ctx.copy_text(server.connection_details());}
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Copy Codex config").clicked(){ctx.copy_text(server.codex_config());}
                            if ui.button("Copy Claude config").clicked(){ctx.copy_text(server.claude_config());}
                            if ui.button("Copy token").clicked(){ctx.copy_text(server.copy_token());}
                        });
                        ui.label("Keep the bearer private. Configuration templates use CBPF_REMOTE_MCP_TOKEN.");
                    }else{ui.label(if server.stopping(){"Stopping…"}else{"Starting…"});}
                    if !server.stopping()&&ui.button("Disable local MCP").clicked(){self.stop();}
                }else if ui.add_enabled(!blocked,egui::Button::new("Enable local MCP")).clicked(){
                    self.start(ctx);
                }
                if !self.message.is_empty(){ui.colored_label(ui.visuals().error_fg_color,&self.message);}
                ui.label("Closing this dialog leaves the grant enabled. Disable it explicitly or close Remote to revoke it.");
            });
        self.open=open;
    }
}
impl Drop for LocalMcp{fn drop(&mut self){self.stop();}}
