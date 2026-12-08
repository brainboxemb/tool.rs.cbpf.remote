"""Check the real SolidCraft desktop over its control port."""

import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
import zipfile

from .build import EVIDENCE, measured, record


def reference_call(port: int, token: str, method: str, params: dict) -> dict:
    # Independent reference client; it does not call the Rust client under test.
    request = {"id": 1, "method": method, "params": params, "token": token}
    with socket.create_connection(("127.0.0.1", port), timeout=2) as sock:
        sock.sendall(json.dumps(request).encode() + b"\n")
        with sock.makefile("rb") as stream:
            reply = json.loads(stream.readline(1024 * 1024))
    if reply.get("id") != 1 or reply.get("ok") is not True:
        raise ValueError("Reference control query failed")
    return reply["result"]


def read_revision(port: int, token: str) -> dict:
    return reference_call(port, token, "document.revision", {})


def check_box(port: int, token: str, binary: Path, token_file: Path) -> None:
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    original = read_revision(port, token)["document_id"]
    execute("solid.box", {"length": 5, "width": 6, "height": 7}, original)
    before = read_revision(port, token)
    original_geometry = execute("inspect.measure", {}, original)
    assert original_geometry["body_count"] == 1
    assert abs(original_geometry["bodies"][0]["volume_mm3"] - 210) <= 0.001
    inventory = execute("document.list", {})
    result = measured("First box command", [str(binary), "--solidcraft-box", str(port),
                                           str(token_file)], capture_output=True, timeout=60)
    observed = json.loads(result.stdout)
    target = observed["document_id"]
    after = execute("document.list", {})
    assert target != original
    assert after["active_document_id"] == target and after["start_page"] is False
    assert {row["document_id"] for row in after["documents"]} == {
        row["document_id"] for row in inventory["documents"]
    } | {target}
    row = next(row for row in after["documents"] if row["document_id"] == target)
    assert row["path"] is None and row["active"] is True
    geometry = execute("inspect.measure", {}, target)
    assert geometry == observed["measurement"] and geometry["body_count"] == 1
    body = geometry["bodies"][0]
    assert body["closed"] is True
    assert abs(body["volume_mm3"] - 24000) <= 0.001
    for actual, expected in zip(body["bbox"]["min"], [0, 0, 0], strict=True):
        assert abs(actual - expected) <= 0.001
    for actual, expected in zip(body["bbox"]["max"], [20, 30, 40], strict=True):
        assert abs(actual - expected) <= 0.001
    assert execute("inspect.measure", {}, original) == original_geometry
    # The unknown target must not fall through to the active document.
    try:
        execute("solid.box", {"length": 1, "width": 1, "height": 1}, "nonexistent-test-document")
    except ValueError:
        pass
    else:
        raise AssertionError("Unknown document accepted")
    assert execute("inspect.measure", {}, target) == geometry
    assert execute("inspect.measure", {}, original) == original_geometry
    execute("document.activate", {"document_id": original})
    assert read_revision(port, token) == before
    execute("document.activate", {"document_id": target})
    assert execute("document.list", {})["active_document_id"] == target
    observed.update(original_revision=before, original_geometry=original_geometry,
                    independent_measurement=geometry, unknown_target_refused=True,
                    original_preserved=True, new_tab_active=True)
    (EVIDENCE / "box-check.json").write_text(json.dumps(observed, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(observed), flush=True)


def fixture(desktop: Path, binary: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="cbpf-control-") as directory:
        root = Path(directory)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        control_dir = root / "control"
        control_dir.mkdir()
        token_file = control_dir / f"{port}.token"
        env = dict(os.environ, SOLIDCRAFT_CONTROL_DIR=str(control_dir),
                   XDG_CONFIG_HOME=str(root / "config"), XDG_DATA_HOME=str(root / "data"),
                   XDG_CACHE_HOME=str(root / "cache"), WINIT_UNIX_BACKEND="x11")
        env.pop("SOLIDCRAFT_CONTROL_TOKEN", None)
        if os.name == "nt":
            env["APPDATA"] = str(root / "config")
            env["LOCALAPPDATA"] = str(root / "data")
        started = time.monotonic()
        with (root / "desktop.log").open("wb") as log:
            host = subprocess.Popen([str(desktop), "--control", str(port)], env=env,
                                    stdout=log, stderr=subprocess.STDOUT)
            try:
                deadline = started + 60
                while True:
                    if host.poll() is not None:
                        raise RuntimeError("SolidCraft desktop exited before control startup")
                    try:
                        token = token_file.read_text(encoding="utf-8").strip()
                        before = read_revision(port, token)
                        break
                    except (OSError, ValueError):
                        if time.monotonic() >= deadline:
                            raise TimeoutError("SolidCraft control startup") from None
                        time.sleep(0.2)
                record("SolidCraft startup", time.monotonic() - started)
                result = measured("Direct control check",
                                  [str(binary), "--solidcraft-check", str(port), str(token_file)],
                                  capture_output=True, timeout=15)
                observed = json.loads(result.stdout)
                after = read_revision(port, token)
                if observed["revision"] != before or before != after:
                    raise AssertionError("Original document changed")
                inventory = observed["documents"]
                if inventory["active_document_id"] != before["document_id"] or not any(
                    row["document_id"] == before["document_id"] for row in inventory["documents"]
                ):
                    raise AssertionError("Active document missing from inventory")
                # Wrong token must be refused by the actual desktop.
                wrong = root / "wrong.token"
                wrong.write_text(("0" if token[0] != "0" else "1") + token[1:], encoding="utf-8")
                denied = subprocess.run([str(binary), "--solidcraft-check", str(port), str(wrong)],
                                        capture_output=True, timeout=15)
                if denied.returncode == 0 or b"authentication refused" not in denied.stderr:
                    raise AssertionError("Wrong token was not refused")
                if token.encode() in denied.stderr or wrong.read_bytes() in denied.stderr:
                    raise AssertionError("Token leaked in diagnostic")
                check_box(port, token, binary, token_file)
            finally:
                if host.poll() is None:
                    host.terminate()
                    try:
                        host.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        host.kill()
                        host.wait(timeout=10)
        # The app normally removes its token file on exit. Keep the token in a
        # private test file so this check actually reaches the closed port.
        token_file.parent.mkdir(exist_ok=True)
        token_file.write_text(token, encoding="utf-8")
        disconnected = subprocess.run([str(binary), "--solidcraft-check", str(port), str(token_file)],
                                      capture_output=True, timeout=15)
        if disconnected.returncode == 0:
            raise AssertionError("Closed desktop reported success")
        observed["independent_revision_before"] = before
        observed["independent_revision_after"] = after
        observed["wrong_token_refused"] = True
        observed["closed_desktop_refused"] = True
        (EVIDENCE / "control-check.json").write_text(json.dumps(observed, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(observed), flush=True)


def control(settings: dict, binary: Path, ci: bool) -> None:
    if not ci:
        desktop = os.environ.get("SOLIDCRAFT_DESKTOP")
        if not desktop:
            raise ValueError("Set SOLIDCRAFT_DESKTOP to the installed desktop executable")
        fixture(Path(desktop).resolve(), binary)
        return
    asset = settings["windows" if os.name == "nt" else "linux"]
    started = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="solidcraft-host-") as directory:
        root = Path(directory)
        archive = root / asset["name"]
        urllib.request.urlretrieve(settings["url"] + asset["name"], archive)
        with archive.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != asset["sha256"]:
                raise ValueError("SolidCraft package checksum mismatch")
        destination = root / "desktop"
        destination.mkdir()
        if os.name == "nt":
            with zipfile.ZipFile(archive) as bundle:
                bundle.extractall(destination)
        else:
            with tarfile.open(archive, "r:gz") as bundle:
                bundle.extractall(destination, filter="data")
            install = ["sudo", "apt-get", "install", "-y", "--no-install-recommends",
                       *settings["linux"]["packages"]]
            result = subprocess.run(install)
            if result.returncode:
                # Hosted runners can carry stale package lists.
                subprocess.run(["sudo", "apt-get", "update"], check=True)
                subprocess.run(install, check=True)
        name = "solidcraft.exe" if os.name == "nt" else "solidcraft"
        matches = [path for path in destination.rglob(name) if path.is_file()]
        if len(matches) != 1:
            raise ValueError(f"Expected one desktop executable: {matches}")
        desktop = matches[0]
        if os.name != "nt":
            desktop.chmod(0o755)
        record("SolidCraft package setup", time.monotonic() - started)
        if os.name == "nt":
            fixture(desktop, binary)
        else:
            measured("SolidCraft desktop fixture",
                     ["xvfb-run", "-a", sys.executable, "-m", "buildctl.control",
                      str(desktop), str(binary)], timeout=120)


if __name__ == "__main__":
    fixture(Path(sys.argv[1]), Path(sys.argv[2]))
