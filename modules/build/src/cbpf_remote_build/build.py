"""Run Cargo and record the time of each command."""

import os
import json
import re
from pathlib import Path
import shutil
import subprocess
import time

EVIDENCE = Path("build-evidence")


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
    warm_target = Path("target", settings.get("target_directory", "debug"), "deps").exists()
    label = "Application build (existing target)" if warm_target else "Application build (empty target)"
    if not benchmark:
        measured(label, settings["command"])
        return
    command = [*settings["command"], "--timings", "--verbose", "--color", "never"]
    observation = cargo_observation(label, command)
    (EVIDENCE / "application-build.json").write_text(
        json.dumps(observation, indent=2) + "\n", encoding="utf-8")
    shutil.copyfile("target/cargo-timings/cargo-timing.html", EVIDENCE / "cargo-timing.html")


def cargo_observation(label, command):
    started = time.monotonic()
    try:
        result = measured(label, command, capture_output=True, text=True, timeout=900)
    except subprocess.CalledProcessError as error:
        print(error.stderr or "", flush=True)
        raise
    compiled = re.findall(r"^\s*Compiling (\S+) v", result.stderr, re.MULTILINE)
    fresh = re.findall(r"^\s*Fresh (\S+) v", result.stderr, re.MULTILINE)
    print(f"{label}: compiled {compiled}; fresh packages {len(fresh)}", flush=True)
    return {"seconds": time.monotonic() - started, "compiled": compiled, "fresh": fresh}


def performance(settings: dict) -> None:
    command = [*settings["command"], "--verbose", "--color", "never"]
    observations = {}

    def rebuild(label):
        observations[label] = cargo_observation(label, command)
        (EVIDENCE / "rebuild-check.json").write_text(
            json.dumps(observations, indent=2) + "\n", encoding="utf-8")

    rebuild("Warm unchanged build")
    source = Path(settings.get("benchmark_source", "crates/ui/src/lib.rs"))
    original = source.read_bytes()
    edited = original + b"\n// Measure a source edit.\n"
    try:
        source.write_bytes(edited)
        rebuild("GUI source-edit build")
    finally:
        if source.read_bytes() != edited:
            raise RuntimeError("Source changed during benchmark; not overwriting it")
        source.write_bytes(original)
    rebuild("Restored-source build")
    unchanged = {"cbpf-remote-control", "cbpf-remote-model-execution", "cbpf-remote-core"}
    rebuilt = unchanged.intersection(observations["GUI source-edit build"]["compiled"])
    if rebuilt:
        raise ValueError(f"GUI-only edit recompiled independent crates: {sorted(rebuilt)}")
    if "cbpf-remote-ui" not in observations["GUI source-edit build"]["compiled"]:
        raise ValueError("GUI source-edit did not compile the UI crate")
