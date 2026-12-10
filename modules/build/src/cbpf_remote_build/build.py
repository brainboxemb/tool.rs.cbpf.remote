"""Run Cargo and record the time of each command."""

import os
from pathlib import Path
import shutil
import subprocess
import time

EVIDENCE = Path("build-evidence")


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


def build(settings: dict, benchmark: bool = False) -> None:
    warm_target = (target_directory() / "debug/deps").exists()
    command = settings["timed_command"] if benchmark else settings["command"]
    measured("Existing-target build" if warm_target else "Cold build", command)
    if benchmark:
        shutil.copyfile(target_directory() / "cargo-timings/cargo-timing.html", EVIDENCE / "cargo-timing.html")


def performance(settings: dict) -> None:
    command = settings["command"]
    measured("Warm unchanged build", command)
    source = Path(settings.get("source", "src/main.rs"))
    original = source.read_bytes()
    edited = original + b"\n// Measure a source edit.\n"
    try:
        source.write_bytes(edited)
        measured("Source-edit build", command)
    finally:
        if source.read_bytes() != edited:
            raise RuntimeError("Source changed during benchmark; not overwriting it")
        source.write_bytes(original)
    measured("Restored-source build", command)

