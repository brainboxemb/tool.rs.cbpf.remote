"""Assemble and verify a relocatable Windows preview, using the qualified inputs."""
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import zipfile


def inventory(root: Path) -> dict[str, str]:
    result = {}
    for path in sorted(root.rglob("*")):
        if path.is_file() and path != root / "manifest.json":
            with path.open("rb") as stream:
                result[path.relative_to(root).as_posix()] = hashlib.file_digest(stream, "sha256").hexdigest()
    return result


def copy_runtime(root: Path, prefix: Path) -> None:
    root.mkdir(parents=True)
    for name in ("python.exe", "python312.dll", "python3.dll"):
        shutil.copy2(prefix / name, root / name)
    for path in prefix.glob("vcruntime*.dll"):
        shutil.copy2(path, root / path.name)
    license_path = next((prefix / name for name in ("LICENSE.txt", "LICENSE")
                         if (prefix / name).is_file()), None)
    if license_path is None:
        raise ValueError("Missing CPython distribution license")
    shutil.copy2(license_path, root / "LICENSE.txt")
    shutil.copytree(prefix / "DLLs", root / "DLLs")
    shutil.copytree(prefix / "Lib", root / "Lib",
                    ignore=shutil.ignore_patterns("site-packages", "__pycache__", "test", "tests"))
    # CPython Windows path isolation: no registered interpreter or user site.
    (root / "python312._pth").write_text(".\nDLLs\nLib\n", encoding="ascii")


def assemble(root: Path, binary: Path, source: Path) -> dict:
    if os.name != "nt" or sys.version_info[:2] != (3, 12):
        raise ValueError("Windows x64 CPython 3.12 preview required")
    root.mkdir()
    shutil.copy2(binary, root / "cbpf-remote.exe")
    copy_runtime(root / "runtime/python", Path(sys.base_prefix))
    shutil.copytree(source / "src/cbpf", root / "runtime/cbpf/src/cbpf",
                    ignore=shutil.ignore_patterns("__pycache__"))
    (root / "examples").mkdir()
    shutil.copy2(source / "examples/absolute_box/model.py", root / "examples/absolute_box.py")
    (root / "README.txt").write_text(
        "CBPF Remote - Windows project preview\n"
        "Extract the complete archive. Start SolidCraft 0.57.0 with its control channel enabled.\n"
        "Start cbpf-remote.exe, Open examples/absolute_box.py, Connect, then Run.\n"
        "CPython and CBPF are included. No system Python or Git checkout required.\n"
        "Trusted local Python only; this is not a sandbox. Only the qualified Box subset is supported.\n"
        "This is an internal project preview, not a public release.\n", encoding="utf-8")
    sha = lambda cwd: subprocess.check_output(["git", "-C", str(cwd), "rev-parse", "HEAD"],
                                               text=True).strip()
    manifest = {"schema": 1, "status": "project-preview", "platform": "windows-x64",
                "remote_checkout": sha(Path.cwd()), "cbpf_revision": sha(source),
                "cpython_version": platform.python_version(),
                "cpython_origin": "GitHub Actions setup-python verified interpreter",
                "files": inventory(root)}
    (root / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return manifest


def relocate(root: Path, destination: Path, archive: Path) -> None:
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=3) as bundle:
        for path in root.rglob("*"):
            if path.is_file():
                bundle.write(path, path.relative_to(root).as_posix())
    with zipfile.ZipFile(archive) as bundle:
        bundle.extractall(destination)
    expected = json.loads((destination / "manifest.json").read_text(encoding="utf-8"))["files"]
    if inventory(destination) != expected:
        raise ValueError("Relocated preview inventory differs")


def isolated_environment() -> dict:
    env = dict(os.environ)
    for name in tuple(env):
        if name.upper().startswith("PYTHON") or name.upper() in ("VIRTUAL_ENV", "CONDA_PREFIX"):
            env.pop(name)
    windows = Path(env.get("SystemRoot", r"C:\Windows"))
    env["PATH"] = os.pathsep.join(map(str, (windows / "System32", windows)))
    return env


def verify_runtime(root: Path) -> None:
    python = root / "runtime/python/python.exe"
    code = ("import sys, pathlib; root=pathlib.Path(sys.executable).parent; "
            "assert sys.version_info[:2]==(3,12); "
            "assert all(pathlib.Path(p).is_relative_to(root) for p in sys.path); "
            "sys.path.insert(0,str(root.parent/'cbpf'/'src')); "
            "from cbpf import Box; from cbpf.forge import Forge; "
            "print('Bundled CPython and CBPF imported')")
    subprocess.run([str(python), "-I", "-S", "-B", "-c", code], check=True,
                   cwd=root, env=isolated_environment(), timeout=20)
