"""Trusted callback fixture wrapper. Binary JSON lines avoid CRLF translation."""
import contextlib
import json
import sys
import traceback

wire_out = sys.stdout.buffer
wire_in = sys.stdin.buffer
sequence = 0
FRAME_LIMIT = 2 * 1024 * 1024


def send(frame):
    wire_out.write((json.dumps(frame, allow_nan=False) + "\n").encode("utf-8"))
    wire_out.flush()


def call(name, arguments):
    global sequence
    sequence += 1
    send({"kind": "call", "id": sequence, "command": name, "params": json.loads(arguments)})
    line = wire_in.readline(FRAME_LIMIT + 1)
    if len(line) > FRAME_LIMIT or not line.endswith(b"\n"):
        raise RuntimeError("invalid callback response framing")
    response = json.loads(line)
    if (set(response) != {"id", "ok", "result"} or response["id"] != sequence
            or response["ok"] is not True or not isinstance(response["result"], dict)):
        raise RuntimeError("invalid callback response")
    return json.dumps(response["result"], allow_nan=False)


try:
    code = compile(sys.argv[1], "<callback fixture>", "exec")
except SyntaxError:
    traceback.print_exc()
    sys.exit(2)

namespace = {"__name__": "__main__", "call": call}
try:
    with contextlib.redirect_stdout(sys.stderr):
        exec(code, namespace)
except Exception:
    traceback.print_exc()
    sys.exit(3)

try:
    result = namespace["result"]
    if not isinstance(result, dict):
        raise TypeError("fixture result must be an object")
    send({"kind": "result", "value": result})
except (KeyError, TypeError, ValueError):
    traceback.print_exc()
    sys.exit(4)
