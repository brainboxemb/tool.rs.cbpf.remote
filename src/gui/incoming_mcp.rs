// Adapted from the previous Forge CAD Remote (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
//! Opt-in local workbench MCP. The network thread has no workspace or CAD access.
use axum::{Router, body::{Body,to_bytes}, extract::{ConnectInfo,State,Request},
    http::{StatusCode,header}, middleware::{self,Next}, response::{IntoResponse,Response}};
use eframe::egui;
use super::{local_mcp_bridge::{TestClient,PendingCall},mcp_http_policy as policy};
use hyper::{server::conn::http1,service::service_fn};
use hyper_util::rt::{TokioIo,TokioTimer};
use rmcp::{ErrorData,ServerHandler,RoleServer,
    model::{CallToolRequestParams,CallToolResponse,CallToolResult,ContentBlock,
        ListToolsResult,PaginatedRequestParams,ProtocolVersion,ServerCapabilities,ServerConfig,Tool},
    service::RequestContext,
    transport::streamable_http_server::{StreamableHttpServerConfig,StreamableHttpService,
        session::local::LocalSessionManager}};
use serde_json::{Value,json};
use std::{borrow::Cow,net::{Ipv4Addr,SocketAddr,TcpListener},sync::{Arc,mpsc},thread,time::Duration};
use tokio::{sync::{oneshot,Semaphore},task::JoinSet};
use tower::ServiceExt;

const WAIT:Duration=Duration::from_secs(4);
const CONNECTION_LIMIT:usize=4;
const CONNECTION_TIMEOUT:Duration=Duration::from_secs(10);

/// UI handle: startup and teardown are worker-owned. Dropping signals stop only.
pub struct Server {
    ready:Option<mpsc::Receiver<Result<Arc<policy::LocalEndpoint>,String>>>,
    endpoint:Option<Arc<policy::LocalEndpoint>>,
    stop:Option<oneshot::Sender<()>>,
    worker:thread::JoinHandle<()>,
}

impl Server {
    pub fn start(client:TestClient,catalogue:Value,ctx:egui::Context)->Result<Self,String>{
        let wake=ctx.clone();
        Self::spawn(move|ready,shutdown|{
            let startup=(||{
                let tools:ListToolsResult=serde_json::from_value(catalogue).map_err(|_|"Invalid tool catalogue")?;
                let listener=TcpListener::bind((Ipv4Addr::LOCALHOST,0)).map_err(|_|"Could not bind local MCP")?;
                listener.set_nonblocking(true).map_err(|_|"Could not configure local MCP")?;
                let address=listener.local_addr().map_err(|_|"Could not resolve MCP address")?;
                let mut random=[0;32];
                getrandom::fill(&mut random).map_err(|_|"Could not generate MCP credential")?;
                let endpoint=Arc::new(policy::LocalEndpoint::new(address,random).map_err(|_|"Invalid local endpoint")?);
                let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_|"Could not start MCP runtime")?;
                Ok::<_,&str>((runtime,listener,endpoint,tools))
            })();
            let (runtime,listener,endpoint,tools)=match startup{
                Ok(value)=>value,
                Err(error)=>{let _=ready.send(Err(error.into()));wake.request_repaint();return;}
            };
            let handler=Handler{client,tools:tools.tools.into(),ctx};
            runtime.block_on(async move{
                let Ok(listener)=tokio::net::TcpListener::from_std(listener) else{
                    let _=ready.send(Err("Could not register MCP listener".into()));wake.request_repaint();return;
                };
                let router=router(handler,endpoint.clone());
                if ready.send(Ok(endpoint)).is_err(){return;}
                wake.request_repaint();
                serve(listener,router,shutdown).await;
            });
        })
    }

    fn spawn(run:impl FnOnce(mpsc::SyncSender<Result<Arc<policy::LocalEndpoint>,String>>,oneshot::Receiver<()>)+Send+'static)->Result<Self,String>{
        let (stop,shutdown)=oneshot::channel();
        let (ready,started)=mpsc::sync_channel(1);
        let worker=thread::Builder::new().name("incoming-mcp".into())
            .spawn(move||run(ready,shutdown)).map_err(|_|"Could not start MCP worker")?;
        Ok(Self{ready:Some(started),endpoint:None,stop:Some(stop),worker})
    }

    /// Consume a startup result without waiting. A stopped handle cannot become ready.
    pub fn poll(&mut self)->Result<(),String>{
        if self.stopping(){return Ok(());}
        if let Some(rx)=&self.ready{
            match rx.try_recv(){
                Ok(result)=>{self.ready=None;self.endpoint=Some(result?);}
                Err(mpsc::TryRecvError::Empty)=>{}
                Err(mpsc::TryRecvError::Disconnected)=>return Err("MCP listener failed to start".into()),
            }
        }
        Ok(())
    }
    pub fn ready(&self)->bool{self.endpoint.is_some()&&!self.stopping()&&!self.finished()}
    pub fn stopping(&self)->bool{self.stop.is_none()}
    pub fn finished(&self)->bool{self.worker.is_finished()}
    pub fn running(&self)->bool{!self.finished()}
    fn endpoint(&self)->&policy::LocalEndpoint{self.endpoint.as_deref().expect("ready endpoint")}
    pub fn url(&self)->String{format!("http://{}/mcp",self.endpoint().address())}

    /// Deliberate UI clipboard action only. Never include in logs or control state.
    pub fn connection_details(&self)->String{
        json!({"url":self.url(),"headers":{"Authorization":format!("Bearer {}",self.endpoint().bearer_token())}}).to_string()
    }

    /// Configuration templates never contain the credential itself.
    pub fn codex_config(&self)->String{
        format!("[mcp_servers.cbpf_remote]\nurl = \"{}\"\nbearer_token_env_var = \"CBPF_REMOTE_MCP_TOKEN\"\n",self.url())
    }

    pub fn claude_config(&self)->String{
        json!({"mcpServers":{"cbpf_remote":{"type":"http","url":self.url(),
            "headers":{"Authorization":"Bearer ${CBPF_REMOTE_MCP_TOKEN}"}}}}).to_string()
    }

    /// Explicit local clipboard action only, never persisted or logged.
    pub fn copy_token(&self)->String{self.endpoint().bearer_token().to_string()}

    pub fn shutdown(&mut self){
        if let Some(stop)=self.stop.take(){let _=stop.send(());}
        self.ready=None;
        self.endpoint=None;
    }
}
impl Drop for Server{fn drop(&mut self){self.shutdown();}}

#[derive(Clone)]
struct Handler{
    client:TestClient,
    tools:Arc<[Tool]>,
    ctx:egui::Context,
}

impl ServerHandler for Handler{
    fn get_info(&self)->ServerConfig{
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }
    fn supported_protocol_versions(&self)->Cow<'static,[ProtocolVersion]>{
        Cow::Borrowed(&[ProtocolVersion::V_2026_07_28,ProtocolVersion::V_2025_11_25])
    }
    fn get_tool(&self,name:&str)->Option<Tool>{
        self.tools.iter().find(|t|t.name==name).cloned()
    }
    async fn list_tools(&self,_:Option<PaginatedRequestParams>,_:RequestContext<RoleServer>)->Result<ListToolsResult,ErrorData>{
        let pending=self.client.catalogue(WAIT).map_err(|_|unavailable())?;
        let value=self.receive(pending).await?;
        serde_json::from_value(value).map_err(|_|unavailable())
    }
    async fn call_tool(&self,request:CallToolRequestParams,_:RequestContext<RoleServer>)->Result<CallToolResponse,ErrorData>{
        let arguments=Value::Object(request.arguments.unwrap_or_default());
        let pending=self.client.call(&request.name,arguments,WAIT).map_err(|_|unavailable())?;
        let value=self.receive(pending).await?;
        Ok(CallToolResult::success(vec![ContentBlock::text(value.to_string())]).into())
    }
}
impl Handler{
    async fn receive(&self,pending:PendingCall)->Result<Value,ErrorData>{
        self.ctx.request_repaint();
        loop{
            if let Some(result)=pending.try_wait(){return result.map_err(|_|unavailable());}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}
fn unavailable()->ErrorData{ErrorData::invalid_params("Remote command unavailable or not granted",None)}

fn router(handler:Handler,endpoint:Arc<policy::LocalEndpoint>)->Router{
    let service:StreamableHttpService<Handler,LocalSessionManager>=StreamableHttpService::new(
        move||Ok(handler.clone()),Default::default(),StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false).with_json_response(true).with_sse_keep_alive(None));
    Router::new().route_service("/mcp",service).layer(middleware::from_fn_with_state(endpoint,admit))
}

async fn serve(listener:tokio::net::TcpListener,router:Router,mut shutdown:oneshot::Receiver<()>){
    let capacity=Arc::new(Semaphore::new(CONNECTION_LIMIT));
    let mut connections=JoinSet::new();
    loop{
        tokio::select!{
            biased;
            _=&mut shutdown=>break,
            _=connections.join_next(),if !connections.is_empty()=>{},
            accepted=listener.accept()=>{
                let Ok((stream,peer))=accepted else{break};
                let Ok(permit)=capacity.clone().try_acquire_owned() else{continue};
                let router=router.clone();
                connections.spawn(async move{
                    let _permit=permit;
                    let service=service_fn(move|request:hyper::Request<hyper::body::Incoming>|{
                        let mut request=request.map(Body::new);
                        request.extensions_mut().insert(ConnectInfo(peer));
                        router.clone().oneshot(request)
                    });
                    let mut builder=http1::Builder::new();
                    builder.keep_alive(false).max_headers(policy::MAX_HEADERS)
                        .max_buf_size(8192).timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(3));
                    let _=tokio::time::timeout(CONNECTION_TIMEOUT,
                        builder.serve_connection(TokioIo::new(stream),service)).await;
                });
            }
        }
    }
    connections.abort_all();
    while connections.join_next().await.is_some(){}
}

async fn admit(State(endpoint):State<Arc<policy::LocalEndpoint>>,req:Request,next:Next)->Response{
    let Some(ConnectInfo(peer))=req.extensions().get::<ConnectInfo<SocketAddr>>() else{
        return StatusCode::FORBIDDEN.into_response();
    };
    let headers:Vec<_>=req.headers().iter().map(|(k,v)|(k.as_str(),v.as_bytes())).collect();
    let mut budget=match endpoint.admit(*peer,req.method().as_str(),
        req.uri().path_and_query().map(|p|p.as_str()).unwrap_or(""),&headers){
        Ok(budget)=>budget,
        Err(policy::Denial::Unauthorized)=>return (StatusCode::UNAUTHORIZED,[(header::WWW_AUTHENTICATE,"Bearer")]).into_response(),
        Err(policy::Denial::Body)=>return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Err(policy::Denial::Peer|policy::Denial::Host|policy::Denial::Origin)=>return StatusCode::FORBIDDEN.into_response(),
        Err(_)=>return StatusCode::BAD_REQUEST.into_response(),
    };
    let (parts,body)=req.into_parts();
    let bytes=match tokio::time::timeout(Duration::from_secs(3),to_bytes(body,policy::MAX_BODY)).await{
        Ok(Ok(bytes))=>bytes,
        Ok(Err(_))=>return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Err(_)=>return StatusCode::REQUEST_TIMEOUT.into_response(),
    };
    if budget.consume(bytes.len()).is_err()||budget.finish().is_err(){return StatusCode::BAD_REQUEST.into_response();}
    match tokio::time::timeout(Duration::from_secs(5),next.run(Request::from_parts(parts,Body::from(bytes)))).await{
        Ok(response)=>response,
        Err(_)=>StatusCode::GATEWAY_TIMEOUT.into_response(),
    }
}

#[cfg(test)]
mod lifecycle_tests{
    use super::*;
    #[test]
    fn delayed_start_and_stop_do_not_wait_or_accept_late_ready(){
        let (release_start,wait_start)=mpsc::channel();
        let (release_exit,wait_exit)=mpsc::channel();
        let (entered,wait_entered)=mpsc::channel();
        let mut server=Server::spawn(move|ready,mut shutdown|{
            wait_start.recv_timeout(Duration::from_secs(5)).unwrap();
            let endpoint=Arc::new(policy::LocalEndpoint::new("127.0.0.1:12345".parse().unwrap(),[1;32]).unwrap());
            let _=ready.send(Ok(endpoint));
            entered.send(shutdown.try_recv().is_ok()).unwrap();
            wait_exit.recv_timeout(Duration::from_secs(5)).unwrap();
        }).unwrap();
        server.poll().unwrap();
        assert!(!server.ready()&&!server.finished());
        // The worker is deliberately blocked, so shutdown must return without join.
        server.shutdown();
        assert!(server.stopping()&&!server.finished());
        release_start.send(()).unwrap();
        assert!(wait_entered.recv_timeout(Duration::from_secs(2)).unwrap());
        server.poll().unwrap();
        assert!(!server.ready()&&!server.finished());
        release_exit.send(()).unwrap();
        let deadline=std::time::Instant::now()+Duration::from_secs(2);
        while !server.finished(){
            assert!(std::time::Instant::now()<deadline);
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn ready_is_published_only_after_worker_startup_result(){
        let (release,wait)=mpsc::channel();
        let mut server=Server::spawn(move|ready,shutdown|{
            wait.recv_timeout(Duration::from_secs(5)).unwrap();
            let endpoint=Arc::new(policy::LocalEndpoint::new("127.0.0.1:12345".parse().unwrap(),[1;32]).unwrap());
            ready.send(Ok(endpoint)).unwrap();
            let _=shutdown.blocking_recv();
        }).unwrap();
        server.poll().unwrap();
        assert!(!server.ready());
        release.send(()).unwrap();
        let deadline=std::time::Instant::now()+Duration::from_secs(2);
        while !server.ready(){
            server.poll().unwrap();
            assert!(std::time::Instant::now()<deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(server.url(),"http://127.0.0.1:12345/mcp");
        server.shutdown();
        assert!(!server.ready());
    }
}

#[cfg(test)]
mod protocol_tests {
    use super::*;
    use super::super::{local_mcp_bridge::{TestOwner,catalogue},view::View};
    use crate::connection::Worker;
    use axum::http::{HeaderMap,Request as HttpRequest};

    async fn post(address:SocketAddr,token:Option<&str>,session:Option<&str>,value:Value)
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

    #[tokio::test(flavor="current_thread")]
    async fn actual_http_mcp_calls_shared_workbench_owner(){
        let (mut owner,client)=TestOwner::new();
        let ctx=egui::Context::default();
        let mut server=Server::start(client,catalogue(),ctx).unwrap();
        let startup=std::time::Instant::now()+Duration::from_secs(5);
        while !server.ready(){
            server.poll().unwrap();
            assert!(std::time::Instant::now()<startup,"MCP startup timed out");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let address=server.endpoint().address();
        let credential=server.copy_token();
        let peer=tokio::spawn(async move{
            let init=json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"remote-test","version":"1"}}});
            assert_eq!(post(address,None,None,init.clone()).await.0,StatusCode::UNAUTHORIZED);
            let (status,headers,body)=post(address,Some(&credential),None,init).await;
            assert_eq!(status,StatusCode::OK);
            assert_eq!(body["id"],1);
            assert_eq!(body["result"]["protocolVersion"],"2025-11-25");
            // The server disables legacy HTTP sessions. A session header is
            // optional; forward one only if the negotiated server returns it.
            let session=headers.get("mcp-session-id").map(|v|v.to_str().unwrap().to_owned());
            let notification=json!({"jsonrpc":"2.0","method":"notifications/initialized"});
            assert_eq!(post(address,Some(&credential),session.as_deref(),notification).await.0,StatusCode::ACCEPTED);
            let list=json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}});
            let (status,_,body)=post(address,Some(&credential),session.as_deref(),list).await;
            assert_eq!(status,StatusCode::OK);
            let tools=body["result"]["tools"].as_array().expect("MCP tools/list result");
            let names=tools.iter().map(|tool|tool["name"].as_str().unwrap()).collect::<std::collections::BTreeSet<_>>();
            assert_eq!(names,["connection_status","connection_connect","connection_check","connection_disconnect",
                "communication_list","parameters_list","run_result"].into_iter().collect());
            assert!(!body.to_string().contains(&credential));
            let call=json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{
                "name":"connection_status","arguments":{}}});
            let (status,_,body)=post(address,Some(&credential),session.as_deref(),call).await;
            assert_eq!(status,StatusCode::OK);
            let observed:Value=serde_json::from_str(body["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
            assert_eq!(observed,json!({"state":"disconnected","pending_action_id":null}));
            assert!(!body.to_string().contains(&credential));
            let call=json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{
                "name":"connection_connect","arguments":{}}});
            let (status,_,body)=post(address,Some(&credential),session.as_deref(),call).await;
            assert_eq!(status,StatusCode::OK);
            let submitted:Value=serde_json::from_str(body["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
            assert_eq!(submitted["status"],"submitted");
            submitted["action_id"].as_u64().unwrap()
        });
        let (mut cad,worker)=Worker::start().unwrap();
        let mut view=View::default();
        let directory=tempfile::tempdir().unwrap();
        view.manual_connection=true;
        view.port="1".into();
        view.token_file=directory.path().to_str().unwrap().into();
        let deadline=std::time::Instant::now()+Duration::from_secs(10);
        let mut completed=None;
        while !peer.is_finished(){
            if let Some(event)=cad.poll(){completed=Some(event.id);view.apply(event);}
            owner.poll(|name,args|view.dispatch_workbench(&mut cad,name,args));
            assert!(std::time::Instant::now()<deadline,"MCP peer timed out");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let action=peer.await.unwrap();
        if completed.is_none(){
            let event=cad.wait(Duration::from_secs(5)).unwrap();
            completed=Some(event.id);view.apply(event);
        }
        assert_eq!(completed,Some(action));
        assert!(view.message.contains("regular file"));
        owner.revoke();
        server.shutdown();
        worker.shutdown().unwrap();
    }
}
