"""Build the separate embedded worker and locate its locked library source."""

import json
import os
from pathlib import Path

from .build import measured


def worker_paths(metadata: dict, settings: dict) -> tuple[Path, Path]:
    packages = [item for item in metadata["packages"] if item["name"] == "rustpython-pylib"]
    if len(packages) != 1:
        raise ValueError("Expected one RustPython standard library package")
    package = packages[0]
    revision = settings["rustpython_revision"]
    expected = f"git+https://github.com/RustPython/RustPython.git?rev={revision}#{revision}"
    if package["source"] != expected:
        raise ValueError("RustPython library does not match the locked source")
    # Use the repository root Lib, not the crate's symlink (text file on some Windows checkouts).
    rustpython = Path(package["manifest_path"]).resolve().parents[2]
    for path in (rustpython / "Lib/encodings/__init__.py",
                 rustpython / "Lib/PSF-LICENSE", rustpython / "LICENSE"):
        if not path.is_file():
            raise ValueError(f"Missing pinned RustPython resource: {path}")
    name = "cbpf-model-worker.exe" if os.name == "nt" else "cbpf-model-worker"
    worker = Path(metadata["target_directory"]) / settings["profile"] / name
    return worker, rustpython


def build_worker(settings: dict) -> tuple[Path, Path]:
    measured("Embedded model worker build", settings["command"])
    result = measured("Resolve locked worker resources", settings["metadata_command"], capture_output=True)
    worker, rustpython = worker_paths(json.loads(result.stdout), settings)
    if not worker.is_file():
        raise ValueError(f"Missing built model worker: {worker}")
    return worker.resolve(), rustpython.resolve()
