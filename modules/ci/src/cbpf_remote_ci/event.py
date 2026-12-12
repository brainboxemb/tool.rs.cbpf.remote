"""Find changed paths from the exact hosted checkout and event."""

import json
import os
from pathlib import Path
import re
import subprocess


def git(*args):
    return subprocess.check_output(["git", *args], stderr=subprocess.DEVNULL)


def event_base(event, payload):
    if event == "pull_request":
        return payload["pull_request"]["base"]["sha"]
    if event == "push":
        return payload["before"]
    return None


def changed_paths(base, head):
    # No renames: classify both the removed and the added path.
    if not isinstance(base, str) or not re.fullmatch(r"[0-9a-f]{40}", base) or base == "0" * 40:
        return None
    try:
        git("merge-base", "--is-ancestor", base, head)
        output = git("diff", "--no-renames", "--name-only", "-z", base, head, "--")
        return [path.decode("utf-8") for path in output.split(b"\0") if path]
    except (OSError, subprocess.CalledProcessError, UnicodeError):
        return None


def dispatch_scope(event, payload):
    if event != "workflow_dispatch":
        return None
    if not isinstance(payload, dict) or not isinstance(payload.get("inputs"), dict):
        raise ValueError("Missing workflow_dispatch inputs")
    scope = payload["inputs"].get("scope")
    if scope not in ("standard", "secure-engine", "all", "performance"):
        raise ValueError("Invalid workflow_dispatch scope")
    return scope


def hosted_context(head):
    event = os.getenv("GITHUB_EVENT_NAME", "")
    try:
        payload = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
        base = event_base(event, payload)
    except (OSError, KeyError, TypeError, ValueError):
        payload, base = None, None
    scope = dispatch_scope(event, payload)
    return event, base, changed_paths(base, head), scope
