"""Read permanent settings and resolve tasks and runner platforms."""

from fnmatch import fnmatchcase
from pathlib import Path
import yaml


def validate_list(chosen, allowed, label, *, allow_empty=False):
    if (not isinstance(chosen, list) or (not chosen and not allow_empty)
            or any(not isinstance(item, str) or item not in allowed for item in chosen)
            or len(set(chosen)) != len(chosen)):
        raise ValueError(f"Invalid {label} selection")
    return chosen


def validate_tasks(chosen, tasks, *, allow_empty=False):
    validate_list(chosen, tasks, "task", allow_empty=allow_empty)
    if chosen and "build" not in chosen:
        raise ValueError("Build is required before product checks")
    return chosen


def read_config(root: Path) -> dict:
    config = yaml.safe_load((root / "ci.yml").read_text(encoding="utf-8"))
    if config["schema"] != 1:
        raise ValueError("Unsupported CI schema")
    modules, tasks = config["modules"], config["tasks"]
    if modules != ["ci", "build", "verification"] or tasks != ["build", "performance", "test", "runtime", "gui", "control"]:
        raise ValueError("Unsupported project module or task configuration")
    owners = {"ci": [], "build": ["build", "performance"], "verification": ["test", "runtime", "gui", "control"]}
    for module in modules:
        owner = yaml.safe_load(
            (root / config["roots"]["modules"] / module / "ci.yml").read_text(encoding="utf-8")
        )
        if (owner.get("schema") != 1 or owner.get("id") != module or owner.get("kind") != "python"
                or owner.get("tasks") != owners[module]):
            raise ValueError(f"Invalid {module} module metadata or task ownership")
    platforms = config["platforms"]
    if platforms != ["linux", "windows"] or set(config["runners"]) != set(platforms):
        raise ValueError("Invalid platform configuration")
    for runner in config["runners"].values():
        if set(runner) != {"os", "binary"} or not all(isinstance(v, str) and v for v in runner.values()):
            raise ValueError("Invalid runner configuration")
    configurations = config["actions"]["build"]["configurations"]
    if set(configurations) != {"ordinary", "runtime"}:
        raise ValueError("Invalid application build configurations")
    for name, settings in configurations.items():
        if settings["profile"] != "dev" or settings["target_directory"] != "debug":
            raise ValueError("Invalid application profile")
        if settings["command"][:3] != ["cargo", "build", "--locked"] or settings["test_command"][:3] != ["cargo", "test", "--locked"]:
            raise ValueError("Invalid application build or test command")
    if configurations["runtime"]["reference_command"][:3] != ["cargo", "build", "--locked"]:
        raise ValueError("Invalid reference build command")
    policy = config["policy"]
    for key in ("local_default", "unknown"):
        validate_tasks(policy[key], tasks)
    for key in ("default_platforms", "unknown_platforms"):
        validate_list(policy[key], platforms, "platform")
    for rule in policy["paths"]:
        validate_tasks(rule["tasks"], tasks, allow_empty=True)
        validate_list(rule.get("platforms", []), platforms, "platform", allow_empty=True)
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
    if selection.get("schema") != 1 or set(selection) != {"schema", "branch", "modules", "tasks", "platforms"}:
        raise ValueError("Invalid matching build.yml")
    if selection["modules"] != config["modules"]:
        raise ValueError("Unknown module selection")
    validate_tasks(selection["tasks"], config["tasks"], allow_empty=True)
    validate_list(selection["platforms"], config["platforms"], "platform")
    return selection, "matching build.yml"


def required_scope(config, paths):
    policy = config["policy"]
    if paths is None:
        return set(policy["unknown"]), set(policy["unknown_platforms"]), True, "changed paths unavailable; safe product scope"
    required = set()
    platforms = set(policy["default_platforms"])
    module_tests = False
    for path in paths:
        matches = [rule for rule in policy["paths"]
                   if any(fnmatchcase(path, pattern) for pattern in rule["paths"])]
        if not matches:
            required.update(policy["unknown"])
            platforms.update(policy["unknown_platforms"])
            module_tests = True
        for rule in matches:
            required.update(rule["tasks"])
            platforms.update(rule.get("platforms", []))
            module_tests |= rule["module_tests"]
    return required, platforms, module_tests, "changed-path policy"


def resolve(root, config, branch="", target="", *, hosted=False, event="",
            paths=None, explicit=None, full=False):
    tasks = config["tasks"]
    chosen, selection_reason = branch_selection(root, config, branch)
    if hosted:
        if explicit is not None or full:
            raise ValueError("Local task override is not CI acceptance evidence")
        required, platforms, module_tests, reason = required_scope(config, paths)
        if event == "workflow_dispatch" or target == config["branches"]["stable"]:
            required, platforms, module_tests, reason = set(tasks), set(config["platforms"]), True, "full or stable promotion"
        elif branch == config["branches"]["development"] and paths is not None and any(
                any(fnmatchcase(path, pattern) for pattern in ("ci.yml", "modules/**", ".github/**", "Cargo.toml", "Cargo.lock", ".cargo/**", "rust-toolchain", "rust-toolchain.toml", "crates/**/Cargo.toml", "apps/**/Cargo.toml")) for path in paths):
            required, platforms, module_tests, reason = set(tasks), set(config["platforms"]), True, "build infrastructure integration"
        elif branch == config["branches"]["stable"] and (required or paths is None):
            required, platforms, module_tests, reason = set(tasks), set(config["platforms"]), True, "stable product push"
        if chosen is not None:
            required.update(chosen["tasks"])
            platforms.update(chosen["platforms"])
            module_tests |= bool(chosen["tasks"])
    else:
        reason = "local development"
        if full:
            required = set(tasks)
        elif explicit is not None:
            required = set(validate_tasks(explicit, tasks))
        elif chosen is not None:
            required = set(chosen["tasks"])
        else:
            required = set(config["policy"]["local_default"])
        # Local execution uses the current host, never launches other platforms.
        platforms = set()
        module_tests = False
    # The actual editor product includes Runtime even when its guest
    # execution check is not required by a GUI-only change.
    model_product = bool(required) and ("runtime" in required or "gui" in required or
        (hosted and paths is not None and any(p.startswith(("crates/", "apps/")) for p in paths)))
    return {
        "tasks": [task for task in tasks if task in required],
        "configuration": "runtime" if model_product else "ordinary",
        "platforms": [p for p in config["platforms"] if p in platforms],
        "module_tests": module_tests,
        "reason": reason + "; " + selection_reason,
    }


def matrix(config, resolved):
    if not resolved["tasks"] and not resolved["module_tests"]:
        return []
    selected = config["actions"]["build"]["configurations"][resolved["configuration"]]
    return [{"platform": name, **config["runners"][name],
             "configuration": resolved["configuration"], "profile": selected["profile"],
             "target_directory": selected["target_directory"],
             "has_build": "build" in resolved["tasks"]} for name in resolved["platforms"]]
