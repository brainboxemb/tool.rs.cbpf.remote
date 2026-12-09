"""Measure the separate worker and ordinary GUI build on one runner."""

import hashlib
import json
from pathlib import Path
import subprocess
import time

from .build import EVIDENCE, measured, target_directory


def artifact_rows(output: str) -> list[dict]:
    return [row for line in output.splitlines()
            if (row := json.loads(line)).get("reason") == "compiler-artifact"]


def compile_step(label: str, command: list[str]) -> tuple[dict, list[dict]]:
    started = time.monotonic()
    result = measured(label, [*command, "--message-format=json"], capture_output=True, text=True)
    elapsed = time.monotonic() - started
    rows = artifact_rows(result.stdout)
    if not rows:
        raise ValueError(f"No compiler artifacts for {label}")
    rebuilt = sorted({row["package_id"] for row in rows if not row["fresh"]})
    return {"seconds": elapsed, "fresh_artifacts": sum(row["fresh"] for row in rows),
            "rebuilt_packages": rebuilt}, rows


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    EVIDENCE.mkdir(exist_ok=True)
    (EVIDENCE / "timings.txt").write_text("", encoding="utf-8")
    app = ["cargo", "build", "--locked"]
    worker = ["cargo", "build", "--locked", "--profile", "worker", "-p",
              "cbpf-remote-model-execution", "--features", "embedded-python",
              "--bin", "cbpf-model-worker"]
    target = target_directory()
    if (target / "worker").exists() or (target / "debug/deps").exists():
        raise ValueError("Expected a fresh runner target directory")
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"], text=True))
    root = next(row["id"] for row in metadata["packages"] if row["name"] == "cbpf-remote")
    evidence = {"rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
                "checkout": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
                "initial_target_exists": False}
    evidence["worker_cold"], _ = compile_step("Cold worker profile build", worker)
    worker_binary = target / "worker/cbpf-model-worker"
    worker_hash = digest(worker_binary)
    evidence["worker_bytes"] = worker_binary.stat().st_size
    evidence["app_cold"], app_rows = compile_step("Cold ordinary GUI build", app)
    if any("rustpython" in row["package_id"].lower() for row in app_rows):
        raise ValueError("Ordinary GUI unexpectedly compiled RustPython")
    evidence["worker_warm_before_edit"], _ = compile_step("Unchanged worker build", worker)
    if evidence["worker_warm_before_edit"]["rebuilt_packages"]:
        raise ValueError("Unchanged worker recompiled")
    source = Path("src/main.rs")
    original = source.read_bytes()
    edited = original + b"\n// Independent GUI source-edit build measurement.\n"
    try:
        source.write_bytes(edited)
        evidence["app_edit"], rows = compile_step("GUI-only source edit build", app)
        if set(evidence["app_edit"]["rebuilt_packages"]) != {root}:
            raise ValueError("GUI source edit rebuilt independent dependencies")
        if any("rustpython" in row["package_id"].lower() for row in rows):
            raise ValueError("GUI source edit includes RustPython")
        if digest(worker_binary) != worker_hash:
            raise ValueError("GUI source edit changed the worker binary")
    finally:
        if source.read_bytes() != edited:
            raise RuntimeError("Source changed during benchmark; not overwriting it")
        source.write_bytes(original)
    evidence["app_restored"], _ = compile_step("Restored GUI build", app)
    evidence["worker_warm_after_edit"], _ = compile_step("Worker after GUI-only edit", worker)
    if evidence["worker_warm_after_edit"]["rebuilt_packages"] or digest(worker_binary) != worker_hash:
        raise ValueError("GUI source edit invalidated the worker")
    evidence["worker_sha256"] = worker_hash
    evidence["worker_unchanged"] = True
    evidence["app_bytes"] = (target / "debug/cbpf-remote").stat().st_size
    subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock", "src/main.rs"], check=True)
    (EVIDENCE / "worker-build-measure.json").write_text(json.dumps(evidence, indent=2) + "\n",
                                                        encoding="utf-8")
    print("I023_BUILD_MEASURE", json.dumps(evidence), flush=True)


if __name__ == "__main__":
    main()
