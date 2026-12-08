"""Read permanent settings and resolve the required tasks."""

from fnmatch import fnmatchcase
from pathlib import Path
import yaml


def validate_tasks(chosen, tasks, *, allow_empty=False):
    if (not isinstance(chosen, list) or (not chosen and not allow_empty)
            or any(not isinstance(task, str) or task not in tasks for task in chosen)
            or len(set(chosen)) != len(chosen)
            or (chosen and "build" not in chosen)):
        raise ValueError("Invalid task selection; build is required before product checks")
    return chosen


def read_config(root: Path) -> dict:
    config = yaml.safe_load((root / "ci.yml").read_text(encoding="utf-8"))
    if config["schema"] != 1:
        raise ValueError("Unsupported CI schema")
    modules, tasks = config["modules"], config["tasks"]
    if modules != ["ci"] or tasks != ["build", "test", "gui", "control", "performance"]:
        raise ValueError("Unsupported project module or task configuration")
    owner = yaml.safe_load(
        (root / config["roots"]["modules"] / "ci" / "ci.yml").read_text(encoding="utf-8")
    )
    if owner.get("schema") != 1 or owner.get("id") != "ci" or owner.get("kind") != "python":
        raise ValueError("Invalid CI module metadata")
    policy = config["policy"]
    for key in ("local_default", "unknown"):
        validate_tasks(policy[key], tasks)
    for rule in policy["paths"]:
        validate_tasks(rule["tasks"], tasks, allow_empty=True)
        if (not isinstance(rule["paths"], list) or not rule["paths"]
                or any(not isinstance(path, str) or not path for path in rule["paths"])
                or not isinstance(rule["module_tests"], bool)):
            raise ValueError("Invalid path policy")
    return config


def branch_selection(root, config, branch):
    branches = config["branches"]
    override = root / "build.yml"
    temporary = any(branch.startswith(prefix) for prefix in branches["temporary_prefixes"])
    if branch in (branches["stable"], branches["development"]) or not temporary:
        return None, "branch has no temporary selection"
    if not override.exists():
        return None, "no build.yml"
    selection = yaml.safe_load(override.read_text(encoding="utf-8"))
    if not isinstance(selection, dict):
        raise ValueError("Invalid build.yml")
    if selection.get("branch") != branch:
        return None, "stale build.yml ignored"
    if selection.get("schema") != 1 or set(selection) != {"schema", "branch", "modules", "tasks"}:
        raise ValueError("Invalid matching build.yml")
    if selection["modules"] != config["modules"]:
        raise ValueError("Unknown module selection")
    return validate_tasks(selection["tasks"], config["tasks"], allow_empty=True), "matching build.yml"


def required_tasks(config, paths):
    policy = config["policy"]
    if paths is None:
        return set(policy["unknown"]), True, "changed paths unavailable; safe product scope"
    required = set()
    module_tests = False
    for path in paths:
        matches = [rule for rule in policy["paths"]
                   if any(fnmatchcase(path, pattern) for pattern in rule["paths"])]
        if not matches:
            required.update(policy["unknown"])
            module_tests = True
        for rule in matches:
            required.update(rule["tasks"])
            module_tests |= rule["module_tests"]
    return required, module_tests, "changed-path policy"


def resolve(root, config, branch="", target="", *, hosted=False, event="",
            paths=None, explicit=None, full=False):
    tasks = config["tasks"]
    chosen, selection_reason = branch_selection(root, config, branch)
    if hosted:
        if explicit is not None or full:
            raise ValueError("Local task override is not CI acceptance evidence")
        required, module_tests, reason = required_tasks(config, paths)
        if event == "workflow_dispatch" or target == config["branches"]["stable"]:
            required, module_tests, reason = set(tasks), True, "full or stable promotion"
        elif branch == config["branches"]["stable"] and (required or paths is None):
            required, module_tests, reason = set(tasks), True, "stable product push"
        if chosen is not None:
            required.update(chosen)
            module_tests |= bool(chosen)
    else:
        reason = "local development"
        if full:
            required = set(tasks)
        elif explicit is not None:
            required = set(validate_tasks(explicit, tasks))
        elif chosen is not None:
            required = set(chosen)
        else:
            required = set(config["policy"]["local_default"])
        module_tests = False
    return {
        "tasks": [task for task in tasks if task in required],
        "module_tests": module_tests,
        "reason": reason + "; " + selection_reason,
    }
