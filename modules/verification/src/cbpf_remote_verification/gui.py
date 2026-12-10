"""Check the real GUI with the installed or CI software OpenGL driver."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from contextlib import contextmanager
import time
import urllib.request

from cbpf_remote_build.build import EVIDENCE, measured, record
from .clipboard import WindowsClipboard, PASTE_TEXT, COPY_TEXT
from .palette import differences


def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


@contextmanager
def prepare_gui(settings: dict, binary: Path, ci: bool):
    """Prepare one executable/driver copy shared by GUI checks."""
    with tempfile.TemporaryDirectory(prefix="cbpf-gui-") as directory:
        root = Path(directory)
        prepared = binary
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
                prepared = copy
            else:
                subprocess.run(["sudo", "apt-get", "install", "-y", "--no-install-recommends",
                                *settings["linux"]["packages"]], check=True)
            record("GUI setup", time.monotonic() - started)
        yield prepared

def gui(settings: dict, binary: Path, ci: bool, prepared: Path | None = None) -> None:
    if prepared is None:
        with prepare_gui(settings, binary, ci) as executable:
            return gui(settings, binary, ci, executable)
    command = [str(prepared), "--gui-smoke"]
    env = os.environ.copy()
    env.pop("CBPF_CLIPBOARD_SMOKE_EXTERNAL", None)
    clipboard = WindowsClipboard() if ci and os.name == "nt" else None
    if clipboard is not None:
        clipboard.set_text(PASTE_TEXT)
        if clipboard.get_text() != PASTE_TEXT:
            raise ValueError("External clipboard seed failed")
        env["CBPF_CLIPBOARD_SMOKE_EXTERNAL"] = "1"
    if ci:
        if os.name != "nt":
            command = ["xvfb-run", "-a", *command]
        env["LIBGL_ALWAYS_SOFTWARE"] = "1"
    with (EVIDENCE / "gui-out.txt").open("wb") as out, (EVIDENCE / "gui-error.txt").open("wb") as err:
        measured("GUI smoke", command, stdout=out, stderr=err, timeout=30, env=env)
    output = (EVIDENCE / "gui-out.txt").read_text(encoding="utf-8").strip()
    print(output)
    lines = output.splitlines()
    if len(lines) != 2 or lines[0] != "GUI smoke passed":
        raise ValueError("GUI check failed")
    observed = json.loads(lines[1])
    if (observed["rendered_panels"] != 7 or observed["rendered_themes"] != 3
            or observed["collapsed_rendered"] is not True or observed["connection_problem_recorded"] is not True
            or observed["clipboard_round_trip"] is not True):
        raise ValueError("Workbench diagnostics smoke failed")
    observed["clipboard_external_verified"] = False
    if clipboard is not None:
        copied = clipboard.get_text()
        if copied != COPY_TEXT or observed["clipboard_external_seed"] is not True:
            raise ValueError("Remote copy did not reach the Windows clipboard")
        observed["clipboard_external_verified"] = True
    (EVIDENCE / "workbench-check.json").write_text(json.dumps(observed, indent=2) + "\n", encoding="utf-8")
    errors = differences(observed.get("palettes"))
    if errors:
        raise ValueError("Workbench palette mismatch: " + "; ".join(errors))
