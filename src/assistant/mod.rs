//! Isolated Assistant conversation state. No process, network, file or MCP authority.
//! Inspired by SolidCraft's ChatBackend/event and AcpBackend separation.
// Adapted from Forge CAD Remote 6a236ac32bbc6cfce22b17c67fce7bf1191732b3 (MIT).
// See LICENSES/forge-cad-remote-MIT.txt.
pub mod wire;
#[cfg(test)]
mod model_access;
#[cfg(test)]
mod model_bridge;
#[cfg(test)]
mod grant;
#[cfg(any(target_os="linux",windows))]
pub mod discovery;
#[cfg(any(target_os="linux",windows))]
pub mod connection;
#[cfg(any(target_os="linux",windows))]
mod transport;

use serde_json::{Value, json};

const MAX_TEXT: usize = 64 * 1024;
pub(crate) const MAX_PROMPT: usize = 16 * 1024;
pub(crate) const MAX_REQUEST: usize = 32 * 1024;
const MAX_EVENTS: usize = 256;

// Application guidance, not a tool grant or a security boundary. The old
// Forge Remote used the same negotiated startup-context mechanism.
const MODEL_ROLE: &str = "You are the CBPF Remote Assistant for ForgeScript CAD models: Python source using the CBPF modeling API (for example, from cbpf import Box). Work on the model source, not direct SolidCraft commands. This preview provides no model_create, model_update, model_validate, API lookup, filesystem, terminal or CAD tools to your session. Use only the exact CBPF API documentation and source explicitly included by the user. If needed documentation is missing, ask for the relevant entry from Help > CBPF API reference instead of guessing. Return a complete proposed Python model in a fenced python block for review. Do not claim that a model was created, validated, measured or run by Remote unless actual Remote evidence is supplied. Do not use shell commands, scan directories, write files or call external SolidCraft tools as a fallback. Agent-authored source must not run through the trusted native evaluator; isolated WASM execution is not yet available in this preview. Explain this limitation, do not suggest bypassing it. Keep answers concise.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Disconnected,
    Initializing,
    CreatingSession,
    Ready,
    Configuring,
    Prompting,
    Cancelling,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus { Pending, InProgress, Completed, Failed }

/// Provider-neutral events; tool titles are untrusted display text, never authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Text(String),
    Tool { id: String, title: String, status: ToolStatus },
    PermissionDenied,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { State, Protocol, Limit, Remote, Unsupported }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConfigStatus { #[default] Idle, Pending, Confirmed, Rejected }

/// Completion belongs to the exact correlated prompt reply, not to streamed text.
/// An agent can reply end_turn after a local cancellation; that is not normal completion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub stop_reason: String,
    pub locally_cancelled: bool,
}
impl Completion {
    pub fn normal(&self) -> bool { self.stop_reason == "end_turn" && !self.locally_cancelled }
}

#[derive(Default)]
pub struct Session {
    phase: Phase,
    system_prompt: bool,
    initial_context: bool,
    role: Option<&'static str>,
    #[cfg(test)]
    mcp_http: bool,
    #[cfg(test)]
    grant: Option<grant::McpGrant>,
    next_id: u64,
    pending: Option<u64>,
    session: Option<String>,
    events: Vec<Event>,
    text_bytes: usize,
    completion: Option<Completion>,
    config: Vec<wire::ConfigOption>,
    pending_config: Option<(String, String)>,
    config_status: ConfigStatus,
}

impl Session {
    pub fn phase(&self) -> Phase { self.phase }
    pub fn events(&self) -> &[Event] { &self.events }
    pub fn completion(&self) -> Option<&Completion> { self.completion.as_ref() }
    pub fn config(&self) -> &[wire::ConfigOption] { &self.config }
    pub fn config_status(&self) -> ConfigStatus { self.config_status }
    /// Only agent-advertised choices. A change is not confirmed until the correlated reply.
    pub fn set_config(&mut self, id: &str, value: &str) -> Result<Value, Error> {
        if self.phase != Phase::Ready { return Err(Error::State); }
        if !self.config.iter().any(|o| o.id == id && o.options.iter().any(|c| c.value == value)) {
            return Err(Error::Unsupported);
        }
        let params=wire::set_config_option_params(self.session.as_deref().ok_or(Error::State)?,id,value);
        let request=self.send(Phase::Configuring,"session/set_config_option",params)?;
        self.pending_config=Some((id.into(),value.into()));
        self.config_status=ConfigStatus::Pending;
        Ok(request)
    }

    /// The caller must allocate a fresh, isolated transport for every Session.
    pub fn initialize(&mut self, version: &str) -> Result<Value, Error> {
        if self.phase != Phase::Disconnected { return Err(Error::State); }
        self.send(Phase::Initializing, "initialize", wire::initialize_params(version))
    }

    /// Fixed application role only; no MCP server, source or attachment is shared.
    pub fn new_session(&mut self, cwd: &str) -> Result<Value, Error> {
        self.start_session(cwd,json!([]),MODEL_ROLE)
    }

    // Only the deterministic protocol tests may negotiate this grant until the
    // external provider and actual MCP listener have been qualified.
    #[cfg(test)]
    fn new_session_with_grant(&mut self,cwd:&str,grant:grant::McpGrant)->Result<Value,Error>{
        if !self.mcp_http{return Err(Error::Unsupported);}
        let request=self.start_session(cwd,json!([grant.server()]),grant.system_note())?;
        self.grant=Some(grant);
        Ok(request)
    }

    fn start_session(&mut self,cwd:&str,servers:Value,role:&'static str)->Result<Value,Error>{
        if self.phase != Phase::CreatingSession || self.pending.is_some() {
            return Err(Error::State);
        }
        if cwd.is_empty() || cwd.len() > 4096 { return Err(Error::Limit); }
        let mut params=json!({"cwd":cwd,"mcpServers":servers});
        if self.system_prompt {
            params["systemPrompt"]=json!({"mode":"append","content":[{"type":"text","text":role}]});
        }
        let request=self.send(Phase::CreatingSession,"session/new",params)?;
        self.initial_context=!self.system_prompt;
        self.role=Some(role);
        Ok(request)
    }

    pub fn prompt(&mut self, text: &str) -> Result<Value, Error> {
        if self.phase != Phase::Ready { return Err(Error::State); }
        if text.trim().is_empty() || text.len() > MAX_PROMPT { return Err(Error::Limit); }
        let params = self.prompt_params(text)?;
        // Reject an oversized wire request before discarding the previous reply.
        let request = self.send(Phase::Prompting, "session/prompt", params)?;
        // A rejected oversized request must not consume the fallback context.
        self.initial_context=false;
        self.events.clear();
        self.text_bytes = 0;
        self.completion = None;
        Ok(request)
    }

    fn prompt_params(&self, text: &str) -> Result<Value, Error> {
        let mut prompt=Vec::with_capacity(2);
        if self.initial_context {prompt.push(json!({"type":"text","text":self.role.unwrap_or(MODEL_ROLE)}));}
        prompt.push(json!({"type":"text","text":text}));
        Ok(json!({"sessionId":self.session.as_ref().ok_or(Error::State)?,"prompt":prompt}))
    }

    /// The empty text request size describes the next prompt without exposing
    /// the provider session ID or request counter to the workbench.
    pub(super) fn prompt_overhead(&self) -> Option<usize> {
        if self.phase != Phase::Ready || self.pending.is_some() { return None; }
        let id = self.next_id.checked_add(1)?;
        Some(wire::request(id, "session/prompt", self.prompt_params("").ok()?).to_string().len())
    }

    pub fn cancel(&mut self) -> Result<Value, Error> {
        if self.phase != Phase::Prompting { return Err(Error::State); }
        self.phase = Phase::Cancelling;
        Ok(wire::notification("session/cancel",json!({"sessionId":self.session.as_ref().ok_or(Error::State)?})))
    }

    /// Consume already decoded messages from this session's transport only.
    /// A future transport must enforce framing, duplicate-key rejection and bounds
    /// before parsing; this type is not a JSON-RPC endpoint or security sandbox.
    /// Some incoming requests require a reply; none can cause local side effects.
    pub fn receive(&mut self, message: &Value) -> Result<Option<Value>, Error> {
        if matches!(self.phase, Phase::Disconnected | Phase::Failed) { return Err(Error::State); }
        #[cfg(test)]
        if self.grant.as_ref().is_some_and(|grant|grant.echoed(message)){
            self.disconnect();return Err(Error::Protocol);
        }
        let result = self.receive_inner(message);
        #[cfg(test)]
        if self.grant.as_ref().is_some_and(|grant|self.events.iter().any(|event|match event{
            Event::Text(text)=>grant.echoed_text(text),
            Event::Tool{title,..}=>grant.echoed_text(title),
            _=>false,
        })){
            self.disconnect();return Err(Error::Protocol);
        }
        if result.is_err() {
            self.phase = Phase::Failed; self.pending = None; self.pending_config=None;
            #[cfg(test)]
            {self.grant=None;}
            if self.config_status==ConfigStatus::Pending { self.config_status=ConfigStatus::Rejected; }
        }
        result
    }

    /// Revoke this object permanently; use a new Session with a fresh transport.
    pub fn disconnect(&mut self) {
        self.phase = Phase::Failed;
        self.pending = None;
        self.session = None;
        self.role=None;
        #[cfg(test)]
        {self.grant=None;self.mcp_http=false;}
        self.events.clear();
        self.text_bytes = 0;
        self.completion = None;
        self.config.clear(); self.pending_config=None; self.config_status=ConfigStatus::Idle;
    }

    fn send(&mut self, phase: Phase, method: &str, params: Value) -> Result<Value, Error> {
        if self.pending.is_some() { return Err(Error::State); }
        let id = self.next_id.checked_add(1).ok_or(Error::Limit)?;
        let request = wire::request(id, method, params);
        if request.to_string().len() > MAX_REQUEST { return Err(Error::Limit); }
        self.next_id = id;
        self.pending = Some(id);
        self.phase = phase;
        Ok(request)
    }

    fn receive_inner(&mut self, message: &Value) -> Result<Option<Value>, Error> {
        if !message.is_object() || message["jsonrpc"] != "2.0" { return Err(Error::Protocol); }
        if let Some(method) = message.get("method") {
            let method = method.as_str().ok_or(Error::Protocol)?;
            if message.get("result").is_some() || message.get("error").is_some() { return Err(Error::Protocol); }
            if let Some(id) = message.get("id") {
                if !(id.is_i64() || id.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 256)) {
                    return Err(Error::Protocol);
                }
                // Do not infer permission from agent-provided titles or tool IDs.
                if method == "session/request_permission" {
                    if self.matches_session(&message["params"]) && self.phase == Phase::Prompting {
                        self.push(Event::PermissionDenied)?;
                    }
                    return Ok(Some(wire::reply(id.clone(),json!({"outcome":{"outcome":"cancelled"}}))));
                }
                return Ok(Some(wire::reply_error(id.clone(),wire::METHOD_NOT_FOUND,"Unsupported client method")));
            }
            if method == "session/update" { self.update(&message["params"])?; }
            return Ok(None);
        }
        let id = message["id"].as_u64().ok_or(Error::Protocol)?;
        if self.pending != Some(id) { return Err(Error::Protocol); }
        let result = message.get("result");
        let error = message.get("error");
        match (result, error) {
            (None, Some(e)) if e["code"].is_i64() && e["message"].is_string() => {
                if self.phase==Phase::Configuring && e["code"].as_i64()!=Some(wire::AUTH_REQUIRED) {
                    self.pending_config=None; self.config_status=ConfigStatus::Rejected; self.phase=Phase::Ready;
                } else { return Err(Error::Remote); }
            }
            (Some(v), None) if v.is_object() => self.accept_result(v)?,
            _ => return Err(Error::Protocol),
        }
        self.pending = None;
        Ok(None)
    }

    fn accept_result(&mut self, result: &Value) -> Result<(), Error> {
        match self.phase {
            Phase::Initializing if result["protocolVersion"].as_u64() == Some(wire::PROTOCOL_VERSION) => {
                self.system_prompt=wire::supports_system_prompt(result);
                #[cfg(test)]
                {self.mcp_http=result["agentCapabilities"]["mcpCapabilities"]["http"]==true;}
                self.phase = Phase::CreatingSession;
            }
            Phase::CreatingSession => {
                self.session = Some(identifier(&result["sessionId"])?);
                match wire::config_options(result) {
                    wire::ConfigParse::Snapshot(options)=>self.config=options,
                    wire::ConfigParse::Absent=>self.config.clear(),
                    wire::ConfigParse::Invalid=>return Err(Error::Protocol),
                }
                self.phase = Phase::Ready;
            }
            Phase::Configuring => {
                let (id,value)=self.pending_config.take().ok_or(Error::State)?;
                let wire::ConfigParse::Snapshot(options)=wire::config_options(result) else{return Err(Error::Protocol)};
                // The reply may change dependent options or report a different confirmed choice.
                self.config_status=if options.iter().any(|o|o.id==id&&o.current_value==value){
                    ConfigStatus::Confirmed
                }else{ConfigStatus::Rejected};
                self.config=options;self.phase=Phase::Ready;
            }
            Phase::Prompting | Phase::Cancelling if result["stopReason"].as_str().is_some_and(|s| !s.is_empty() && s.len() <= 128) => {
                self.push(Event::Ended)?;
                self.completion = Some(Completion {
                    stop_reason: result["stopReason"].as_str().ok_or(Error::Protocol)?.to_owned(),
                    locally_cancelled: self.phase == Phase::Cancelling,
                });
                self.phase = Phase::Ready;
            }
            _ => return Err(Error::Protocol),
        }
        Ok(())
    }

    fn matches_session(&self, params: &Value) -> bool {
        self.session.as_deref().is_some_and(|s| params["sessionId"].as_str() == Some(s))
    }

    fn update(&mut self, params: &Value) -> Result<(), Error> {
        if !self.matches_session(params) { return Ok(()); }
        let update = &params["update"];
        if update["sessionUpdate"]=="config_option_update" {
            // Notifications never acknowledge a pending request. Its correlated authoritative
            // result must settle the change, including any dependent options.
            if matches!(self.phase,Phase::Ready|Phase::Prompting) {
                let wire::ConfigParse::Snapshot(options)=wire::config_options(update) else{return Err(Error::Protocol)};
                self.config=options;
            }
            return Ok(());
        }
        // Late text/tool updates after cancel/end are inert.
        if self.phase != Phase::Prompting { return Ok(()); }
        match update["sessionUpdate"].as_str().ok_or(Error::Protocol)? {
            "agent_message_chunk" => {
                let content = &update["content"];
                if content["type"] != "text" { return Ok(()); }
                let text = content["text"].as_str().ok_or(Error::Protocol)?;
                if text.len() > MAX_TEXT.saturating_sub(self.text_bytes) { return Err(Error::Limit); }
                self.text_bytes += text.len();
                // Coalesce consecutive chunks to keep streaming updates cheap.
                if let Some(Event::Text(previous)) = self.events.last_mut() {
                    previous.push_str(text);
                } else {
                    self.push(Event::Text(text.to_owned()))?;
                }
            }
            "tool_call" | "tool_call_update" => {
                let id = identifier(&update["toolCallId"])?;
                let status = match update["status"].as_str() {
                    Some("pending") => Some(ToolStatus::Pending),
                    Some("in_progress") => Some(ToolStatus::InProgress),
                    Some("completed") => Some(ToolStatus::Completed),
                    Some("failed") => Some(ToolStatus::Failed),
                    None if update["status"].is_null() => None,
                    _ => return Err(Error::Protocol),
                };
                let title: Option<String> = update["title"].as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.chars().take(256).collect());
                // ACP sends deltas, often without title/status. Keep one bounded
                // transcript entry per tool ID, in first-seen order, for this turn.
                // Transport frame/byte quotas still apply to every notification.
                if let Some(Event::Tool { title: previous_title, status: previous_status, .. }) =
                    self.events.iter_mut().find(|event| matches!(event, Event::Tool { id: existing, .. } if existing == &id))
                {
                    if let Some(title) = title { *previous_title = title; }
                    if let Some(status) = status { *previous_status = status; }
                } else {
                    self.push(Event::Tool { id, title: title.unwrap_or_default(),
                        status: status.unwrap_or(ToolStatus::Pending) })?;
                }
            }
            _ => {} // Unsupported updates are not interpreted as commands.
        }
        Ok(())
    }

    fn push(&mut self, event: Event) -> Result<(), Error> {
        if self.events.len() >= MAX_EVENTS { return Err(Error::Limit); }
        self.events.push(event);
        Ok(())
    }
}

fn identifier(value: &Value) -> Result<String, Error> {
    value.as_str().filter(|s| !s.is_empty() && s.len() <= 256)
        .map(str::to_owned).ok_or(Error::Protocol)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Session {
        let mut s = Session::default();
        let init = s.initialize("test").unwrap();
        assert_eq!(init["params"]["clientCapabilities"]["terminal"], false);
        assert_eq!(init["params"]["clientCapabilities"]["fs"]["writeTextFile"], false);
        s.receive(&wire::reply(init["id"].clone(),json!({"protocolVersion":1,
            "agentCapabilities":{"sessionCapabilities":{"systemPrompt":{}}}}))).unwrap();
        let new = s.new_session("/isolated").unwrap();
        assert_eq!(new["params"]["mcpServers"],json!([]));
        assert_eq!(new["params"]["systemPrompt"],json!({"mode":"append","content":[{"type":"text","text":MODEL_ROLE}]}));
        s.receive(&wire::reply(new["id"].clone(),json!({"sessionId":"s"}))).unwrap();
        assert_eq!(s.phase(),Phase::Ready);
        s
    }

    fn chunk(session: &str, text: &str) -> Value {
        wire::notification("session/update",json!({"sessionId":session,
            "update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":text}}}))
    }

    #[test]
    fn former_authoring_grant_negotiates_exact_http_and_role(){
        use super::grant::McpGrant;
        let token="ab".repeat(32);
        assert!(McpGrant::new(0,token.clone()).is_none());
        assert!(McpGrant::new(12345,"secret".into()).is_none());
        for (supported,system) in [(true,true),(true,false),(false,true)]{
            let mut s=Session::default();
            let init=s.initialize("test").unwrap();
            let mut capabilities=json!({"mcpCapabilities":{"http":supported}});
            if system{capabilities["sessionCapabilities"]=json!({"systemPrompt":{}});}
            s.receive(&wire::reply(init["id"].clone(),json!({"protocolVersion":1,"agentCapabilities":capabilities}))).unwrap();
            let grant=McpGrant::new(12345,token.clone()).unwrap();
            let role=grant.system_note();
            let request=s.new_session_with_grant("/isolated",grant);
            if !supported{
                assert_eq!(request,Err(Error::Unsupported));
                assert_eq!(s.new_session("/isolated").unwrap()["params"]["mcpServers"],json!([]));
                continue;
            }
            let request=request.unwrap();
            assert_eq!(request["params"]["mcpServers"],json!([{"type":"http","name":"forge_remote",
                "url":"http://127.0.0.1:12345/mcp",
                "headers":[{"name":"Authorization","value":format!("Bearer {token}")}]}]));
            assert!(role.contains("api_index")&&role.contains("model_validate"));
            assert!(role.contains("Autonomous Run and CAD inspection are not available"));
            if system{assert_eq!(request["params"]["systemPrompt"]["content"][0]["text"],role);}
            else{assert!(request["params"].get("systemPrompt").is_none());}
            s.receive(&wire::reply(request["id"].clone(),json!({"sessionId":"s"}))).unwrap();
            let prompt=s.prompt("make a plate").unwrap();
            let blocks=prompt["params"]["prompt"].as_array().unwrap();
            assert_eq!(blocks.len(),if system{1}else{2});
            if !system{assert_eq!(blocks[0]["text"],role);}
            assert_eq!(blocks.last().unwrap()["text"],"make a plate");
            s.receive(&chunk("s",&token[..32])).unwrap();
            assert!(s.receive(&chunk("s",&token[32..])).is_err());
            assert_eq!(s.phase(),Phase::Failed);
            assert!(s.events().is_empty());
            assert!(s.grant.is_none());
        }
    }

    #[test]
    fn streams_and_cancels_without_any_tool_authority() {
        let mut s = ready();
        let p = s.prompt("make a box").unwrap();
        s.receive(&chunk("wrong","ignored")).unwrap();
        s.receive(&chunk("s","Hello ")).unwrap();
        s.receive(&chunk("s","world")).unwrap();
        assert_eq!(s.events(), &[Event::Text("Hello world".into())]);
        let call = wire::request(88,"session/request_permission",json!({"sessionId":"s","toolCall":{"title":"trusted?"}}));
        let reply = s.receive(&call).unwrap().unwrap();
        assert_eq!(reply["result"]["outcome"]["outcome"],"cancelled");
        let fs = s.receive(&wire::request(89,"fs/write_text_file",json!({}))).unwrap().unwrap();
        assert_eq!(fs["error"]["code"],wire::METHOD_NOT_FOUND);
        assert_eq!(s.cancel().unwrap()["method"],"session/cancel");
        s.receive(&chunk("s","late")).unwrap();
        s.receive(&wire::reply(p["id"].clone(),json!({"stopReason":"cancelled"}))).unwrap();
        assert_eq!(s.events(),&[Event::Text("Hello world".into()),Event::PermissionDenied,Event::Ended]);
        assert_eq!(s.phase(),Phase::Ready);
    }

    #[test]
    fn completion_is_correlated_and_cancellation_is_never_normal() {
        for (reason, cancel, expected) in [
            ("end_turn", false, true), ("end_turn", true, false),
            ("cancelled", true, false), ("max_tokens", false, false),
            ("refusal", false, false), ("other", false, false),
        ] {
            let mut s = ready();
            let request = s.prompt("question").unwrap();
            assert!(s.completion().is_none());
            s.receive(&chunk("s", "partial")).unwrap();
            assert!(s.completion().is_none());
            if cancel { s.cancel().unwrap(); }
            s.receive(&wire::reply(request["id"].clone(),json!({"stopReason":reason}))).unwrap();
            let completed = s.completion().unwrap().clone();
            assert_eq!(completed.stop_reason, reason);
            assert_eq!(completed.locally_cancelled, cancel);
            assert_eq!(completed.normal(), expected);
            assert_eq!(s.prompt(""), Err(Error::Limit));
            assert_eq!(s.completion(), Some(&completed));
            s.prompt("next").unwrap();
            assert!(s.completion().is_none());
        }
        let mut s = ready();
        let request = s.prompt("question").unwrap();
        assert_eq!(s.receive(&wire::reply(json!(request["id"].as_u64().unwrap() + 1),
            json!({"stopReason":"end_turn"}))), Err(Error::Protocol));
        assert!(s.completion().is_none());
    }

    #[test]
    fn rejects_version_and_stale_response() {
        let mut s = Session::default();
        let i = s.initialize("test").unwrap();
        assert_eq!(s.receive(&wire::reply(i["id"].clone(),json!({"protocolVersion":2}))),Err(Error::Protocol));
        assert_eq!(s.phase(),Phase::Failed);
        let mut s = ready();
        s.prompt("test").unwrap();
        assert_eq!(s.receive(&wire::reply(json!(1),json!({"stopReason":"end_turn"}))),Err(Error::Protocol));
        assert_eq!(s.phase(),Phase::Failed);
    }

    #[test]
    fn bounds_transcript_and_rejects_malformed_envelopes() {
        let mut s = ready();
        s.prompt("test").unwrap();
        s.receive(&chunk("s",&"x".repeat(MAX_TEXT))).unwrap();
        assert_eq!(s.receive(&chunk("s","x")),Err(Error::Limit));
        let mut s = ready();
        let p = s.prompt("test").unwrap();
        assert_eq!(s.receive(&json!({"jsonrpc":"2.0","id":p["id"],"result":{},"error":{}})),Err(Error::Protocol));
        let mut s = ready();
        s.disconnect();
        assert_eq!(s.receive(&chunk("s","old")),Err(Error::State));
    }

    #[test]
    fn tool_deltas_coalesce_and_preserve_missing_fields() {
        let mut s = ready();
        let prompt = s.prompt("test").unwrap();
        let tool = |update:Value|wire::notification("session/update",json!({"sessionId":"s","update":update}));
        s.receive(&tool(json!({"sessionUpdate":"tool_call","toolCallId":"t","title":"Inspect","status":"in_progress"}))).unwrap();
        s.receive(&chunk("s","Before ")).unwrap();
        for _ in 0..MAX_EVENTS*2 {
            s.receive(&tool(json!({"sessionUpdate":"tool_call_update","toolCallId":"t","content":[]}))).unwrap();
        }
        assert_eq!(s.events()[0],Event::Tool{id:"t".into(),title:"Inspect".into(),status:ToolStatus::InProgress});
        s.receive(&tool(json!({"sessionUpdate":"tool_call","toolCallId":"u","title":"Other"}))).unwrap();
        s.receive(&tool(json!({"sessionUpdate":"tool_call_update","toolCallId":"t","status":"completed"}))).unwrap();
        s.receive(&tool(json!({"sessionUpdate":"tool_call_update","toolCallId":"u","title":"Updated"}))).unwrap();
        s.receive(&chunk("s","after")).unwrap();
        s.receive(&wire::reply(prompt["id"].clone(),json!({"stopReason":"end_turn"}))).unwrap();
        assert_eq!(s.events(),&[
            Event::Tool{id:"t".into(),title:"Inspect".into(),status:ToolStatus::Completed},
            Event::Text("Before ".into()),
            Event::Tool{id:"u".into(),title:"Updated".into(),status:ToolStatus::Pending},
            Event::Text("after".into()),Event::Ended]);
        assert_eq!(s.phase(),Phase::Ready);
        s.prompt("new turn").unwrap();
        s.receive(&tool(json!({"sessionUpdate":"tool_call_update","toolCallId":"t","status":"pending"}))).unwrap();
        assert_eq!(s.events(),&[Event::Tool{id:"t".into(),title:String::new(),status:ToolStatus::Pending}]);
    }

    #[test]
    fn distinct_tool_events_remain_bounded() {
        let mut s = ready();
        s.prompt("test").unwrap();
        let tool = |id:usize|wire::notification("session/update",json!({"sessionId":"s","update":{
            "sessionUpdate":"tool_call","toolCallId":format!("t{id}"),"title":"Inspect","status":"in_progress"}}));
        for i in 0..MAX_EVENTS { s.receive(&tool(i)).unwrap(); }
        s.receive(&tool(0)).unwrap();
        assert_eq!(s.events().len(),MAX_EVENTS);
        assert_eq!(s.receive(&tool(MAX_EVENTS)),Err(Error::Limit));
        assert_eq!(s.phase(),Phase::Failed);
    }

    #[test]
    fn text_prompt_has_no_implicit_user_context_after_negotiated_role() {
        let mut s = ready();
        assert_eq!(s.prompt(""), Err(Error::Limit));
        assert_eq!(s.prompt("  "), Err(Error::Limit));
        assert_eq!(s.prompt(&"x".repeat(MAX_PROMPT + 1)), Err(Error::Limit));
        let text = "  explicit prompt\n";
        let request = s.prompt(text).unwrap();
        assert_eq!(request["params"], json!({"sessionId":"s",
            "prompt":[{"type":"text","text":text}]}));
    }

    #[test]
    fn unsupported_startup_role_uses_first_real_prompt_only(){
        let mut s=Session::default();
        let init=s.initialize("test").unwrap();
        s.receive(&wire::reply(init["id"].clone(),json!({"protocolVersion":1}))).unwrap();
        let new=s.new_session("/isolated").unwrap();
        assert_eq!(new["params"],json!({"cwd":"/isolated","mcpServers":[]}));
        s.receive(&wire::reply(new["id"].clone(),json!({"sessionId":"s"}))).unwrap();
        let user="make a round plate, diameter 40 mm, thickness 5 mm";
        let overhead=s.prompt_overhead().unwrap();
        assert_eq!(s.prompt(&"\u{0001}".repeat(MAX_PROMPT)),Err(Error::Limit));
        assert_eq!(s.prompt_overhead(),Some(overhead));
        let p=s.prompt(user).unwrap();
        assert_eq!(p["params"]["prompt"],json!([{"type":"text","text":MODEL_ROLE},{"type":"text","text":user}]));
        assert_eq!(p.to_string().len(),overhead+user.len());
        s.receive(&wire::reply(p["id"].clone(),json!({"stopReason":"end_turn"}))).unwrap();
        assert_eq!(s.prompt("next").unwrap()["params"]["prompt"],json!([{"type":"text","text":"next"}]));
    }

    #[test]
    fn oversized_escaped_prompt_preserves_ready_session_and_reply() {
        let mut s = ready();
        let first = s.prompt("first").unwrap();
        s.receive(&chunk("s", "previous reply")).unwrap();
        s.receive(&wire::reply(first["id"].clone(), json!({"stopReason":"end_turn"}))).unwrap();
        let previous = s.events().to_vec();
        // U+0001 encodes to six bytes in the JSON string, despite one UTF-8 byte in the input.
        let too_large = format!("x{}", "\u{0001}".repeat(MAX_PROMPT - 1));
        assert_eq!(too_large.len(), MAX_PROMPT);
        assert_eq!(s.prompt(&too_large), Err(Error::Limit));
        assert_eq!(s.phase(), Phase::Ready);
        assert_eq!(s.events(), previous.as_slice());
        assert_eq!(s.pending, None);
        let retry = s.prompt("corrected").unwrap();
        assert_eq!(retry["id"].as_u64(), Some(first["id"].as_u64().unwrap() + 1));
        assert!(s.events().is_empty());
        s.receive(&wire::reply(retry["id"].clone(), json!({"stopReason":"end_turn"}))).unwrap();
        assert_eq!(s.phase(), Phase::Ready);
    }

    #[test]
    fn exact_serialized_request_limit_is_inclusive() {
        let mut s = ready();
        let id = s.next_id + 1;
        let size = |text: &str| wire::request(id, "session/prompt",
            json!({"sessionId":"s","prompt":[{"type":"text","text":text}]})).to_string().len();
        let overhead = size("");
        assert_eq!(s.prompt_overhead(), Some(overhead));
        let remaining = MAX_REQUEST - overhead;
        let text = format!("{}{}", "\u{0001}".repeat(remaining / 6), "x".repeat(remaining % 6));
        assert!(text.len() < MAX_PROMPT);
        assert_eq!(size(&text), MAX_REQUEST);
        assert_eq!(s.prompt(&(text.clone() + "x")), Err(Error::Limit));
        assert_eq!(s.phase(), Phase::Ready);
        assert_eq!(s.prompt(&text).unwrap().to_string().len(), MAX_REQUEST);
    }

    #[test]
    fn upstream_config_options_are_provider_defined() {
        let v = json!({"configOptions":[{"type":"select","id":"model","name":"Model","currentValue":"a",
            "options":[{"value":"a","name":"A"},{"value":"b","name":"B"}]}]});
        let wire::ConfigParse::Snapshot(options) = wire::config_options(&v) else { panic!("expected snapshot") };
        assert_eq!(options[0].current_value,"a");
        assert_eq!(options[0].options.len(),2);
        assert_eq!(wire::config_options(&json!({"configOptions":false})),wire::ConfigParse::Invalid);
    }
    fn config_snapshot(current:&str)->Value {
        json!({"configOptions":[{"type":"select","id":"provider.model","name":"Model","category":"model",
            "currentValue":current,"options":[{"value":"fast","name":"Fast"},{"value":"smart","name":"Smart"}]}]})
    }

    #[test]
    fn config_is_agent_reported_confirmed_and_session_scoped() {
        let mut s=ready();
        let notice=|session:&str,current:&str| {
            let mut u=config_snapshot(current);
            u["sessionUpdate"]=json!("config_option_update");
            wire::notification("session/update",json!({"sessionId":session,"update":u}))
        };
        s.receive(&notice("other","smart")).unwrap();
        assert!(s.config().is_empty());
        s.receive(&notice("s","fast")).unwrap();
        assert_eq!(s.config()[0].current_value,"fast");
        assert_eq!(s.set_config("provider.model","not offered"),Err(Error::Unsupported));
        let p=s.set_config("provider.model","smart").unwrap();
        assert_eq!(p["method"],"session/set_config_option");
        assert_eq!(p["params"],json!({"sessionId":"s","configId":"provider.model","value":"smart"}));
        assert_eq!(s.config_status(),ConfigStatus::Pending);
        assert_eq!(s.prompt("not yet"),Err(Error::State));
        s.receive(&notice("s","smart")).unwrap();
        assert_eq!(s.config()[0].current_value,"fast");
        s.receive(&wire::reply_error(p["id"].clone(),-32001,"rejected")).unwrap();
        assert_eq!(s.config_status(),ConfigStatus::Rejected);
        assert_eq!(s.config()[0].current_value,"fast");
        assert_eq!(s.phase(),Phase::Ready);
        let p=s.set_config("provider.model","smart").unwrap();
        let mut result=config_snapshot("smart");
        result["configOptions"].as_array_mut().unwrap().push(json!({"type":"select","id":"effort","name":"Reasoning",
            "category":"thought_level","currentValue":"high","options":[{"value":"high","name":"High"}]}));
        s.receive(&wire::reply(p["id"].clone(),result)).unwrap();
        assert_eq!(s.config_status(),ConfigStatus::Confirmed);
        assert_eq!(s.config().len(),2);
        s.disconnect();
        assert!(s.config().is_empty());
        assert_eq!(s.config_status(),ConfigStatus::Idle);
    }

    #[test]
    fn malformed_or_stale_config_replies_fail_closed() {
        for stale in [false,true] {
            let mut s=ready();
            let mut u=config_snapshot("fast");u["sessionUpdate"]=json!("config_option_update");
            s.receive(&wire::notification("session/update",json!({"sessionId":"s","update":u}))).unwrap();
            let p=s.set_config("provider.model","smart").unwrap();
            let id=if stale{json!(1)}else{p["id"].clone()};
            assert_eq!(s.receive(&wire::reply(id,json!({"configOptions":false}))),Err(Error::Protocol));
            assert_eq!(s.phase(),Phase::Failed);
            assert_eq!(s.config()[0].current_value,"fast");
            assert_eq!(s.config_status(),ConfigStatus::Rejected);
        }
    }

}
