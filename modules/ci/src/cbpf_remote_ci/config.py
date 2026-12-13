"""Read permanent settings and resolve tasks and runner platforms."""

from fnmatch import fnmatchcase
from pathlib import Path
import yaml

from .environment import prepared_image

# The runner defines execution order and prerequisites.
TASK_ORDER = ("build", "test", "transport", "execution", "cbpf-source", "gui", "control", "wasm", "performance")
APP_DEPENDENT_TASKS = {"test", "gui", "control", "performance"}
LOCAL_DEFAULT = ("build", "test", "transport")
TRACKS = ("standard", "secure-engine")
MANUAL_SCOPES = (*TRACKS, "all", "performance")


def track_tasks(tasks, track):
    if track not in TRACKS:
        raise ValueError("Invalid build track")
    return [task for task in tasks if (task == "wasm") == (track == "secure-engine")]


def full_test_scope(all_tasks, selected, track=None):
    """Report complete required tests independently of optional benchmarks."""
    required = track_tasks(all_tasks, track) if track is not None else all_tasks
    return (set(required) - {"performance"}) <= set(selected)


def complete_tracks(tasks, affected):
    """Expand only affected tracks; benchmarks are never implicit."""
    complete = {task for track in TRACKS if track_tasks(affected, track)
                for task in track_tasks(tasks, track) if task != "performance"}
    if "performance" in affected:
        complete.add("performance")
    return complete


def manual_tasks(tasks, scope):
    if scope not in MANUAL_SCOPES:
        raise ValueError("Invalid manual CI scope")
    if scope == "all":
        return set(tasks) - {"performance"}
    if scope == "performance":
        return set(track_tasks(tasks, "standard"))
    return set(track_tasks(tasks, scope)) - {"performance"}


def validate_list(chosen, allowed, label, *, allow_empty=False):
    if (not isinstance(chosen, list) or (not chosen and not allow_empty)
            or any(not isinstance(item, str) or item not in allowed for item in chosen)
            or len(set(chosen)) != len(chosen)):
        raise ValueError(f"Invalid {label} selection")
    return chosen


def validate_tasks(chosen, tasks, *, allow_empty=False):
    validate_list(chosen, tasks, "task", allow_empty=allow_empty)
    if APP_DEPENDENT_TASKS.intersection(chosen) and "build" not in chosen:
        raise ValueError("Build is required before product checks")
    return chosen


def discover_modules(root: Path, modules_root: str) -> dict:
    """Discover module metadata and implicit directory watch, as in SCPF."""
    result = {}
    owned = set()
    for path in sorted((root / modules_root).glob("*/ci.yml")):
        data = yaml.safe_load(path.read_text(encoding="utf-8"))
        if not isinstance(data, dict):
            raise ValueError(f"Invalid module metadata: {path}")
        name = data.get("id")
        watch = data.get("watch", [])
        tasks = data.get("tasks")
        if (data.get("schema") != 1 or name != path.parent.name or name in result
                or data.get("kind") != "python" or data.get("impact") not in ("self", "full")
                or not isinstance(watch, list)
                or any(not isinstance(item, str) or not item for item in watch)):
            raise ValueError(f"Invalid module metadata: {path}")
        validate_list(tasks, TASK_ORDER, "task ownership", allow_empty=True)
        if owned.intersection(tasks):
            raise ValueError(f"Duplicate task ownership: {path}")
        owned.update(tasks)
        result[name] = {**data, "watch": [path.parent.relative_to(root).as_posix() + "/**", *watch]}
    if "ci" not in result or owned != set(TASK_ORDER):
        raise ValueError("Incomplete module task ownership")
    return result


def read_config(root: Path) -> dict:
    config = yaml.safe_load((root / "ci.yml").read_text(encoding="utf-8"))
    if config["schema"] != 1:
        raise ValueError("Unsupported CI schema")
    items = discover_modules(root, config["roots"]["modules"])
    config["module_items"] = items
    config["modules"] = list(items)
    config["tasks"] = list(TASK_ORDER)
    config["platforms"] = list(config["runners"])
    if config["platforms"] != ["linux", "windows"]:
        raise ValueError("Invalid platform configuration")
    for runner in config["runners"].values():
        if set(runner) != {"os", "binary"} or not all(isinstance(v, str) and v for v in runner.values()):
            raise ValueError("Invalid runner configuration")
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
    modules = selection["modules"]
    if modules != "all":
        validate_list(modules, config["modules"], "module")
        if set(modules) != set(config["modules"]):
            raise ValueError("All current tooling modules are required")
    validate_tasks(selection["tasks"], config["tasks"], allow_empty=True)
    validate_list(selection["platforms"], config["platforms"], "platform")
    return selection, "matching build.yml"


def product_scope(path):
    """Classify Rust responsibilities; do not enumerate implementation files."""
    test = path.endswith("/tests.rs") or "/tests/" in path
    windows = any(part in ("windows", "windows.rs") for part in path.split("/"))
    manifest = path.endswith("/Cargo.toml")
    both = windows or manifest

    if path == ".gitmodules" or path == "vendor/cbpf" or path.startswith("vendor/cbpf/"):
        return {"build", "test", "execution", "cbpf-source", "gui", "control", "wasm"}, True

    if path.startswith("crates/control/"):
        tasks = {"transport"}
        if not test:
            tasks.update(("build", "test", "control", "wasm"))
        return tasks, both

    if path.startswith("crates/model-guest/"):
        return {"wasm"}, both or path.endswith("/build.rs")

    if path.startswith("crates/model-execution/"):
        if path.startswith("crates/model-execution/tests/wasm_"):
            return {"wasm"}, True
        if path.startswith("crates/model-execution/src/wasm"):
            return {"wasm"}, both
        if path.endswith("/build.rs"):
            return {"build", "test", "execution", "cbpf-source", "gui", "control", "wasm"}, True
        tasks = {"execution"}
        if test:
            actual_source = path.endswith(("/cbpf_source.rs", "/wasm_validation.rs", "/wasm_execution_probe.rs"))
            if actual_source or "/fixtures/" in path:
                tasks.add("cbpf-source")
            return tasks, both or actual_source
        tasks.update(("build", "test", "cbpf-source"))
        if path.endswith(("/src/lib.rs", "/Cargo.toml", "/src/strict_json.rs", "/src/model_validation.rs")):
            tasks.add("wasm")
        if path.startswith(tuple(f"crates/model-execution/src/{part}/"
                                 for part in ("embedded", "callback", "model", "process", "python"))):
            tasks.add("control")
        return tasks, both or "/embedded/" in path

    if path == "modules/verification/src/cbpf_remote_verification/wasm.py":
        return {"wasm"}, True

    if path == "modules/verification/src/cbpf_remote_verification/gui.py":
        return {"build", "test", "gui", "control"}, True

    if path.startswith(("src/", "tests/")):
        tasks = {"build", "test"}
        if path.startswith("src/gui/") or path in ("src/gui.rs", "src/main.rs") or windows:
            tasks.add("gui")
        if (path.startswith("src/gui/editor/")
                or (not test and (path.startswith(("src/gui/", "src/model_run/", "src/connection/"))
                                  or path in ("src/main.rs", "src/cli.rs", "src/parameters.rs",
                                              "src/verification/box_fixture.rs")))):
            tasks.add("control")
        return tasks, both
    return None


def required_scope(config, paths):
    full_product = set(config["tasks"]) - {"performance"}
    if paths is None:
        return full_product, set(config["platforms"]), True, "changed paths unavailable; safe product scope"
    required = set()
    platforms = {"linux"}
    module_tests = False
    for path in paths:
        if path.startswith("docs/") or path in ("AGENTS.md", "README.md", "CHANGELOG.md"):
            continue
        module_tests = True
        owners = [item for item in config["module_items"].values()
                  if any(fnmatchcase(path, watch) for watch in item["watch"])]
        if path == "build.yml" or (owners and path.startswith("modules/") and "/tests/" in path):
            continue
        # Image maintenance is independently verified.
        if (path == ".github/workflows/build-environment.yml"
                or path.startswith("modules/build/src/cbpf_remote_build/image_")):
            continue
        if path.startswith("containers/build/"):
            required.update(("build", "test"))
            continue
        if any(item["impact"] == "full" for item in owners) or not owners:
            required.update(full_product)
            platforms.update(config["platforms"])
            continue
        scope = product_scope(path)
        if scope is None:
            # Changes to shared verification code qualify its owned checks
            # and the application prerequisite together.
            for item in owners:
                required.update(item["tasks"])
            if required.intersection(APP_DEPENDENT_TASKS):
                required.add("build")
            platforms.update(config["platforms"])
        else:
            tasks, both = scope
            required.update(tasks)
            if both:
                platforms.update(config["platforms"])
    return required, platforms, module_tests, "module watch and product responsibility"


def resolve(root, config, branch="", target="", *, hosted=False, event="",
            paths=None, explicit=None, full=False, manual_scope=None):
    tasks = config["tasks"]
    manual = hosted and event == "workflow_dispatch"
    if manual_scope is not None and not manual:
        raise ValueError("Manual scope is valid only for workflow_dispatch")
    chosen, selection_reason = ((None, "explicit manual scope; build.yml ignored") if manual
                                else branch_selection(root, config, branch))
    if hosted:
        if explicit is not None or full:
            raise ValueError("Local task override is not CI acceptance evidence")
        if manual:
            required = manual_tasks(tasks, manual_scope)
            platforms, module_tests, reason = set(config["platforms"]), True, f"manual {manual_scope}"
        else:
            required, platforms, module_tests, reason = required_scope(config, paths)
            if chosen is not None:
                required.update(chosen["tasks"])
                platforms.update(chosen["platforms"])
                module_tests |= bool(chosen["tasks"])
            stable = target == config["branches"]["stable"] or (
                branch == config["branches"]["stable"] and event == "push")
            if stable and required:
                required = complete_tracks(tasks, required)
                platforms, module_tests, reason = set(config["platforms"]), True, "stable affected tracks"
    else:
        reason = "local development"
        if full:
            required = set(track_tasks(tasks, "standard"))
        elif explicit is not None:
            required = set(validate_tasks(explicit, tasks))
        elif chosen is not None:
            required = set(chosen["tasks"])
        else:
            required = set(LOCAL_DEFAULT)
        # Local execution uses the current host, never launches other platforms.
        platforms = set()
        module_tests = False
    selected = [task for task in tasks if task in required]
    if not hosted and "wasm" in selected and len(selected) != 1:
        raise ValueError("Run wasm separately from standard tasks")
    image, image_reason = prepared_image(root, track_tasks(selected, "standard")) if hosted and "linux" in platforms else (
        "", "local or native-only environment")
    return {
        "prepared_image": image,
        "image_reason": image_reason,
        "tasks": selected,
        "platforms": [p for p in config["platforms"] if p in platforms],
        "module_tests": module_tests,
        "manual_scope": manual_scope,
        "reason": reason + "; " + selection_reason,
    }


def matrix(config, resolved):
    if not resolved["tasks"] and not resolved["module_tests"]:
        return []
    rows = []
    for track in TRACKS:
        tasks = track_tasks(resolved["tasks"], track)
        if not tasks and not (track == "standard" and not resolved["tasks"] and resolved["module_tests"]):
            continue
        for name in resolved["platforms"]:
            rows.append({"platform": name, **config["runners"][name], "track": track,
                         "binary": config["runners"][name]["binary"] if "build" in tasks else "",
                         "image": resolved["prepared_image"] if name == "linux" and track == "standard" else ""})
    return rows
