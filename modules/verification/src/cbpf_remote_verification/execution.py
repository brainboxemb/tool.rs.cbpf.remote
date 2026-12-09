"""Verify the standalone execution package without compiling the application."""

import os
import platform
import sys
import subprocess
import tempfile
from pathlib import Path

from cbpf_remote_build.build import measured

from .package import verify_package


def interpreter_env(ci: bool) -> dict:
    if (platform.python_implementation() != "CPython" or sys.version_info[:2] < (3, 12)
            or (ci and sys.version_info[:2] != (3, 12))):
        raise ValueError("Execution fixture requires CPython 3.12 (or newer locally)")
    print(f"Execution fixture interpreter: CPython {platform.python_version()}", flush=True)
    return dict(os.environ, CBPF_TEST_PYTHON=sys.executable)


def execution(settings: dict, ci: bool) -> None:
    verify_package(settings, ci, name="execution", source="crates/model-execution",
                   env=interpreter_env(ci))


def cbpf_source(settings: dict, ci: bool) -> None:
    """Acquire one exact public CBPF source revision and test real model loading."""
    env = interpreter_env(ci)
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
        env["CBPF_TEST_SOURCE"] = str(root)
        verify_package(settings, ci, name="cbpf-source", source="crates/model-execution", env=env)
