"""Check Linux-built Windows product bytes without compiling on Windows."""

import argparse
import json
from pathlib import Path
import platform
import subprocess

import yaml

from cbpf_remote_build.build import EVIDENCE, measured
from cbpf_remote_build.cross_windows import TARGET, pe_identity
from .gui import gui, gui_settings, prepare_gui
from .control import control, control_settings
from .cross_tests import verify_tests


def candidate_identity(folder: Path, checkout: str, cbpf_revision: str) -> tuple[Path, dict]:
    """Accept only the complete cross-build output for this exact checkout."""
    folder = folder.resolve(strict=True)
    binary = folder / "cbpf-remote.exe"
    manifest = folder / "identity.json"
    if ({p.name for p in folder.iterdir()} != {binary.name, manifest.name}
            or any(p.is_symlink() or not p.is_file() for p in (binary, manifest))):
        raise ValueError("Unexpected cross-build artifact inventory")
    identity = json.loads(manifest.read_text(encoding="utf-8"))
    if (identity.get("schema") != 1 or identity.get("status") != "compiled"
            or identity.get("target") != TARGET or identity.get("profile") != "dev"
            or not identity.get("host", "").startswith("Linux-")
            or identity.get("checkout_sha") != checkout
            or identity.get("cbpf_revision") != cbpf_revision
            or identity.get("runtime_verified") is not False):
        raise ValueError("Cross-build identity does not match the current checkout")
    observed = pe_identity(binary)
    if observed != identity.get("first_build") or observed != identity.get("unchanged_build"):
        raise ValueError("Cross-build executable identity mismatch")
    return binary, identity


def verify_candidate(folder: Path, tests: Path, checkout: str, source: Path,
                     dependencies: dict, ci: bool) -> None:
    if platform.system() != "Windows" or platform.machine().lower() not in ("amd64", "x86_64"):
        raise ValueError("Runtime experiment requires actual x64 Windows")
    EVIDENCE.mkdir(exist_ok=True)
    result_path = EVIDENCE / "cross-windows-runtime.json"
    result_path.unlink(missing_ok=True)
    portable = EVIDENCE / "portable-manifest.json"
    portable.unlink(missing_ok=True)
    revision = dependencies["cbpf"]["revision"]
    actual = subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip()
    if (actual != revision or not (source / "src/cbpf/__init__.py").is_file()
            or subprocess.check_output(["git", "-C", str(source), "status", "--porcelain"], text=True).strip()):
        raise ValueError("Exact clean pinned CBPF source required")
    binary, identity = candidate_identity(folder, checkout, revision)
    expected = identity["first_build"]
    result = {"schema": 1, "status": "incomplete", "checkout_sha": checkout,
              "cbpf_revision": revision, "target": TARGET, "host": platform.platform(),
              "executable": expected, "compiled_on": identity["host"],
              "product_rebuilt": False, "rust_tests_verified": False}
    def save():
        result_path.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    save()
    # Use the same real application checks as the existing hosted verification.
    # No Cargo, Rust installation or link command belongs in this path.
    hello = measured("Cross-built CLI smoke", [str(binary), "--hello"], capture_output=True, timeout=30)
    if hello.stdout not in (b"Hello, world!\n", b"Hello, world!\r\n") or hello.stderr:
        raise ValueError("Cross-built executable returned unexpected CLI output")
    result["cli"] = "passed"
    save()
    verify_tests(tests, checkout, binary, source)
    result["rust_tests_verified"] = True
    save()
    gui_config = gui_settings(dependencies["mesa"])
    with prepare_gui(gui_config, binary, ci) as prepared:
        if pe_identity(prepared) != expected:
            raise ValueError("Prepared GUI executable differs from cross-build")
        gui(gui_config, binary, ci, prepared)
        result["gui"] = "passed"
        save()
        control(control_settings(dependencies["solidcraft"]), binary, ci, source, prepared,
                rustpython_revision=dependencies["rustpython"]["revision"])
        if pe_identity(prepared) != expected:
            raise ValueError("GUI executable changed during runtime checks")
    observed = json.loads(portable.read_text(encoding="utf-8"))
    if (observed.get("sha256") != expected["sha256"]
            or observed.get("gui_executable_sha256") != expected["sha256"]
            or observed.get("remote_checkout") != checkout
            or observed.get("cbpf_revision") != revision
            or observed.get("rustpython_revision") != dependencies["rustpython"]["revision"]
            or observed.get("relocated_real_cad_verified") is not True
            or observed.get("relocated_gui_verified") is not True
            or pe_identity(binary) != expected):
        raise ValueError("Runtime checks are not bound to the exact candidate bytes")
    result["control"] = "passed"
    result["status"] = "runtime-verified"
    save()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--tests", required=True, type=Path)
    parser.add_argument("--ci", action="store_true")
    args = parser.parse_args()
    root = Path.cwd()
    checkout = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    config = yaml.safe_load((root / "ci.yml").read_text(encoding="utf-8"))
    verify_candidate(args.candidate, args.tests, checkout, root / "vendor/cbpf", config["dependencies"], args.ci)


if __name__ == "__main__":
    main()
