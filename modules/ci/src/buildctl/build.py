"""Run Cargo and record the time of each command."""

import os
from pathlib import Path
import re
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


def build(settings: dict) -> None:
    commands = settings["commands"]
    warm_target = Path("target/debug/deps").exists()
    measured("Existing-target build" if warm_target else "Cold build", commands["cold"])
    shutil.copyfile("target/cargo-timings/cargo-timing.html", EVIDENCE / "cargo-timing.html")
    measured("Warm unchanged build", commands["warm"])
    source = Path("src/main.rs")
    original = source.read_bytes()
    try:
        source.write_bytes(original + b"\n// Measure a source edit.\n")
        measured("Source-edit build", commands["source_edit"])
    finally:
        source.write_bytes(original)
    measured("Restored-source build", commands["source_edit"])


def package_names(tree: str) -> set[str]:
    return {re.sub(r" \(\*\)$", "", line) for line in tree.splitlines() if line.strip()}


def test(settings: dict, binary: Path, ci: bool) -> None:
    measured("Tests", settings["command"])
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "--prefix", "none", "--format", "{p}",
         "--edges", "normal,build"], text=True, encoding="utf-8"
    )
    (EVIDENCE / "cargo-tree.txt").write_text(tree, encoding="utf-8")
    packages = package_names(tree)
    line = f"Active packages including application: {len(packages)}"
    print(line)
    with (EVIDENCE / "timings.txt").open("a", encoding="utf-8") as stream:
        stream.write(line + "\n")
    for package in packages:
        name = package.split()[0]
        if any(name == prefix or name.startswith(prefix + "-")
               for prefix in settings["excluded_packages"]):
            raise ValueError(f"Unexpected active dependency: {name}")
    if ci:
        subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock", "src/main.rs"], check=True)
    result = measured("CLI smoke", [str(binary), "--hello"], capture_output=True, timeout=30)
    if result.stdout not in (b"Hello, world!\n", b"Hello, world!\r\n") or result.stderr:
        raise ValueError("Unexpected CLI output")
