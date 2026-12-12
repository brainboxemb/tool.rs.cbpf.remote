"""Diagnostic-only comparison of same-version exact headless and desktop ray replies."""

import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import urllib.request
import zipfile

from cbpf_remote_build.build import EVIDENCE, measured
from .reference import ReferenceRefused, reference_call

SCRIPT = Path(__file__).resolve().parents[2] / "fixtures" / "ray-parity.json"
CLI_ASSETS = {
    "posix": ("solidcraft-cli-0.62.0-linux-x86_64.tar.gz",
              "95b8edbcf85d2e3674d302a0110df48987f32159c89395dffd6dd4b6f1bdb464"),
    "nt": ("solidcraft-cli-0.62.0-windows-x64.zip",
           "c4447929eb7e680148969f44b36f92b8e975cda500cfa592ea7ccb37"),
}


def write_evidence(name, value):
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    (EVIDENCE / name).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def headless_reference(settings, *, ci):
    """Run the exact JSON with the released headless engine, not Remote."""
    with tempfile.TemporaryDirectory(prefix="solidcraft-ray-reference-") as directory:
        root = Path(directory)
        if ci:
            name, digest = CLI_ASSETS[os.name]
            archive = root / name
            urllib.request.urlretrieve(settings["url"] + name, archive)
            with archive.open("rb") as stream:
                if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
                    raise ValueError("SolidCraft CLI package checksum mismatch")
            destination = root / "cli"
            destination.mkdir()
            if os.name == "nt":
                with zipfile.ZipFile(archive) as bundle:
                    bundle.extractall(destination)
            else:
                with tarfile.open(archive, "r:gz") as bundle:
                    bundle.extractall(destination, filter="data")
            matches = list(destination.rglob("solidcraft-cli.exe" if os.name == "nt" else "solidcraft-cli"))
            if len(matches) != 1:
                raise ValueError("Expected one headless executable")
            cli = matches[0]
            if os.name != "nt":
                cli.chmod(0o755)
        else:
            local = os.environ.get("SOLIDCRAFT_CLI")
            if not local:
                raise ValueError("Set SOLIDCRAFT_CLI to the same-version headless executable")
            cli = Path(local).resolve()
            name, digest = "local installation", None
        output = root / "result.json"
        # --json-out avoids PowerShell encoding and mixed diagnostic output.
        measured("Headless exact ray reference",
                 [str(cli), "run", str(SCRIPT), "--quiet", "--results", "--json-out", str(output)],
                 capture_output=True, timeout=30, cwd=root)
        results = json.loads(output.read_text(encoding="utf-8"))
        assert isinstance(results, list) and len(results) == 2, results
        reply = results[1]
        assert reply["frame"] == "rays" and not reply.get("warnings"), reply
        hits = reply["hits"]
        assert len(hits) == 4 and hits[-1] is None, hits
        for hit, point in zip(hits[:3], ([2.5, 3, 7], [0, 3, 7], [0, 0, 7]), strict=True):
            assert hit["body"] == "Body1" and math.dist(hit["point"], point) < 1e-8, hit
        assert hits[0].get("edge") is None and hits[0].get("vertex") is None, hits[0]
        assert hits[1].get("edge") is not None, hits[1]
        assert hits[2].get("vertex") is not None, hits[2]
        write_evidence("ray-headless.json", {"asset": name, "sha256": digest, "reply": reply})


def observe_desktop(port, token, document, geometry, *, active):
    """Only read the original fixture box. Do not activate background tabs."""
    def execute(command, params, target=None):
        request = {"command": command, "params": params}
        if target is not None:
            request["document"] = target
        return reference_call(port, token, "engine.execute", request)

    before = execute("document.list", {})
    assert (before["active_document_id"] == document) is active, "Wrong document activation"
    assert execute("inspect.measure", {}, document) == geometry
    params = json.loads(SCRIPT.read_text(encoding="utf-8"))["commands"][1]["params"]
    result = {"active_target": active, "request": params}
    try:
        result["reply"] = execute("view.pick", params, document)
    except ReferenceRefused:
        # ReferenceRefused represents a real protocol refusal, not a timeout.
        result["refused"] = True
    assert execute("document.list", {}) == before, "Read changed document inventory or activation"
    assert execute("inspect.measure", {}, document) == geometry, "Read changed geometry"
    result["document_preserved"] = True
    write_evidence("ray-desktop-active.json" if active else "ray-desktop-background.json", result)


def same_hit(actual, expected):
    if actual is None or expected is None:
        return actual is expected
    if not isinstance(actual, dict) or not isinstance(expected, dict):
        return False
    for key in ("body", "face", "edge", "vertex", "occurrence", "component"):
        if actual.get(key) != expected.get(key):
            return False
    for key in ("point", "normal"):
        if key not in actual or math.dist(actual[key], expected[key]) > 1e-9:
            return False
    return "depth" in actual and math.isclose(actual["depth"], expected["depth"], rel_tol=0, abs_tol=1e-9)


def verify_parity():
    """Called after the original Bracket acceptance, never instead of it."""
    headless = json.loads((EVIDENCE / "ray-headless.json").read_text(encoding="utf-8"))["reply"]
    outcomes = {}
    for mode in ("active", "background"):
        observation = json.loads((EVIDENCE / f"ray-desktop-{mode}.json").read_text(encoding="utf-8"))
        reply = observation.get("reply", {})
        hits = reply.get("hits", [])
        outcomes[mode] = (observation["document_preserved"] and reply.get("frame") == "rays"
                          and reply.get("warnings", []) == headless.get("warnings", [])
                          and len(hits) == len(headless["hits"])
                          and all(same_hit(a, b) for a, b in zip(hits, headless["hits"], strict=True)))
    write_evidence("ray-parity.json", outcomes)
    assert all(outcomes.values()), outcomes
