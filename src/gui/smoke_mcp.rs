//! Fixed executable check of the actual local MCP listener and desktop.
//! The HTTP peer does not access the workbench, transport or source directly.
use super::view::View;
use crate::connection::{Client,State};
use axum::{body::{Body,to_bytes},http::{HeaderMap,Request as HttpRequest,StatusCode}};
use eframe::egui;
use hyper_util::rt::TokioIo;
use serde_json::{Value,json};
use std::{net::{SocketAddr,TcpStream},thread::{self,JoinHandle},time::Duration};

pub(super) async fn post(address:SocketAddr,token:Option<&str>,session:Option<&str>,value:Value)
    ->(StatusCode,HeaderMap,Value){
    let socket=tokio::net::TcpStream::connect(address).await.unwrap();
    let (mut sender,connection)=hyper::client::conn::http1::handshake(TokioIo::new(socket)).await.unwrap();
    let task=tokio::spawn(async move{let _=connection.await;});
    let mut builder=HttpRequest::builder().method("POST").uri("/mcp")
        .header("Host",address.to_string()).header("Accept","application/json, text/event-stream")
        .header("Content-Type","application/json").header("MCP-Protocol-Version","2025-11-25");
    if let Some(token)=token{builder=builder.header("Authorization",format!("Bearer {token}"));}
    if let Some(session)=session{builder=builder.header("Mcp-Session-Id",session);}
    let body=value.to_string();
    let request=builder.header("Content-Length",body.len().to_string()).body(Body::from(body)).unwrap();
    let reply=sender.send_request(request).await.unwrap();
    let status=reply.status();
    let headers=reply.headers().clone();
    let bytes=to_bytes(Body::new(reply.into_body()),1024*1024).await.unwrap();
    drop(sender);
    let _=task.await;
    (status,headers,serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}


struct Peer {
    address:SocketAddr,
    credential:String,
    session:Option<String>,
    next_id:u64,
}

impl Peer {
    async fn rpc(&mut self,method:&str,params:Value)->Result<Value,String>{
        let id=self.next_id;
        self.next_id+=1;
        let (status,_,reply)=post(self.address,Some(&self.credential),self.session.as_deref(),
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})).await;
        if status!=StatusCode::OK||reply["id"]!=id||reply.to_string().contains(&self.credential){
            return Err(format!("Invalid local MCP {method} response"));
        }
        Ok(reply)
    }

    async fn call(&mut self,name:&str)->Result<Value,String>{
        let reply=self.rpc("tools/call",json!({"name":name,"arguments":{}})).await?;
        if reply.get("error").is_some()||reply["result"]["isError"]==true{
            return Err(format!("Local MCP {name} was refused"));
        }
        serde_json::from_str(reply["result"]["content"][0]["text"].as_str()
            .ok_or("Missing MCP result")?).map_err(|_|"Invalid MCP result".into())
    }

    async fn refuse(&mut self,name:&str,args:Value)->Result<(),String>{
        let reply=self.rpc("tools/call",json!({"name":name,"arguments":args})).await?;
        if reply.get("error").is_none()&&reply["result"]["isError"]!=true{
            return Err("Unexpectedly granted local MCP action".into());
        }
        Ok(())
    }

    async fn action(&mut self,name:&str,expected:&str)->Result<(u64,Value),String>{
        let submitted=self.call(name).await?;
        let id=submitted["action_id"].as_u64().ok_or("Missing submitted action ID")?;
        if submitted["status"]!="submitted"{return Err("Expected submitted action".into());}
        loop {
            let status=self.call("connection_status").await?;
            if status["state"]==expected&&status["pending_action_id"].is_null(){
                return Ok((id,status["observation"].clone()));
            }
            if status["state"]=="failed"||status["pending_action_id"].as_u64()!=Some(id){
                return Err(format!("Local MCP {name} did not complete"));
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    async fn initialize(&mut self)->Result<(),String>{
        let init=json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"remote-smoke","version":"1"}}});
        if post(self.address,None,None,init.clone()).await.0!=StatusCode::UNAUTHORIZED{
            return Err("Unauthenticated MCP request was not refused".into());
        }
        let (status,headers,reply)=post(self.address,Some(&self.credential),None,init).await;
        if status!=StatusCode::OK||reply["id"]!=1||reply["result"]["protocolVersion"]!="2025-11-25"
            ||reply.to_string().contains(&self.credential){return Err("MCP initialize failed".into());}
        self.session=headers.get("mcp-session-id").and_then(|v|v.to_str().ok()).map(str::to_owned);
        if post(self.address,Some(&self.credential),self.session.as_deref(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})).await.0!=StatusCode::ACCEPTED{
            return Err("MCP initialization notification failed".into());
        }
        let list=self.rpc("tools/list",json!({})).await?;
        let names=list["result"]["tools"].as_array().ok_or("Missing MCP catalogue")?.iter()
            .filter_map(|tool|tool["name"].as_str()).collect::<std::collections::BTreeSet<_>>();
        let expected=["connection_status","connection_connect","connection_check","connection_disconnect",
            "communication_list","parameters_list","run_result"].into_iter().collect::<std::collections::BTreeSet<_>>();
        if names!=expected{return Err("Unexpected MCP tool catalogue".into());}
        Ok(())
    }

    async fn observe(mut self)->Result<Value,String>{
        self.initialize().await?;
        self.refuse("model_run",json!({})).await?;
        self.refuse("parameters_apply",json!({})).await?;
        let parameters=self.call("parameters_list").await?;
        let result=self.call("run_result").await?;
        let communication=self.call("communication_list").await?;
        Ok(json!({"parameters":parameters,"run_result":result,"communication":communication,
            "ungranted_refused":true}))
    }

    async fn run(mut self)->Result<Value,String>{
        self.initialize().await?;
        if self.call("connection_status").await?!=json!({"state":"disconnected","pending_action_id":null,"observation":null}){
            return Err("Expected initially disconnected Remote".into());
        }
        self.refuse("model_run",json!({})).await?;
        self.refuse("connection_connect",json!({"port":1})).await?;
        self.refuse("parameters_list",json!({})).await?;
        self.refuse("run_result",json!({})).await?;
        let (connect,first)=self.action("connection_connect","connected").await?;
        let (check,checked)=self.action("connection_check","connected").await?;
        let (disconnect,closed)=self.action("connection_disconnect","disconnected").await?;
        let (reconnect,reopened)=self.action("connection_connect","connected").await?;
        if [connect,check,disconnect,reconnect]!=[1,2,3,4]||first!=checked||checked!=reopened
            ||!closed.is_null()||reopened["stable"]!=true||reopened["revision"].as_u64().is_none()
            ||reopened["document_id"].as_str().is_none_or(str::is_empty){
            return Err("MCP action identity or desktop observation changed".into());
        }
        let communication=self.call("communication_list").await?;
        let rows=communication["exchanges"].as_array().ok_or("Missing Communication exchanges")?;
        if rows.len()!=9||communication["omitted"]!=0{return Err("Unexpected CAD traffic".into());}
        for (index,(action_id,action)) in [(connect,"Connect"),(check,"Check"),(reconnect,"Connect")].into_iter().enumerate(){
            let group=&rows[index*3..index*3+3];
            for (row,operation) in group.iter().zip(["document.revision","document.list","document.revision"]){
                if row["action_id"]!=action_id||row["action"]!=action||row["operation"]!=operation
                    ||row["status"]!="Success"||row["duration_ms"].as_f64().is_none_or(|v|v<0.0){
                    return Err("MCP Communication action/operation mismatch".into());
                }
            }
        }
        Ok(json!({"action_ids":[connect,check,disconnect,reconnect],"observation":reopened,
            "communication":communication,"unauthorized_refused":true,"ungranted_refused":true,
            "invalid_arguments_refused":true,"missing_result_refused":true,"reconnect_verified":true}))
    }
}

fn spawn(address:SocketAddr,credential:String,read_model:bool)->Result<JoinHandle<Result<Value,String>>,String>{
    thread::Builder::new().name("mcp-smoke-peer".into()).spawn(move||{
        let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|_|"Could not start HTTP test peer".to_owned())?;
        runtime.block_on(async move{
            let peer=Peer{address,credential,session:None,next_id:2};
            tokio::time::timeout(Duration::from_secs(25),async move{
                if read_model{peer.observe().await}else{peer.run().await}
            }).await.map_err(|_|"Local MCP peer deadline".to_owned())?
        })
    }).map_err(|_|"Could not start HTTP test peer".into())
}

#[derive(Default)]
pub(super) struct Fixture {
    started:bool,
    address:Option<SocketAddr>,
    peer:Option<JoinHandle<Result<Value,String>>>,
    observed:Option<Value>,
    expected:Option<Value>,
    source:Option<(u64,String)>,
}

// The HTTP peer never receives this owner-side expectation.
fn model_observation(view:&mut View,client:&mut Client)->Result<Value,String>{
    if client.state()!=State::Connected||client.pending()||view.editor.tab_count()!=2
        ||view.editor.dirty_count()!=2{return Err("Expected completed model and two dirty tabs".into());}
    let args=json!({});
    Ok(json!({
        "parameters":view.dispatch_workbench(client,"parameters.list",&args)?,
        "run_result":view.dispatch_workbench(client,"run.result",&args)?,
        "communication":view.dispatch_workbench(client,"communication.list",&args)?
    }))
}

impl Fixture {
    pub(super) fn advance(&mut self,view:&mut View,client:&mut Client,ctx:&egui::Context,read_model:bool)
        ->Result<Option<Value>,String>{
        if !self.started{
            if view.local_mcp.active()||!view.local_mcp.stopped(){return Err("Unexpected initial grant".into());}
            if read_model{
                self.expected=Some(model_observation(view,client)?);
                self.source=Some((view.editor.active_id(),view.editor.text().to_owned()));
            }else if client.state()!=State::Disconnected{return Err("Unexpected initial state".into());}
            view.local_mcp.start(ctx);
            if !view.local_mcp.active(){return Err("Local grant did not start".into());}
            self.started=true;
            return Ok(None);
        }
        if self.observed.is_some(){
            if !view.local_mcp.stopped(){return Ok(None);}
            let address=self.address.ok_or("Missing test endpoint")?;
            if TcpStream::connect_timeout(&address,Duration::from_millis(100)).is_ok(){
                return Err("Disabled MCP endpoint still accepts connections".into());
            }
            let mut observed=self.observed.take().ok_or("Missing observation")?;
            observed["listener_disabled"]=json!(true);
            return Ok(Some(observed));
        }
        if self.peer.is_none(){
            if let Some((address,credential))=view.local_mcp.fixture_endpoint(){
                self.address=Some(address);
                self.peer=Some(spawn(address,credential,read_model)?);
            }
            return Ok(None);
        }
        if self.peer.as_ref().is_some_and(|peer|peer.is_finished()){
            let mut observed=self.peer.take().unwrap().join().map_err(|_|"Local MCP peer failed")??;
            if read_model{
                let expected=self.expected.as_ref().ok_or("Missing retained result expectation")?;
                let actual=model_observation(view,client)?;
                if &actual!=expected||["parameters","run_result","communication"].iter()
                    .any(|key|observed[*key]!=expected[*key])
                    ||self.source.as_ref()!=Some(&(view.editor.active_id(),view.editor.text().to_owned())){
                    return Err("MCP retained observation or source changed".into());
                }
                observed["no_cad_traffic"]=json!(true);
            }else{
                let snapshot=view.snapshot.as_ref().ok_or("No completed workbench observation")?;
                if client.state()!=State::Connected||client.pending()||!snapshot.stable()
                    ||observed["observation"]["document_id"]!=snapshot.document_id()
                    ||observed["observation"]["revision"]!=snapshot.revision()
                    ||!view.editor.text().is_empty()||view.editor.any_dirty()||view.editor.tab_count()!=1{
                    return Err("MCP result differs from the actual workbench".into());
                }
            }
            observed["source_unchanged"]=json!(true);
            observed["workbench_observation_verified"]=json!(true);
            self.observed=Some(observed);
            view.local_mcp.stop();
        }
        Ok(None)
    }
}
