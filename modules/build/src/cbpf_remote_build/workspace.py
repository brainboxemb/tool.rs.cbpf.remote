"""Validate the application crate boundaries before compilation."""

import json
import subprocess
from pathlib import Path

from .build import EVIDENCE, measured

# The dependency direction is deliberately explicit and small.
ALLOWED = {
    "cbpf-remote-control": {"serde_json"},
    "cbpf-remote-model-execution": {"serde_json", "forge-wasmtime-probe"},
    "cbpf-remote-core": {"serde_json", "cbpf-remote-control", "cbpf-remote-model-execution"},
    "cbpf-remote-ui": {"eframe", "cbpf-remote-core"},
    "cbpf-remote": {"serde_json", "cbpf-remote-core", "cbpf-remote-ui"},
}


def validate(metadata):
    members = set(metadata["workspace_members"])
    packages = {p["name"]: p for p in metadata["packages"] if p["id"] in members}
    if set(packages) != set(ALLOWED):
        raise ValueError("Unexpected application workspace packages")
    for name, package in packages.items():
        deps = {d["name"] for d in package["dependencies"]}
        if deps != ALLOWED[name]:
            raise ValueError(f"{name}: invalid dependencies {sorted(deps)}")
    engine = next(d for d in packages["cbpf-remote-model-execution"]["dependencies"]
                  if d["name"] == "forge-wasmtime-probe")
    if not engine["optional"]:
        raise ValueError("Runtime engine must remain optional")
    return {name: sorted(d["name"] for d in package["dependencies"])
            for name, package in sorted(packages.items())}


def check():
    result = measured("Workspace dependency check",
                      ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"],
                      capture_output=True, text=True, timeout=60)
    metadata = json.loads(result.stdout)
    graph = validate(metadata)
    (EVIDENCE / "workspace-dependencies.json").write_text(
        json.dumps(graph, indent=2) + "\n", encoding="utf-8")
    return metadata

def affected_packages(metadata, root, paths):
    """Select changed local crates and their reverse dependencies.

    Shared configuration, unknown paths, no path evidence or explicit full
    scope return the full workspace. Do not select by commit message.
    """
    graph = validate(metadata)
    all_packages = sorted(graph)
    if paths is None:
        return all_packages
    root = Path(root).resolve()
    directories = {p["name"]: Path(p["manifest_path"]).resolve().parent.relative_to(root).as_posix()
                   for p in metadata["packages"] if p["id"] in metadata["workspace_members"]}
    affected = set()
    for path in paths:
        if path.startswith("docs/") or path in {"AGENTS.md", "README.md", "build.yml"}:
            continue
        if path == "examples/model.py":
            affected.add("cbpf-remote-ui")
            continue
        if path.endswith("Cargo.toml"):
            return all_packages
        owners = [name for name, directory in directories.items()
                  if path.startswith(directory + "/")]
        if len(owners) != 1:
            return all_packages
        affected.add(owners[0])
    if not affected:
        return all_packages
    while True:
        consumers = {name for name, deps in graph.items() if affected.intersection(deps)}
        if consumers.issubset(affected):
            return sorted(affected)
        affected.update(consumers)


def selected_test_command(command, packages):
    if set(packages) == set(ALLOWED):
        return list(command)
    if "--workspace" not in command:
        raise ValueError("Expected workspace test command")
    return [arg for arg in command if arg != "--workspace"] + [
        arg for package in packages for arg in ("-p", package)]
