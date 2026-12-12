"""Verify the standalone execution package without compiling the application."""

import os
import platform
import sys
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path

from cbpf_remote_build.build import measured

from .package import package_settings, verify_package

EXECUTION_PACKAGE = "cbpf-remote-model-execution"


def interpreter_env(ci: bool) -> dict:
    if (platform.python_implementation() != "CPython" or sys.version_info[:2] < (3, 12)
            or (ci and sys.version_info[:2] != (3, 12))):
        raise ValueError("Execution fixture requires CPython 3.12 (or newer locally)")
    print(f"Execution fixture interpreter: CPython {platform.python_version()}", flush=True)
    return dict(os.environ, CBPF_TEST_PYTHON=sys.executable)


def execution(ci: bool) -> None:
    settings = package_settings(EXECUTION_PACKAGE, "--", "--test-threads=1", "--nocapture")
    verify_package(settings, ci, name="execution", source="crates/model-execution",
                   env=interpreter_env(ci))


@contextmanager
def source_checkout(settings: dict):
    """Acquire one exact public CBPF source revision for the selected checks."""
    revision = settings["revision"]
    with tempfile.TemporaryDirectory(prefix="cbpf-source-") as directory:
        root = Path(directory)
        measured("CBPF checkout init", ["git", "init", str(root)])
        measured("CBPF source fetch", ["git", "-C", str(root), "fetch", "--depth=1",
                                       settings["repository"], revision])
        measured("CBPF source checkout", ["git", "-C", str(root), "checkout",
                                          "--detach", "FETCH_HEAD"])
        actual = subprocess.check_output(
            ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
        ).strip()
        if actual != revision:
            raise ValueError(f"Unexpected CBPF source revision: {actual}")
        print(f"CBPF source revision: {actual}", flush=True)
        yield root


def cbpf_source(settings: dict, ci: bool, root: Path | None = None) -> None:
    """Verify real model loading with a shared or individually acquired source."""
    if root is None:
        with source_checkout(settings) as checkout:
            return cbpf_source(settings, ci, checkout)
    env = interpreter_env(ci)
    env["CBPF_TEST_SOURCE"] = str(root)
    settings = package_settings(EXECUTION_PACKAGE, "--test", "cbpf_source", "--", "--ignored", "--nocapture")
    verify_package(settings, ci, name="cbpf-source", source="crates/model-execution", env=env)
