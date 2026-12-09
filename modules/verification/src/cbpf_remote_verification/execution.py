"""Verify the standalone execution package without compiling the application."""

import os
import platform
import sys

from .package import verify_package


def execution(settings: dict, ci: bool) -> None:
    if (platform.python_implementation() != "CPython" or sys.version_info[:2] < (3, 12)
            or (ci and sys.version_info[:2] != (3, 12))):
        raise ValueError("Execution fixture requires CPython 3.12 (or newer locally)")
    print(f"Execution fixture interpreter: CPython {platform.python_version()}", flush=True)
    env = dict(os.environ, CBPF_TEST_PYTHON=sys.executable)
    verify_package(settings, ci, name="execution", source="crates/model-execution", env=env)
