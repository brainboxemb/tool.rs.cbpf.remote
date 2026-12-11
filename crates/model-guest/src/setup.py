# Trusted setup for both guest modes. There are no host I/O imports.
import encodings
import json
import _imp
import sys

sys.path.clear()
assert _imp.is_frozen("cbpf")


class _RemoteOutput:
    """Bound successful model output inside guest memory."""
    encoding = "utf-8"
    errors = "replace"

    def __init__(self):
        self.text = ""
        self.truncated = False

    def write(self, text):
        remaining = max(0, 4096 - len(self.text))
        self.text += text[:remaining]
        self.truncated |= len(text) > remaining
        return len(text)

    def flush(self):
        pass

    def isatty(self):
        return False

    def result(self):
        return self.text + ("\n[output truncated]" if self.truncated else "")


_remote_output = _RemoteOutput()
sys.stdout = sys.stderr = _remote_output
from cbpf.forge import Forge
