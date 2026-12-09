"""Assemble and relocate the actual embedded-worker qualification bundle."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import zipfile


def inventory(root: Path) -> dict[str, str]:
    result = {}
    for path in sorted(root.rglob("*")):
        if path.is_file() and path != root / "manifest.json":
            with path.open("rb") as stream:
                result[path.relative_to(root).as_posix()] = hashlib.file_digest(stream, "sha256").hexdigest()
    return result


def assemble(root: Path, binary: Path, worker: Path, rustpython: Path, source: Path,
             *, remote_revision: str, cbpf_revision: str, rustpython_revision: str) -> dict:
    root.mkdir()
    shutil.copy2(binary, root / binary.name)
    runtime = root / "runtime"
    runtime.mkdir()
    shutil.copy2(worker, runtime / worker.name)
    # Copy the real upstream Lib tree, not the host interpreter's installed Python.
    shutil.copytree(rustpython / "Lib", runtime / "Lib",
                    ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    shutil.copy2(rustpython / "LICENSE", runtime / "LICENSE-RustPython.txt")
    shutil.copytree(source / "src/cbpf", runtime / "cbpf/src/cbpf",
                    ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    example = root / "examples/absolute_box"
    example.mkdir(parents=True)
    shutil.copy2(source / "examples/absolute_box/model.py", example / "model.py")
    (root / "README.txt").write_text(
        "CBPF Remote - internal qualification bundle\n"
        "Extract the complete archive. Start SolidCraft 0.57.0 with its control channel enabled.\n"
        "Start CBPF Remote, open examples/absolute_box/model.py, Connect, then Run.\n"
        "RustPython and CBPF are included. No system Python or Git checkout is required.\n"
        "Trusted local source only; this is not a sandbox. Only the qualified Box subset is supported.\n"
        "Not a public distribution: CBPF redistribution license provenance is unresolved.\n",
        encoding="utf-8")
    manifest = {"schema": 1, "status": "internal-qualification", "engine": "RustPython",
                "remote_checkout": remote_revision, "cbpf_revision": cbpf_revision,
                "rustpython_revision": rustpython_revision, "files": inventory(root)}
    (root / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return manifest


def relocate(root: Path, destination: Path, archive: Path) -> None:
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=3) as bundle:
        for path in sorted(root.rglob("*")):
            if path.is_file():
                bundle.write(path, path.relative_to(root).as_posix())
    with zipfile.ZipFile(archive) as bundle:
        bundle.extractall(destination)
    expected = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
    actual = json.loads((destination / "manifest.json").read_text(encoding="utf-8"))
    if actual != expected or inventory(destination) != expected["files"]:
        raise ValueError("Relocated bundle inventory differs")
    # Python's ZIP extractor does not restore executable permission bits on Linux.
    if os.name != "nt":
        for relative in expected["files"]:
            source = root / relative
            if source.stat().st_mode & 0o111:
                (destination / relative).chmod(source.stat().st_mode & 0o777)


def isolated_environment(base: dict, runtime: Path) -> dict:
    env = dict(base)
    for name in tuple(env):
        if (name.upper().startswith(("PYTHON", "RUSTPYTHON"))
                or name.upper() in ("VIRTUAL_ENV", "CONDA_PREFIX", "PATH")):
            env.pop(name)
    # Native app and child are addressed by absolute path. Keep no system
    # interpreter search directory. Windows retains standard system DLL paths.
    paths = [runtime]
    if os.name == "nt":
        windows = Path(env.get("SystemRoot", r"C:\Windows"))
        paths.extend((windows / "System32", windows))
    env["PATH"] = os.pathsep.join(map(str, paths))
    return env
