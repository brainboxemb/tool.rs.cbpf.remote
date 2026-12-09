"""Resolve the qualified prepared image from exact tracked build inputs."""

import json
from pathlib import Path
import re
import subprocess

PIN = "containers/build/image.json"
RECIPE = "containers/build/Dockerfile"
CONTEXT = "containers/build/Dockerfile.dockerignore"
PREPARED_TASKS = {"build", "test", "transport", "execution"}
REPOSITORY = "ghcr.io/brainboxemb/cbpf-remote-build"
REQUIRED_INPUTS = {RECIPE, CONTEXT, "Cargo.toml", "Cargo.lock",
                   "crates/control/Cargo.toml", "crates/model-execution/Cargo.toml"}


def build_inputs(root: Path) -> dict[str, str]:
    """Git blob identities are stable across Windows and Linux checkouts."""
    output = subprocess.check_output(
        ["git", "-C", str(root), "ls-tree", "-r", "-z", "HEAD", "--",
         RECIPE, CONTEXT, "Cargo.toml", "Cargo.lock", "crates", ".cargo",
         "rust-toolchain", "rust-toolchain.toml", "build.rs"]
    )
    inputs = {}
    for entry in output.split(b"\0"):
        if not entry:
            continue
        metadata, raw_path = entry.split(b"\t", 1)
        path = raw_path.decode("utf-8")
        if path.startswith("crates/") and not path.endswith(("/Cargo.toml", "/build.rs")):
            continue
        _, kind, sha = metadata.decode("ascii").split()
        if kind != "blob":
            raise ValueError(f"Unexpected build input kind: {path}")
        inputs[path] = sha
    if not REQUIRED_INPUTS <= inputs.keys():
        raise ValueError("Missing prepared-image build inputs")
    return inputs


def prepared_image(root: Path, tasks: list[str]) -> tuple[str, str]:
    """Use a prepared image only for application builds without desktop checks."""
    if "build" not in tasks or not set(tasks) <= PREPARED_TASKS:
        return "", "scope uses native environment"
    path = root / PIN
    if not path.is_file():
        return "", "no qualified build image"
    pin = json.loads(path.read_text(encoding="utf-8"))
    if (not isinstance(pin, dict) or set(pin) != {"schema", "image", "inputs"}
            or pin["schema"] != 1
            or not isinstance(pin["image"], str)
            or not re.fullmatch(re.escape(REPOSITORY) + r"@sha256:[0-9a-f]{64}", pin["image"])
            or not isinstance(pin["inputs"], dict)
            or not REQUIRED_INPUTS <= pin["inputs"].keys()
            or any(not isinstance(sha, str) or not re.fullmatch(r"[0-9a-f]{40}", sha)
                   for sha in pin["inputs"].values())):
        raise ValueError("Invalid prepared-image pin")
    if build_inputs(root) != pin["inputs"]:
        return "", "prepared-image inputs changed; native fallback"
    return pin["image"], "qualified prepared image"
