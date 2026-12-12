"""Verify the runtime is independent of host Python search paths."""

import os
from pathlib import Path
import shutil


def isolated_environment(base: dict, runtime: Path) -> dict:
    env = dict(base)
    for name in tuple(env):
        if (name.upper().startswith(("PYTHON", "RUSTPYTHON"))
                or name.upper() in ("VIRTUAL_ENV", "CONDA_PREFIX", "PATH")):
            env.pop(name)
    # Both processes have absolute executable paths. Windows resolves
    # system DLLs independently of PATH; keep SystemRoot and the other OS settings.
    env["PATH"] = str(runtime)
    for name in ("python", "python3", "py", "rustpython"):
        if shutil.which(name, path=env["PATH"]):
            raise ValueError(f"Unexpected interpreter on isolated PATH: {name}")
    return env
