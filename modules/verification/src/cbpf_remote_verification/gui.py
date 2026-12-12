"""Check the real GUI with the installed or CI software OpenGL driver."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from contextlib import contextmanager
import time
import urllib.request
import yaml

from cbpf_remote_build.build import EVIDENCE, measured, record
from .clipboard import WindowsClipboard, PASTE_TEXT, COPY_TEXT
from .palette import differences
from .linux_packages import install_packages


def sha256(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def gui_settings(mesa: dict) -> dict:
    return {"linux": {"packages": ["libxkbcommon-x11-0"]}, "windows": mesa}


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
                install_packages(settings["linux"]["packages"])
            record("GUI setup", time.monotonic() - started)
        yield prepared

def prepare_assistant_fixture(root: Path, run_context: bool = False) -> bytes:
    """Prepare a fresh deterministic peer and independent expected context.

    Used by the disconnected GUI check and the separately connected model check.
    No agent credentials or CAD token are included in the payload.
    """
    fixture = Path(__file__).resolve().parents[2] / "fixtures" / "assistant_peer.py"
    shutil.copyfile(fixture, root / "peer.py")
    saved_source = b"# Saved model source\n"
    (root / "model.py").write_bytes(saved_source)
    reference_root = Path(__file__).resolve().parents[4] / "src" / "reference"
    catalog = json.loads((reference_root / "modeling.json").read_text(encoding="utf-8"))
    provenance = json.loads((reference_root / "provenance.json").read_text(encoding="utf-8"))
    box = next(row for row in catalog["operations"] if row["id"] == "primitives3d.box")
    fields = ("id", "name", "syntax", "summary", "description", "parameters",
              "returns", "return_description")
    public_box = {key: box[key] for key in fields if key in box}
    for key in ("usage", "examples"):
        if key in box:
            public_box[key] = [{field: row[field] for field in ("name", "description", "code") if field in row}
                               for row in box[key]]
    expected = {"question": "context question", "source": 'model = Box(\n# Unsaved "é" ```\n',
                "cbpf_reference": {"revision": provenance["source_sha"],
                                   "entries": [public_box]}}
    (root / "peer.context").write_text(json.dumps(expected), encoding="utf-8")
    if run_context:
        expected_result = {"question": "Explain failed run", "run_result": {"kind": "Run",
            "outcome": "failed_outcome_uncertain", "geometry": {"available": False},
            "parameters": {"available": False}, "diagnostic": "Synthetic failure: café"}}
        (root / "peer.run_context").write_text(json.dumps(expected_result), encoding="utf-8")
    return saved_source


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
    if (observed.get("reference_verified") is not True
            or observed.get("reference_operation") != "primitives3d.box"
            or observed.get("reference_signature") != "Box(length, width, height, *, anchor=Anchor.CENTER, name=None)"
            or observed.get("reference_source_unchanged") is not True
            or observed.get("reference_no_cad") is not True):
        raise ValueError("Version-matched API reference GUI check failed")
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

    # Screenshots are from synthetic GUI fixtures, never a user's session.
    visual = EVIDENCE.resolve() / "screenshots"
    visual.mkdir(exist_ok=True)
    expected_screenshots = ("workbench-dark", "workbench-light", "project-dark", "project-light", "yaml-editor-light", "assistant-setup-dark")
    for name in expected_screenshots:
        (visual / f"{name}.bmp").unlink(missing_ok=True)
    env["CBPF_GUI_EVIDENCE"] = str(visual)

    # Separate actual window and local project fixture; no SolidCraft needed.
    with tempfile.TemporaryDirectory(prefix="cbpf-project-smoke-") as directory:
        root = Path(directory) / "Example catalog"
        root.mkdir()
        (root / "helpers").mkdir()
        for folder in ("assemblies", "basic", "components"):
            (root / folder).mkdir()
        (root / "ci.yml").write_text("schema: 1\n", encoding="utf-8")
        model = b"from cbpf import Box\nmodel = Box(1,2,3)\n"
        helper = b"def helper():\n    return 1\n"
        (root / "model.py").write_bytes(model)
        (root / "helpers/helper.py").write_bytes(helper)
        (root / "proj.yml").write_text("schema: 1\nentry: model.py\n", encoding="utf-8")
        named = root / "named"
        named.mkdir()
        named_files = {"center.py":b"from cbpf import Box\nmodel = Box(1,2,3)\n",
                       "edge.py":b"from cbpf import Box\nmodel = Box(2,3,4)\n",
                       "helper.py":b"def helper():\n    return 2\n",
                       "proj.yml":b"schema: 2\nimport_paths: ['.']\ntargets:\n  - {name: Center, entry: center.py}\n  - {name: Edge, entry: edge.py}\n"}
        for name, content in named_files.items():
            (named / name).write_bytes(content)
        args = [str(prepared), "--gui-project-smoke", str(root)]
        if ci and os.name != "nt":
            args = ["xvfb-run", "-a", *args]
        result = measured("Project Explorer GUI", args, capture_output=True, timeout=30, env=env)
        project = json.loads(result.stdout)
        if (project["source_tabs"] != 4 or project["dirty_tabs"] != 2
                or not all(project[key] is True for key in ("project_saved","project_run_refused","refresh_verified","failed_scan_preserved"))):
            raise ValueError("Project Explorer GUI acceptance failed")
        if (root / "model.py").read_bytes() != model or (root / "helpers/helper.py").read_bytes() != helper:
            raise ValueError("Project Explorer changed a source file")
        settings = yaml.safe_load((root / "proj.yml").read_text(encoding="utf-8"))
        if settings != {"schema":1,"entry":"model.py","import_paths":["helpers"]}:
            raise ValueError("Unexpected saved project descriptor")
        if not all(project[key] is True for key in ("recent_order_verified","recent_reopen_verified",
                "recent_reload_verified","recent_clear_verified","recent_no_cad")):
            raise ValueError("Open Recent GUI acceptance failed")
        if json.loads((root / "recent-smoke.json").read_text(encoding="utf-8")) != {"workspace":[],"files":[]}:
            raise ValueError("Open Recent did not persist the cleared list")
        if (project["named_source_tabs"] != 7 or project["named_dirty_tabs"] != 4
                or not all(project[key] is True for key in ("named_targets_verified","named_target_dropdown_rendered",
                    "named_dirty_tabs_preserved","named_target_run_refused","named_no_cad",
                    "automatic_source_association_verified","existing_tab_association_verified","project_panel_switch_verified","project_switch_decisions_verified","yaml_editor_verified"))):
            raise ValueError("Named project target GUI acceptance failed")
        if any((named / name).read_bytes() != content for name, content in named_files.items()):
            raise ValueError("Named project source or descriptor changed")
        project.update(source_files_unchanged=True, settings=settings, recent_disk_clear_verified=True, named_files_unchanged=True)
        (EVIDENCE / "project-check.json").write_text(json.dumps(project, indent=2)+"\n", encoding="utf-8")

    # Actual delivered executable refuses even a valid external peer profile.
    with tempfile.TemporaryDirectory(prefix="cbpf-assistant-smoke-") as directory:
        root = Path(directory)
        saved_source = prepare_assistant_fixture(root)
        args = [str(prepared), "--gui-assistant-smoke", sys.executable, str(root)]
        if ci and os.name != "nt":
            args = ["xvfb-run", "-a", *args]
        with (EVIDENCE / "assistant-out.txt").open("wb") as out, (EVIDENCE / "assistant-error.txt").open("wb") as err:
            measured("Assistant admission GUI", args, stdout=out, stderr=err, timeout=100, env=env)
        assistant = json.loads((EVIDENCE / "assistant-out.txt").read_text(encoding="utf-8"))
        verify_blocked_assistant(root, saved_source, assistant)
        (EVIDENCE / "assistant-check.json").write_text(json.dumps(assistant, indent=2)+"\n", encoding="utf-8")

    # The fixture will not advance until the actual renderer callback completes.
    for name in expected_screenshots:
        path = visual / f"{name}.bmp"
        with path.open("rb") as stream:
            header = stream.read(54)
        width = int.from_bytes(header[18:22], "little", signed=True)
        height = -int.from_bytes(header[22:26], "little", signed=True)
        if (len(header) != 54 or header[:2] != b"BM" or width < 360 or height < 300
                or path.stat().st_size != 54 + ((width * 3 + 3) & ~3) * height):
            raise ValueError(f"Invalid rendered GUI screenshot: {name}")


def verify_blocked_assistant(root: Path, saved_source: bytes, observed: dict) -> None:
    keys = ("sandbox_required", "direct_connect_refused", "native_dock_verified",
            "approval_refused", "no_process", "source_unchanged", "no_cad", "panel_closed")
    if not all(observed.get(key) is True for key in keys):
        raise ValueError("Assistant launch restriction not verified")
    if any((root / name).exists() for name in ("peer.launched", "peer.started", "peer.complete", "peer.failure", "not-granted.txt")):
        raise ValueError("External peer ran despite the restriction")
    if (root / "model.py").read_bytes() != saved_source:
        raise ValueError("Blocked Assistant changed saved source")
    observed["saved_source_unchanged"] = True
    observed["peer_not_launched"] = True
