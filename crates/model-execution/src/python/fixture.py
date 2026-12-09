import contextlib
import json
import sys
import traceback

try:
    code = compile(sys.argv[1], "<fixture>", "exec")
except SyntaxError:
    traceback.print_exc()
    sys.exit(2)

namespace = {"__name__": "__main__"}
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
    # Wire framing is UTF-8 bytes with one LF on every platform.
    sys.stdout.buffer.write((json.dumps(result, allow_nan=False) + '\n').encode('utf-8'))
except (KeyError, TypeError, ValueError):
    traceback.print_exc()
    sys.exit(4)
