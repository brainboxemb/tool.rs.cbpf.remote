"""Run Cargo and record the time of each command."""

import json
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import time

EVIDENCE = Path("build-evidence")
BUILD_COMMAND = ("cargo", "build", "--locked")


def target_directory() -> Path:
    """Use Cargo\'s standard target-directory override in prepared environments."""
    return Path(os.environ.get("CARGO_TARGET_DIR", "target"))


def record(label: str, seconds: float, code: int = 0) -> None:
    line = f"{label}: {seconds:.3f} s (exit {code})"
    print(line, flush=True)
    with (EVIDENCE / "timings.txt").open("a", encoding="utf-8") as stream:
        stream.write(line + "\n")
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a", encoding="utf-8") as stream:
            stream.write(f"| {label} | {seconds:.3f} | {code} |\n")


def measured(label, command, **kwargs):
    started = time.monotonic()
    try:
        result = subprocess.run(command, **kwargs)
    except subprocess.TimeoutExpired:
        record(label, time.monotonic() - started, 124)
        raise
    record(label, time.monotonic() - started, result.returncode)
    result.check_returncode()
    return result


def compiler_observations(output: str, workspace: set[str]) -> tuple[dict, str]:
    """Collect actual Cargo freshness records and retain human diagnostics."""
    artifacts = []
    messages = []
    for line in output.splitlines(keepends=True):
        try:
            row = json.loads(line)
        except ValueError:
            messages.append(line)
            continue
        if not isinstance(row, dict):
            messages.append(line)
            continue
        reason = row.get("reason")
        if reason == "compiler-artifact":
            package = row["package_id"]
            artifacts.append({"package_id": package, "workspace": package in workspace,
                              "fresh": row["fresh"],
                              "target": row.get("target", {}).get("name"),
                              "features": row.get("features", []),
                              "test": row.get("profile", {}).get("test", False),
                              "executable": row.get("executable")})
        elif reason == "compiler-message":
            message = row.get("message", {})
            messages.append(message.get("rendered") or message.get("message", "") + "\n")
        elif reason not in ("build-script-executed", "build-finished"):
            messages.append(line)
    fresh = [row for row in artifacts if row["fresh"]]
    return {"artifact_count": len(artifacts), "fresh_artifacts": len(fresh),
            "workspace_rebuilt": sorted({row["package_id"] for row in artifacts if row["workspace"] and not row["fresh"]}),
            "external_rebuilt": sorted({row["package_id"] for row in artifacts if not row["workspace"] and not row["fresh"]}),
            "external_fresh": sorted({row["package_id"] for row in fresh if not row["workspace"]}),
            "artifacts": artifacts}, "".join(messages)


def cargo_command(label, command, evidence_name, **kwargs) -> bytes:
    """One Cargo build/test, including compiler evidence even on failure."""
    metadata_command = ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"]
    if "--offline" in command:
        metadata_command.append("--offline")
    metadata = json.loads(subprocess.check_output(metadata_command, encoding="utf-8"))
    actual = [*command, "--message-format=json"]
    # Preserve flags after Cargo's separator for test commands.
    if "--" in command:
        index = command.index("--")
        actual = [*command[:index], "--message-format=json", *command[index:]]
    output = b""
    code = -1
    try:
        result = measured(label, actual, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **kwargs)
        output = result.stdout
        code = result.returncode
    except subprocess.CalledProcessError as error:
        code = error.returncode
        output = error.stdout or b""
        raise
    except subprocess.TimeoutExpired as error:
        code = 124
        output = error.stdout or b""
        raise
    finally:
        evidence, human = compiler_observations(output.decode("utf-8", errors="replace"),
                                                set(metadata["workspace_members"]))
        evidence.update(command=actual, exit_code=code,
                        cache_hit=os.environ.get("CBPF_CI_CACHE_HIT", ""))
        EVIDENCE.mkdir(exist_ok=True)
        (EVIDENCE / f"{evidence_name}-compiler.json").write_text(json.dumps(evidence, indent=2)+"\n", encoding="utf-8")
        (EVIDENCE / f"{evidence_name}-output.txt").write_text(human, encoding="utf-8")
        print(human, flush=True)
        print("CARGO_FRESHNESS", json.dumps({key: value for key, value in evidence.items() if key != "artifacts"}), flush=True)
    if not evidence["artifact_count"]:
        raise ValueError(f"{label} produced no compiler artifact evidence")
    return human.encode("utf-8")


def verify_reference(root: Path, source_revision: str) -> str:
    """Bind the unmodified upstream generated reference to the verified source."""
    folder = root / "src/reference"
    provenance = json.loads((folder / "provenance.json").read_text(encoding="utf-8"))
    data = (folder / "modeling.json").read_bytes()
    blob = hashlib.sha1(f"blob {len(data)}\0".encode("ascii") + data, usedforsecurity=False).hexdigest()
    if (provenance.get("schema") != 1 or provenance.get("source_sha") != source_revision
            or provenance.get("artifact_blob") != blob):
        raise ValueError("CBPF API reference source or byte identity mismatch")
    artifact = json.loads(data)
    if (artifact.get("schema") != 1 or artifact.get("step") != provenance.get("step")
            or len(artifact.get("operations", [])) != provenance.get("operation_count")
            or len(artifact.get("geometry_types", [])) != provenance.get("geometry_count")):
        raise ValueError("CBPF API reference schema or inventory mismatch")
    return source_revision


def build(benchmark: bool = False) -> None:
    warm_target = (target_directory() / "debug/deps").exists()
    command = [*BUILD_COMMAND, "--timings"] if benchmark else list(BUILD_COMMAND)
    cargo_command("Existing-target build" if warm_target else "Cold build", command, "build")
    if benchmark:
        shutil.copyfile(target_directory() / "cargo-timings/cargo-timing.html", EVIDENCE / "cargo-timing.html")


def performance() -> None:
    command = list(BUILD_COMMAND)
    cargo_command("Warm unchanged build", command, "warm")
    source = Path("src/main.rs")
    original = source.read_bytes()
    edited = original + b"\n// Measure a source edit.\n"
    try:
        source.write_bytes(edited)
        cargo_command("Source-edit build", command, "gui-edit")
    finally:
        if source.read_bytes() != edited:
            raise RuntimeError("Source changed during benchmark; not overwriting it")
        source.write_bytes(original)
    cargo_command("Restored-source build", command, "restored")

