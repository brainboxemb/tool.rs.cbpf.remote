"""Deterministic local ACP peer; adapted from Forge CAD Remote (MIT)."""
# See LICENSES/forge-cad-remote-MIT.txt.
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import traceback


def read():
    line=sys.stdin.buffer.readline()
    assert line, "client closed early"
    return json.loads(line.decode("utf-8"))


def send(message):
    sys.stdout.buffer.write((json.dumps(message,separators=(",",":"),ensure_ascii=False)+"\n").encode("utf-8"))
    sys.stdout.buffer.flush()


def reply(request,result):
    send({"jsonrpc":"2.0","id":request["id"],"result":result})


def update(kind,**fields):
    send({"jsonrpc":"2.0","method":"session/update","params":{
        "sessionId":"fixture","update":{"sessionUpdate":kind,**fields}}})


def options(current):
    return [{"type":"select","id":"model","name":"Model","category":"model",
             "currentValue":current,"options":[{"value":"fast","name":"Fast"},
                                               {"value":"smart","name":"Smart"}]}]


def main():
    path=Path(__file__).resolve()
    path.with_suffix(".started").write_text("fixture entered",encoding="utf-8")
    marker=path.with_suffix(".expected_cwd")
    expected=Path(marker.read_text(encoding="utf-8")).resolve() if marker.exists() else path.parent
    # Windows resolves an explicit verbatim path differently from an ordinary
    # drive path. Check actual directory identity, not the spelling of the path.
    assert Path.cwd().samefile(expected), (str(Path.cwd()), str(expected))
    assert all(name not in os.environ for name in (
        "FORGE_REMOTE_CONTROL_TOKEN","FORGE_REMOTE_CONTROL_PORT","FORGE_REMOTE_MCP_TOKEN","SOLIDCRAFT_CONTROL_DIR"))
    helper=subprocess.Popen([sys.executable,"-c",
        "import signal,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); time.sleep(120)"],
        **({"creationflags":subprocess.CREATE_NO_WINDOW,"stdin":sys.stdin,"stdout":sys.stdout,"stderr":sys.stderr} if os.name=="nt" else {}))
    path.with_suffix(".launched").write_text(json.dumps({"pid":os.getpid(),"helper":helper.pid}),encoding="utf-8")
    init=read()
    assert init["method"]=="initialize"
    assert init["params"]["clientCapabilities"]["fs"]=={"readTextFile":False,"writeTextFile":False}
    assert init["params"]["clientCapabilities"]["terminal"] is False
    reply(init,{"protocolVersion":1,"agentCapabilities":{"mcpCapabilities":{"http":True},"sessionCapabilities":{"systemPrompt":{}}}})
    new=read()
    assert new["method"]=="session/new"
    cwd=Path(new["params"]["cwd"])
    assert cwd.is_absolute() and cwd.samefile(expected), (str(cwd), str(expected))
    assert new["params"]["mcpServers"] == []
    assert set(new["params"]) == {"cwd", "mcpServers", "systemPrompt"}
    role=new["params"]["systemPrompt"]
    assert role["mode"]=="append" and len(role["content"])==1
    assert role["content"][0]["type"]=="text"
    note=role["content"][0]["text"]
    assert all(phrase in note for phrase in ("ForgeScript","CBPF modeling API","no model_create","Do not use shell commands","isolated WASM execution is not yet available"))
    assert "private source" not in note
    reply(new,{"sessionId":"fixture","configOptions":options("fast")})
    if path.with_suffix(".feedback").is_file():
        prompt=read()
        assert prompt["method"]=="session/prompt"
        params=prompt["params"]
        assert set(params)=={"sessionId","prompt"} and params["sessionId"]=="fixture"
        assert len(params["prompt"])==1 and params["prompt"][0]["type"]=="text"
        text=params["prompt"][0]["text"]
        prefix="CBPF context (JSON):\n"
        assert text.startswith(prefix)
        data=json.loads(text[len(prefix):])
        assert set(data)=={"question","run_result"} and data["question"]=="Explain the measured model"
        result=data["run_result"]
        assert set(result)=={"kind","outcome","geometry","parameters","diagnostic"}
        assert result["kind"]=="Run" and result["outcome"]=="succeeded"
        geometry=result["geometry"]
        assert geometry["available"] is True and geometry["body_count"]==1
        assert abs(geometry["bodies"][0]["volume_mm3"]-6.0)<=.001
        path.with_suffix(".received").write_bytes(text.encode("utf-8"))
        update("agent_message_chunk",content={"type":"text","text":"Feedback received\n```python\nmodel = Box(9, 9, 9)\n```"})
        reply(prompt,{"stopReason":"end_turn"})
        path.with_suffix(".complete").write_text("exact result received",encoding="utf-8")
        assert sys.stdin.buffer.read()==b""
        return
    config=read()
    assert config["method"]=="session/set_config_option"
    assert config["params"]=={"sessionId":"fixture","configId":"model","value":"smart"}
    reply(config,{"configOptions":options("smart")})
    first=read()
    assert first["method"]=="session/prompt"
    assert first["params"]=={"sessionId":"fixture","prompt":[{"type":"text","text":"first turn"}]}
    update("agent_message_chunk",content={"type":"text","text":"First response"})
    update("tool_call",toolCallId="streamed-tool",title="Inspect model",status="in_progress")
    for _ in range(300):
        update("tool_call_update",toolCallId="streamed-tool",content=[])
    update("tool_call_update",toolCallId="streamed-tool",status="completed")
    time.sleep(2.0)
    reply(first,{"stopReason":"end_turn"})
    second=read()
    assert second["method"]=="session/prompt"
    assert second["params"]=={"sessionId":"fixture","prompt":[{"type":"text","text":"second turn"}]}
    update("agent_message_chunk",content={"type":"text","text":"Second response"})
    send({"jsonrpc":"2.0","id":"write","method":"fs/write_text_file","params":{
        "sessionId":"fixture","path":str(path.parent/"not-granted.txt"),"content":"not granted"}})
    refused=read()
    assert refused["id"]=="write" and refused["error"]["code"]==-32601
    send({"jsonrpc":"2.0","id":"permission","method":"session/request_permission","params":{
        "sessionId":"fixture","toolCall":{"title":"Pretend operation"},
        "options":[{"optionId":"allow","name":"Allow","kind":"allow_once"}]}})
    permission=read()
    assert permission["id"]=="permission" and permission["result"]["outcome"]["outcome"]=="cancelled"
    cancel=read()
    assert cancel["method"]=="session/cancel" and cancel["params"]=={"sessionId":"fixture"}
    update("agent_message_chunk",content={"type":"text","text":"late"})
    reply(second,{"stopReason":"cancelled"})
    context=path.with_suffix(".context")
    if context.is_file():
        third=read()
        assert third["method"]=="session/prompt"
        params=third["params"]
        assert set(params)=={"sessionId","prompt"} and params["sessionId"]=="fixture"
        assert len(params["prompt"])==1 and params["prompt"][0]["type"]=="text"
        text=params["prompt"][0]["text"]
        prefix="CBPF context (JSON):\n"
        assert text.startswith(prefix)
        actual=json.loads(text[len(prefix):])
        expected=json.loads(context.read_text(encoding="utf-8"))
        assert actual==expected, "Synthetic context differs: "+repr(actual)
        answer="Context received\n```python\nfrom cbpf import Box\nmodel = Box(1, 2, 3)\n```\n```py\nfrom cbpf import Box\nmodel = Box(4, 5, 6)\n```\n```sh\nnot a source proposal\n```\n```python\nunfinished"
        update("agent_message_chunk",content={"type":"text","text":answer})
        reply(third,{"stopReason":"end_turn"})
        path.with_suffix(".context_verified").write_text("exact context received",encoding="utf-8")
        retry=read()
        assert retry["method"]=="session/prompt"
        params=retry["params"]
        assert set(params)=={"sessionId","prompt"} and params["sessionId"]=="fixture"
        assert len(params["prompt"])==1 and params["prompt"][0]["type"]=="text"
        text=params["prompt"][0]["text"]
        assert text.startswith(prefix)
        assert json.loads(text[len(prefix):])=={"question":"revision retry","source":expected["source"]}
        update("agent_message_chunk",content={"type":"text","text":answer})
        reply(retry,{"stopReason":"end_turn"})
        path.with_suffix(".revision_verified").write_text("fresh revision received",encoding="utf-8")
        fourth=read()
        assert fourth["method"]=="session/prompt"
        text=fourth["params"]["prompt"][0]["text"]
        assert text.startswith(prefix)
        assert json.loads(text[len(prefix):])=={"question":"cancel context","source":"from cbpf import Box\nmodel = Box(1, 2, 3)\n"}
        update("agent_message_chunk",content={"type":"text","text":"```python\nmodel = Box(9, 9, 9)\n```"})
        cancel=read()
        assert cancel["method"]=="session/cancel" and cancel["params"]=={"sessionId":"fixture"}
        reply(fourth,{"stopReason":"end_turn"})
        path.with_suffix(".context_cancelled").write_text("context cancelled",encoding="utf-8")
        run_context=path.with_suffix(".run_context")
        if run_context.is_file():
            fifth=read()
            assert fifth["method"]=="session/prompt"
            params=fifth["params"]
            assert set(params)=={"sessionId","prompt"} and params["sessionId"]=="fixture"
            assert len(params["prompt"])==1 and params["prompt"][0]["type"]=="text"
            text=params["prompt"][0]["text"]
            assert text.startswith(prefix)
            assert json.loads(text[len(prefix):])==json.loads(run_context.read_text(encoding="utf-8"))
            update("agent_message_chunk",content={"type":"text","text":"Run context received"})
            reply(fifth,{"stopReason":"end_turn"})
            path.with_suffix(".run_context_verified").write_text("exact retained result received",encoding="utf-8")
    path.with_suffix(".complete").write_text("expected turns, config and cancel",encoding="utf-8")
    assert sys.stdin.buffer.read()==b""


if __name__=="__main__":
    try:
        main()
    except Exception:
        # Synthetic fixture only; never retain real agent stderr or payloads.
        Path(__file__).with_suffix(".failure").write_text(traceback.format_exc(),encoding="utf-8")
        raise
