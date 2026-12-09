"""Validate the application crate boundaries before compilation."""

import json
import subprocess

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
    graph = validate(json.loads(result.stdout))
    (EVIDENCE / "workspace-dependencies.json").write_text(
        json.dumps(graph, indent=2) + "\n", encoding="utf-8")
