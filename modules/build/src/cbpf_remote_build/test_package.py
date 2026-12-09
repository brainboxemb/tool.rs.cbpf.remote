"""Assemble the first Windows maintainer test artifact from verified inputs."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import zipfile

from .build import EVIDENCE, measured, record


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def windows_test_package(checkout, settings, product, profile):
    started = time.monotonic()
    evidence = json.loads((EVIDENCE / "runtime-check.json").read_text(encoding="utf-8"))
    geometry = json.loads((EVIDENCE / "runtime-cad-check.json").read_text(encoding="utf-8"))
    if not geometry["compiled_runtime_reused"] or not geometry["original_preserved"]:
        raise ValueError("Missing I012 desktop evidence")
    if evidence["guest_sha256"] != settings["guest_sha256"]:
        raise ValueError("Test package requires the exact qualified guest")
    if geometry.get("product_sha256") != sha(product):
        raise ValueError("Executable does not match desktop evidence")
    destination = EVIDENCE / "windows-test.zip"
    with tempfile.TemporaryDirectory(prefix="cbpf-test-package-") as directory:
        root = Path(directory)
        binary = root / "cbpf-remote.exe"
        shutil.copyfile(product, binary)
        shutil.copytree(EVIDENCE / "runtime-guest", root / "runtime")
        shutil.copyfile("examples/model.py", root / "model.py")
        shutil.copyfile("docs/windows-test.md", root / "README.md")
        if sha(binary) != sha(product):
            raise ValueError("Packaged executable checksum mismatch")
        if sha(root / "runtime/forge_unified.wasm") != settings["guest_sha256"]:
            raise ValueError("Packaged guest checksum mismatch")
        result = measured("Windows test package executable", [str(binary), "--hello"],
                          capture_output=True, timeout=30)
        if result.stdout not in (b"Hello, world!\n", b"Hello, world!\r\n") or result.stderr:
            raise ValueError("Packaged executable did not start")
        provenance = {"checkout": checkout, "runtime_revision": settings["revision"],
                      "cbpf_revision": settings["cbpf_revision"], "guest_sha256": settings["guest_sha256"],
                      "solidcraft": "0.57.0", "profile": profile, "product_sha256": geometry["product_sha256"],
                      "manual_test": "pending"}
        (root / "provenance.json").write_text(json.dumps(provenance, indent=2) + "\n", encoding="utf-8")
        paths = sorted(path for path in root.rglob("*") if path.is_file())
        (root / "SHA256SUMS.txt").write_text("".join(
            f"{sha(path)}  {path.relative_to(root).as_posix()}\n" for path in paths), encoding="utf-8")
        with zipfile.ZipFile(destination, "w", compression=zipfile.ZIP_DEFLATED) as archive:
            for path in sorted(root.rglob("*")):
                if path.is_file():
                    archive.write(path, path.relative_to(root).as_posix())
        with zipfile.ZipFile(destination) as archive:
            if archive.testzip() is not None:
                raise ValueError("Windows test package CRC failure")
    record("Windows test package", time.monotonic() - started)
    print(f"Windows test package SHA-256: {sha(destination)}", flush=True)
