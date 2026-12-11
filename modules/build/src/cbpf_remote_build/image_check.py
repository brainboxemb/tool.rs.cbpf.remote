"""Qualify a dependency-only build image against the actual mounted workspace."""

import json
import os
from pathlib import Path
import shutil
import subprocess

from .build import EVIDENCE, measured, target_directory, cargo_command
from .guest import prepare_execution_guest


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
    guest = prepare_execution_guest(offline=True)
    guest_evidence = json.loads((EVIDENCE / "wasm-execution-guest-compiler.json").read_text(encoding="utf-8"))
    if guest_evidence["external_rebuilt"] or not guest_evidence["external_fresh"]:
        raise ValueError("Prepared image did not reuse the locked guest dependencies")
    os.environ["CBPF_EMBEDDED_WASM_GUEST"] = str(guest)
    cargo_command("Prepared image build", ["cargo", "build", "--locked", "--offline"], "prepared-build")
    observed = json.loads((EVIDENCE / "prepared-build-compiler.json").read_text(encoding="utf-8"))
    if observed["external_rebuilt"] or not observed["external_fresh"] or not observed["workspace_rebuilt"]:
        raise ValueError(f"Unexpected prepared-image compilation: {observed}")
    evidence = {"fresh_artifacts":observed["fresh_artifacts"], "rebuilt_packages":observed["workspace_rebuilt"]}
    cargo_command("Prepared image tests", ["cargo", "test", "--locked", "--offline"], "prepared-test")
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
