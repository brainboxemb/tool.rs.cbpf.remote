"""Qualify a dependency-only build image against the actual mounted workspace."""

import json
from pathlib import Path
import shutil
import subprocess

from .build import EVIDENCE, measured, target_directory


def artifact_evidence(output: str, workspace: set[str]) -> dict:
    """No external compiler artifact may be rebuilt in the prepared environment."""
    artifacts = [row for line in output.splitlines()
                 if (row := json.loads(line)).get("reason") == "compiler-artifact"]
    rebuilt = sorted({row["package_id"] for row in artifacts if not row["fresh"]})
    fresh = sum(row["fresh"] for row in artifacts)
    if not rebuilt or not fresh or not set(rebuilt) <= workspace:
        raise ValueError(f"Unexpected prepared-image compilation: {rebuilt}, fresh={fresh}")
    return {"fresh_artifacts": fresh, "rebuilt_packages": rebuilt}


def main():
    if shutil.which("solidcraft"):
        raise ValueError("Build image must not contain SolidCraft")
    EVIDENCE.mkdir(exist_ok=True)
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version=1"],
        text=True))
    result = measured("Prepared image build",
                      ["cargo", "build", "--locked", "--offline", "--message-format=json"],
                      stdout=subprocess.PIPE, text=True)
    evidence = artifact_evidence(result.stdout, set(metadata["workspace_members"]))
    measured("Prepared image tests", ["cargo", "test", "--locked", "--offline"])
    binary = target_directory() / "debug/cbpf-remote"
    result = measured("Prepared image CLI", [str(binary), "--hello"], capture_output=True)
    if result.stdout != b"Hello, world!\n" or result.stderr:
        raise ValueError("Unexpected CLI output")
    evidence.update(binary_bytes=binary.stat().st_size,
                    rustc=subprocess.check_output(["rustc", "--version"], text=True).strip())
    (EVIDENCE / "image-check.json").write_text(json.dumps(evidence, indent=2) + "\n",
                                               encoding="utf-8")
    print("IMAGE_EVIDENCE", json.dumps(evidence), flush=True)


if __name__ == "__main__":
    main()
