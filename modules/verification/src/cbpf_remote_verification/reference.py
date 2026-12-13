"""Independent SolidCraft control protocol reader for verification."""

import json
import socket
import time


class ReferenceRefused(ValueError):
    """An explicit backend refusal; retain only a classified scope reason."""

    def __init__(self, message: str, *, scope: str | None = None):
        super().__init__(message)
        self.scope = scope


def reference_call(port: int, token: str, method: str, params: dict) -> dict:
    # Independent verifier, not the product's transport deadline.
    command = params.get("command", method)
    request = {"id": 1, "method": method, "params": params, "token": token}
    started = time.monotonic()
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=2) as sock:
            connected = time.monotonic()
            # The software-rendered desktop can be busy after a geometry write.
            # Give the reference verifier a separate reply deadline; do not retry writes.
            sock.settimeout(10)
            sock.sendall(json.dumps(request).encode() + b"\n")
            sent = time.monotonic()
            with sock.makefile("rb") as stream:
                raw = stream.readline(1024 * 1024)
                received = time.monotonic()
                reply = json.loads(raw)
                decoded = time.monotonic()
    except TimeoutError as error:
        raise TimeoutError(f"Reference {command} timed out (connect 2 s, reply 10 s)") from error
    if not isinstance(reply, dict) or reply.get("id") != 1:
        raise ValueError(f"Invalid reference reply for {command}")
    finished = time.monotonic()
    elapsed = finished - started
    phases = (f"connect {connected - started:.3f} s; "
              f"send {sent - connected:.3f} s; "
              f"reply wait {received - sent:.3f} s; "
              f"decode {decoded - received:.3f} s; "
              f"cleanup {finished - decoded:.3f} s")
    if reply.get("ok") is False:
        reason = reply.get("error")
        if not isinstance(reason, str) or not reason.strip():
            raise ValueError(f"Invalid reference refusal for {command}")
        scope = None
        if "outside the folders this caller may use" in reason:
            scope = "document"
        elif "outside the folders this agent may use" in reason:
            scope = "path"
        print(f"Reference {command}: refused in {elapsed:.3f} s ({phases})", flush=True)
        raise ReferenceRefused(f"Reference {command} refused", scope=scope)
    if reply.get("ok") is not True or "result" not in reply:
        raise ValueError(f"Invalid reference result for {command}")
    print(f"Reference {command}: {elapsed:.3f} s ({phases})", flush=True)
    return reply["result"]
