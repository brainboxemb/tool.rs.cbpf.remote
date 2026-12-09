"""Check the real GUI with the installed or CI software OpenGL driver."""

import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import urllib.request

from cbpf_remote_build.build import EVIDENCE, measured, record


def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def gui(settings: dict, binary: Path, ci: bool) -> None:
    env = os.environ.copy()
    with tempfile.TemporaryDirectory(prefix="cbpf-gui-") as directory:
        root = Path(directory)
        command = [str(binary), "--gui-smoke"]
        if ci:
            started = time.monotonic()
            if os.name == "nt":
                windows = settings["windows"]
                archive = root / "mesa.7z"
                urllib.request.urlretrieve(windows["url"], archive)
                if sha256(archive) != windows["sha256"]:
                    raise ValueError("Mesa archive checksum mismatch")
                folder = root / "mesa"
                subprocess.run(["7z", "x", str(archive), f"-o{folder}", "-y"], check=True)
                drivers = list(folder.rglob("opengl32.dll"))
                if len(drivers) != 1:
                    raise ValueError("Expected one x64 OpenGL DLL")
                test_folder = root / "gui-test"
                test_folder.mkdir()
                shutil.copyfile(drivers[0], test_folder / "opengl32.dll")
                copy = test_folder / binary.name
                shutil.copyfile(binary, copy)
                if sha256(copy) != sha256(binary):
                    raise ValueError("GUI test executable changed")
                command = [str(copy), "--gui-smoke"]
            else:
                subprocess.run(["sudo", "apt-get", "install", "-y", "--no-install-recommends",
                                *settings["linux"]["packages"]], check=True)
                command = ["xvfb-run", "-a", *command]
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
            record("GUI setup", time.monotonic() - started)
        with (EVIDENCE / "gui-out.txt").open("wb") as out, (EVIDENCE / "gui-error.txt").open("wb") as err:
            measured("GUI smoke", command, stdout=out, stderr=err, timeout=30, env=env)
        output = (EVIDENCE / "gui-out.txt").read_text(encoding="utf-8").strip()
        print(output)
        if output != "GUI smoke passed":
            raise ValueError("GUI check failed")
