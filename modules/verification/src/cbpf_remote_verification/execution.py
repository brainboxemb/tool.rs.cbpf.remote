"""Verify the standalone execution package without compiling the application."""

import os
import platform
import subprocess
import sys

from cbpf_remote_build.build import EVIDENCE, measured
from .product import package_names


def execution(settings: dict, ci: bool) -> None:
    if (platform.python_implementation() != "CPython" or sys.version_info[:2] < (3, 12)
            or (ci and sys.version_info[:2] != (3, 12))):
        raise ValueError("Execution fixture requires CPython 3.12 (or newer locally)")
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "-p", settings["package"], "--prefix", "none",
         "--format", "{p}", "--edges", "normal,build"], text=True, encoding="utf-8"
    )
    (EVIDENCE / "execution-cargo-tree.txt").write_text(tree, encoding="utf-8")
    names = {package.split()[0] for package in package_names(tree)}
    if names != set(settings["allowed_packages"]):
        raise ValueError(f"Unexpected execution dependency graph: {sorted(names)}")
    print(f"Execution package: {len(names)} packages; CPython {platform.python_version()}", flush=True)
    env = dict(os.environ, CBPF_TEST_PYTHON=sys.executable)
    measured("Execution package tests", settings["command"], env=env)
    if ci:
        subprocess.run(["git", "diff", "--exit-code", "--", "Cargo.lock",
                        "crates/model-execution"], check=True)
