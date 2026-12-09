"""Resolve the qualified prepared image from exact tracked build inputs."""

import argparse
import json
import os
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


def valid_digest(image) -> bool:
    return isinstance(image, str) and re.fullmatch(
        re.escape(REPOSITORY) + r"@sha256:[0-9a-f]{64}", image) is not None


def read_pin(root: Path) -> dict | None:
    path = root / PIN
    if not path.is_file():
        return None
    pin = json.loads(path.read_text(encoding="utf-8"))
    if (not isinstance(pin, dict) or set(pin) != {"schema", "image", "inputs"}
            or pin["schema"] != 1
            or not valid_digest(pin["image"])
            or not isinstance(pin["inputs"], dict)
            or not REQUIRED_INPUTS <= pin["inputs"].keys()
            or any(not isinstance(sha, str) or not re.fullmatch(r"[0-9a-f]{40}", sha)
                   for sha in pin["inputs"].values())):
        raise ValueError("Invalid prepared-image pin")
    return pin


def prepared_image(root: Path, tasks: list[str]) -> tuple[str, str]:
    """Use a prepared image only for application builds without desktop checks."""
    if "build" not in tasks or not set(tasks) <= PREPARED_TASKS:
        return "", "scope uses native environment"
    pin = read_pin(root)
    if pin is None:
        return "", "no qualified build image"
    if build_inputs(root) != pin["inputs"]:
        return "", "prepared-image inputs changed; native fallback"
    return pin["image"], "qualified prepared image"


def maintenance_plan(root: Path, force: bool = False) -> dict:
    """Construct only when the environment inputs changed or explicitly requested."""
    pin = read_pin(root)
    inputs = build_inputs(root)
    matching = pin is not None and pin["inputs"] == inputs
    return {"rebuild": force or not matching, "inputs": inputs,
            "reason": "explicit rebuild" if force else
            ("qualified inputs unchanged" if matching else "build inputs not qualified")}


def candidate_pin(root: Path, image: str) -> dict:
    """Record the exact inputs of a separately qualified immutable image."""
    if not valid_digest(image):
        raise ValueError("Invalid candidate image digest")
    return {"schema": 1, "image": image, "inputs": build_inputs(root)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--plan", action="store_true")
    mode.add_argument("--candidate")
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args()
    if args.force and not args.plan:
        parser.error("--force requires --plan")
    root = Path.cwd()
    if args.plan:
        result = maintenance_plan(root, args.force)
        if output := os.getenv("GITHUB_OUTPUT"):
            with Path(output).open("a", encoding="utf-8") as stream:
                stream.write("rebuild=" + str(result["rebuild"]).lower() + "\n")
    else:
        result = candidate_pin(root, args.candidate)
    print(json.dumps(result, indent=2), flush=True)


if __name__ == "__main__":
    main()
