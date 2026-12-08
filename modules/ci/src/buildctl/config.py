"""Read project settings and select work for the current branch."""

from pathlib import Path
import yaml


def read_config(root: Path, branch: str = "", target: str = "") -> tuple[dict, list[str]]:
    config = yaml.safe_load((root / "ci.yml").read_text(encoding="utf-8"))
    if config["schema"] != 1:
        raise ValueError("Unsupported CI schema")
    modules = config["modules"]
    tasks = config["tasks"]
    if modules != ["ci"] or tasks != ["build", "test", "gui", "control"]:
        raise ValueError("Unsupported project module or task configuration")
    owner = yaml.safe_load(
        (root / config["roots"]["modules"] / "ci" / "ci.yml").read_text(encoding="utf-8")
    )
    if owner.get("schema") != 1 or owner.get("id") != "ci" or owner.get("kind") != "python":
        raise ValueError("Invalid CI module metadata")

    branches = config["branches"]
    override = root / "build.yml"
    permanent = branch in (branches["stable"], branches["development"])
    temporary = any(branch.startswith(prefix) for prefix in branches["temporary_prefixes"])
    if permanent or not temporary or target == branches["stable"] or not override.exists():
        return config, tasks

    selection = yaml.safe_load(override.read_text(encoding="utf-8"))
    if not isinstance(selection, dict):
        raise ValueError("Invalid build.yml")
    if selection.get("branch") != branch:
        return config, tasks
    if selection.get("schema") != 1 or set(selection) != {"schema", "branch", "modules", "tasks"}:
        raise ValueError("Invalid matching build.yml")
    if selection["modules"] != modules:
        raise ValueError("Unknown module selection")
    chosen = selection["tasks"]
    if (not isinstance(chosen, list) or not chosen
            or any(not isinstance(task, str) or task not in tasks for task in chosen)
            or len(set(chosen)) != len(chosen)
            or "build" not in chosen):
        raise ValueError("Invalid task selection; build is required before product checks")
    return config, [task for task in tasks if task in chosen]
