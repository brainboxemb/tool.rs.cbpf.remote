"""Check the real SolidCraft desktop over its control port."""

import hashlib
import json
import math
import os
from pathlib import Path
import re
import socket
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
import zipfile

from cbpf_remote_build.build import EVIDENCE, measured, record
from .portable import isolated_environment
from .linux_packages import install_packages
from .reference import ReferenceRefused, reference_call
from .scope import check_scope
from .wasm import prepare_real_cad_fixture, real_cad_fixture


def measured_control_check(label: str, prefix: str, token: str, args: list[str], **kwargs):
    """Retain the actual failing application's output, without retrying a CAD request."""
    try:
        return measured(label, args, capture_output=True, **kwargs)
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
        for stream in ("stdout", "stderr"):
            data = getattr(error, stream, None) or b""
            if isinstance(data, str):
                data = data.encode("utf-8", errors="replace")
            data = re.sub(re.escape(token.encode()), b"[redacted]", data, flags=re.I)
            data = re.sub(rb"(?i)[0-9a-f]{32,}", b"[redacted-hex]", data)
            limit = 64 * 1024
            if len(data) > limit:
                data = b"[earlier output omitted]\n" + data[-limit:]
            try:
                (EVIDENCE / f"{prefix}-{stream}.txt").write_bytes(data)
            except OSError:
                print(f"Could not retain {prefix} {stream}", flush=True)
        raise


def retain_desktop_failure(path: Path) -> None:
    try:
        with path.open("rb") as stream:
            stream.seek(max(0, path.stat().st_size - 65536))
            log = stream.read().decode("utf-8", errors="replace")
        # Tokens are hexadecimal, 32–128 characters; also redact long document IDs.
        log = re.sub(r"(?i)[0-9a-f]{32,}", "[redacted-hex]", log)
        (EVIDENCE / "desktop-error.log").write_text(log, encoding="utf-8")
    except OSError:
        print("Desktop failure log could not be retained", flush=True)


def read_revision(port: int, token: str) -> dict:
    return reference_call(port, token, "document.revision", {})


def check_box(port: int, token: str, binary: Path, token_file: Path,
              original: str, before: dict, original_geometry: dict) -> None:
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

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
    except ReferenceRefused:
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


def check_model(port: int, token: str, binary: Path, token_file: Path,
                cbpf_source: Path, original: str, before: dict, original_geometry: dict,
                app_env: dict, cwd: Path) -> None:
    """Independently verify the actual CBPF model, not the direct box fixture."""
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    inventory = execute("document.list", {})
    original_ids = {row["document_id"] for row in inventory["documents"]}
    previous = {document: execute("inspect.measure", {}, document) for document in original_ids}
    args = [str(binary), "--run-model", str(port), str(token_file)]
    with tempfile.TemporaryDirectory(prefix="cbpf-invalid-") as directory:
        for name, source, expected in (
            ("invalid.py", "from cbpf import Box\nmodel = Box(", b"Runtime"),
            ("missing-model.py", "from cbpf import Box\n# No model yet\n",
             b"Create a Shape, Shape2D or Sketch object"),
        ):
            path = Path(directory) / name
            path.write_text(source, encoding="utf-8")
            denied = subprocess.run([*args, str(path)], capture_output=True, timeout=45,
                                    env=app_env, cwd=cwd)
            assert denied.returncode != 0 and expected in denied.stderr, denied.stderr
            assert b"No CAD document was created." in denied.stderr
            assert b"partial new tab" not in denied.stderr
            assert token.encode() not in denied.stderr
            assert execute("document.list", {}) == inventory
            for document, geometry in previous.items():
                assert execute("inspect.measure", {}, document) == geometry

    path = cbpf_source / "examples" / "absolute_box" / "model.py"
    saved = path.read_bytes()
    result = measured("Actual RustPython CBPF model command", [*args, str(path)],
                      capture_output=True, timeout=45, env=app_env, cwd=cwd)
    observed = json.loads(result.stdout)
    target = observed["document_id"]
    assert target not in original_ids
    after = execute("document.list", {})
    assert after["active_document_id"] == target and after["start_page"] is False
    assert {row["document_id"] for row in after["documents"]} == original_ids | {target}
    row = next(row for row in after["documents"] if row["document_id"] == target)
    assert row["path"] is None and row["active"] is True
    geometry = execute("inspect.measure", {}, target)
    assert geometry == observed["measurement"] and geometry["body_count"] == 1
    body = geometry["bodies"][0]
    assert body["closed"] is True and abs(body["volume_mm3"] - 24000) <= 0.001
    for actual, expected in zip(body["bbox"]["min"], [-30, -20, 20], strict=True):
        assert abs(actual - expected) <= 0.001
    for actual, expected in zip(body["bbox"]["max"], [30, 20, 30], strict=True):
        assert abs(actual - expected) <= 0.001
    assert observed["design"]["backend"] == "solidcraft"
    assert observed["design"]["bodies"] == [body["name"]]
    assert observed["native_calls"] == 1
    assert observed["design"]["bodies"] == [body["name"]] and observed["design"]["backend"] == "solidcraft"
    for document, preserved in previous.items():
        assert execute("inspect.measure", {}, document) == preserved
    assert execute("inspect.measure", {}, original) == original_geometry
    execute("document.activate", {"document_id": original})
    assert read_revision(port, token) == before
    execute("document.activate", {"document_id": target})
    assert execute("document.list", {})["active_document_id"] == target
    assert path.read_bytes() == saved
    observed.update(independent_measurement=geometry, original_preserved=True,
                    source_file_unchanged=True, previous_documents_preserved=True, invalid_source_refused=True,
                    no_system_python_path=True,
                    missing_model_refused=True, new_tab_active=True)
    (EVIDENCE / "model-check.json").write_text(json.dumps(observed, indent=2) + "\n", encoding="utf-8")
    print("I016_REAL_CAD_EVIDENCE", json.dumps(observed), flush=True)


def geometry_baseline(execute, inventory: dict, previous: dict | None) -> dict:
    """Keep independently verified geometry across contiguous cases."""
    identifiers = [row["document_id"] for row in inventory["documents"]]
    if len(set(identifiers)) != len(identifiers):
        raise AssertionError("Duplicate document ID in geometry inventory")
    if previous is None:
        return {document: execute("inspect.measure", {}, document) for document in identifiers}
    if set(identifiers) != set(previous):
        raise AssertionError("Document inventory changed between geometry cases")
    return previous


def verify_preserved_geometry(execute, previous: dict) -> None:
    for document, expected in previous.items():
        if execute("inspect.measure", {}, document) != expected:
            raise AssertionError(f"Previous document geometry changed: {document}")


def check_primitives(port: int, token: str, binary: Path, token_file: Path,
                     cbpf_source: Path, original: str, before: dict,
                     app_env: dict, cwd: Path) -> None:
    """Verify additional actual primitives using the same model-run path."""
    import math

    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    def near(actual, expected, floor):
        return math.isclose(actual, expected, rel_tol=0, abs_tol=max(floor, 1e-6 * abs(expected)))

    results = {}
    args = [str(binary), "--run-model", str(port), str(token_file)]
    with tempfile.TemporaryDirectory(prefix="cbpf-primitives-") as directory:
        centered = Path(directory) / "centered_box.py"
        centered.write_text("from cbpf import Box\nmodel = Box(20, 30, 40)\n", encoding="utf-8")
        large = Path(directory) / "large_box.py"
        large.write_text("# " + "é🧰" * 8192 + "\nfrom cbpf import Box\nmodel = Box(20, 30, 40)\n", encoding="utf-8")
        assert 32768 < large.stat().st_size < 128 * 1024
        cases = [
            ("large_box", large, [-10, -15, -20], [10, 15, 20], 24000, 1),
            ("centered_box", centered, [-10, -15, -20], [10, 15, 20], 24000, 1),
            ("absolute_sphere", cbpf_source / "examples/absolute_sphere/model.py",
             [-5, -4, 0], [15, 16, 20], 4000 * math.pi / 3, 1),
            ("cylinder_z", cbpf_source / "examples/cylinder_z/model.py",
             [-5, -5, -10], [5, 5, 10], 500 * math.pi, 1),
            ("cut", cbpf_source / "examples/cut/model.py",
             [-30, -20, -5], [30, 20, 5], 22000, 2),
            ("join", cbpf_source / "examples/join/model.py",
             [-10, -10, -2.5], [10, 10, 10.5], 3700, 2),
            ("intersect", cbpf_source / "examples/intersect/model.py",
             [-10, -5, -5], [10, 5, 5], 2000, 2),
        ]
        previous = None
        for name, path, low, high, volume, calls in cases:
            inventory = execute("document.list", {})
            previous = geometry_baseline(execute, inventory, previous)
            saved = path.read_bytes()
            result = measured(f"Actual CBPF primitive {name}", [*args, str(path)],
                              capture_output=True, timeout=45, env=app_env, cwd=cwd)
            assert path.read_bytes() == saved
            observed = json.loads(result.stdout)
            target = observed["document_id"]
            assert target not in previous
            after = execute("document.list", {})
            assert after["active_document_id"] == target and after["start_page"] is False
            assert {row["document_id"] for row in after["documents"]} == set(previous) | {target}
            row = next(row for row in after["documents"] if row["document_id"] == target)
            assert row["path"] is None and row["active"] is True
            execute("document.activate", {"document_id": original})
            assert read_revision(port, token) == before
            execute("document.activate", {"document_id": target})
            assert execute("document.list", {})["active_document_id"] == target
            geometry = execute("inspect.measure", {}, target)
            # Keep both observations even when qualification fails. Do not retry
            # or relax the geometric acceptance criteria to hide a mismatch.
            (EVIDENCE / f"primitive-{name}-observations.json").write_text(
                json.dumps({"remote": observed["measurement"], "independent": geometry},
                           indent=2) + "\n", encoding="utf-8")
            if geometry != observed["measurement"]:
                raise AssertionError(f"{name}: measurement mismatch: " + json.dumps(
                    {"remote": observed["measurement"], "independent": geometry}))
            assert geometry["body_count"] == 1, f"{name}: expected exactly one body"
            body = geometry["bodies"][0]
            assert body["closed"] is True and near(body["volume_mm3"], volume, 1e-5)
            assert all(near(a, b, 1e-6) for a, b in zip(body["bbox"]["min"], low, strict=True))
            assert all(near(a, b, 1e-6) for a, b in zip(body["bbox"]["max"], high, strict=True))
            assert observed["design"]["backend"] == "solidcraft"
            assert observed["design"]["bodies"] == [body["name"]] and observed["native_calls"] == calls
            verify_preserved_geometry(execute, previous)
            previous[target] = geometry
            observed.update(independent_measurement=geometry, previous_documents_preserved=True,
                            source_file_unchanged=True, new_tab_active=True)
            results[name] = observed
            # Retain earlier successful cases even if a later case fails.
            (EVIDENCE / "primitive-check.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
            print("MODEL_GEOMETRY_EVIDENCE", name, json.dumps(observed), flush=True)


def check_representative_models(port: int, token: str, binary: Path, token_file: Path,
                                cbpf_source: Path, original: str, before: dict,
                                app_env: dict, cwd: Path) -> None:
    """Check the execution boundary, not the CBPF geometry algorithm."""
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    results = {}
    args = [str(binary), "--run-model", str(port), str(token_file)]
    previous = None
    for name, calls, count in (("parameter_box", 6, 1),
                               ("sketch_plate", 5, 0), ("independent_bodies", 2, 2),
                               ("flex_bench_dog", None, 1), ("bolted_flange", 5, 1)):
        path = (Path(__file__).resolve().parents[2] / "fixtures" / f"{name}.py"
                if name in ("flex_bench_dog", "bolted_flange") else cbpf_source / "examples" / name / "model.py")
        saved = path.read_bytes()
        if name == "bolted_flange":
            normalized = path.read_text(encoding="utf-8").encode("utf-8")
            blob = hashlib.sha1(f"blob {len(normalized)}\0".encode("ascii") + normalized).hexdigest()
            assert blob == "5135ff31abeada8a62fb86d3c5486809e00d2055", blob
        inventory = execute("document.list", {})
        previous = geometry_baseline(execute, inventory, previous)
        result = measured(f"Actual CBPF integration {name}", [*args, str(path)],
                          capture_output=True, timeout=45, env=app_env, cwd=cwd)
        observed = json.loads(result.stdout)
        target = observed["document_id"]
        after = execute("document.list", {})
        assert target not in previous
        assert {row["document_id"] for row in after["documents"]} == set(previous) | {target}
        assert after["active_document_id"] == target
        assert next(row for row in after["documents"] if row["document_id"] == target)["path"] is None
        execute("document.activate", {"document_id": original})
        assert read_revision(port, token) == before
        execute("document.activate", {"document_id": target})
        geometry = execute("inspect.measure", {}, target)
        assert observed["measurement"] == geometry and geometry["body_count"] == count
        # A recorded connector fixture and a real CAD session can return
        # different topology information. Exact fixture parity is tested
        # separately in Rust; the real integration checks the actual result.
        print("REPRESENTATIVE_MODEL_RAW", name, json.dumps(observed), flush=True)
        assert observed["design"]["backend"] == "solidcraft", observed
        assert observed["native_calls"] > (8 if calls is None else 0), observed
        assert path.read_bytes() == saved
        revision_before = execute("document.revision", {}, target)
        table_all = execute("parameters.list", {"filter":"all"}, target)
        revision = execute("document.revision", {}, target)
        if name == "bolted_flange":
            # Preserve the actual mismatched revision or parameter response on failure.
            observed.update(independent_measurement=geometry, independent_parameter_table=table_all,
                            independent_revision_before=revision_before, independent_revision_after=revision)
            results[name] = observed
            (EVIDENCE / "representative-models.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
            assert revision_before == revision, observed
        assert observed["parameter_error"] is None
        assert observed["parameter_observation"] == {**revision, "table": table_all}
        observed["parameter_observation_verified"] = True
        if name == "parameter_box":
            table = execute("parameters.list", {"filter":"user"}, target)
            expected = {"width_mm": 60, "wall_mm": 3, "inner_mm": 54, "height_mm": 10, "scale_ratio": 2}
            assert {row["name"]:row["value"] for row in table["parameters"]} == expected
            observed["parameter_table"] = table
        elif name == "sketch_plate":
            inspected = execute("document.inspect", {}, target)
            assert any(row["name"] == "Plate" and row["profiles"] == 3 for row in inspected["sketches"])
            observed["sketches"] = inspected["sketches"]
        elif name == "flex_bench_dog":
            body = geometry["bodies"][0]
            assert body["closed"] is True
            assert abs(body["volume_mm3"] - 11711.40681062187) <= 0.05, body
            assert all(abs(a - b) <= 0.0001 for a, b in zip(body["bbox"]["min"], [-11,-11,-20], strict=True)), body
            assert all(abs(a - b) <= 0.0001 for a, b in zip(body["bbox"]["max"], [11,11,20], strict=True)), body
        elif name == "bolted_flange":
            body = geometry["bodies"][0]
            assert body["closed"] is True
            assert abs(body["volume_mm3"] - 87289.15187999241) <= 0.01, body
            assert all(abs(a - b) <= 0.0001 for a, b in zip(body["bbox"]["min"], [-50,-50,0], strict=True)), body
            assert all(abs(a - b) <= 0.0001 for a, b in zip(body["bbox"]["max"], [50,50,26], strict=True)), body
            table = execute("parameters.list", {"filter":"user"}, target)
            expected = {"flange_diameter_mm": (100, "mm"), "flange_thickness_mm": (10, "mm"),
                        "hub_diameter_mm": (44, "mm"), "hub_height_mm": (16, "mm"),
                        "bore_diameter_mm": (24, "mm"), "bolt_diameter_mm": (9, "mm"),
                        "bolt_circle_mm": (70, "mm"), "bolt_count": (6, "")}
            assert table["count"] == len(expected)
            assert {row["name"]: (row["value"], row["unit"]) for row in table["parameters"]} == expected
            assert all(row["error"] is None for row in table["parameters"])
            observed["parameter_table"] = table
            observed["catalog_source_blob"] = "5135ff31abeada8a62fb86d3c5486809e00d2055"
        verify_preserved_geometry(execute, previous)
        previous[target] = geometry
        observed.update(independent_measurement=geometry, source_file_unchanged=True,
                        previous_documents_preserved=True, new_tab_active=True)
        results[name] = observed
        (EVIDENCE / "representative-models.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
        print("REPRESENTATIVE_MODEL_EVIDENCE", name, json.dumps(observed), flush=True)


def check_bracket(port: int, token: str, binary: Path, token_file: Path,
                  app_env: dict, cwd: Path) -> None:
    """Verify the unchanged catalog model with the direct drilling implementation."""
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    path = Path(__file__).resolve().parents[2] / "fixtures" / "bracket.py"
    saved = path.read_bytes()
    normalized = path.read_text(encoding="utf-8").encode("utf-8")
    blob = hashlib.sha1(f"blob {len(normalized)}\0".encode("ascii") + normalized).hexdigest()
    assert blob == "add45b8c4f874012148e0a9455dcd1916db3d7fd", blob
    inventory = execute("document.list", {})
    original = inventory["active_document_id"]
    previous = geometry_baseline(execute, inventory, None)
    evidence = {"catalog_source_blob": blob, "passed": False, "edits": {}}

    def observe():
        after = execute("document.list", {})
        new = [row for row in after["documents"] if row["document_id"] not in previous]
        evidence.update(new_documents=len(new), source_unchanged=path.read_bytes() == saved)
        assert len(new) == 1, new
        target = new[0]["document_id"]
        evidence["stage_active"] = after["active_document_id"] == target
        evidence["new_tab_unsaved"] = new[0]["path"] is None
        geometry = execute("inspect.measure", {}, target)
        evidence["measurement"] = geometry
        verify_preserved_geometry(execute, previous)
        evidence["previous_documents_preserved"] = True
        return target, geometry

    def verify(target, width, diameter):
        geometry = execute("inspect.measure", {}, target)
        assert geometry["body_count"] == 1, geometry
        body = geometry["bodies"][0]
        expected = (6 * (40 + 30 - 6) - 4 * (1 - math.pi / 4)) * width
        expected -= 2 * math.pi * (diameter / 2) ** 2 * 6
        assert body["closed"] is True and abs(body["volume_mm3"] - expected) <= 0.01, body
        for key, bound in (("min", (0, -width / 2, -30)), ("max", (40, width / 2, 0))):
            assert all(abs(a - b) <= 0.0001 for a, b in zip(body["bbox"][key], bound, strict=True))
        centers = {(25, -(width / 2 - 15)), (25, width / 2 - 15)}
        topology = execute("model.faces", {"body": body["name"]}, target)
        bores = [face["cylinder"] for face in topology["faces"]
                 if face.get("cylinder") and abs(face["cylinder"]["radius"] - diameter / 2) <= 0.0001]
        assert {(round(c["origin"][0], 4), round(c["origin"][1], 4)) for c in bores} == centers, bores
        assert all(abs(c["axis"][0]) <= 0.0001 and abs(c["axis"][1]) <= 0.0001
                   and abs(abs(c["axis"][2]) - 1) <= 0.0001 for c in bores), bores
        void = [[x, y, z] for x, y in sorted(centers) for z in (0, -3, -6)]
        material = [[x + dx, y, -3] for x, y in sorted(centers)
                    for dx in (-(diameter / 2 + 1), diameter / 2 + 1)]
        classification = execute("inspect.classify_points",
                                 {"body": body["name"], "points": void + material}, target)
        assert classification["body"] == body["name"] and not classification.get("param_warnings")
        assert [row["class"] for row in classification["results"]] == (
            ["outside"] * len(void) + ["inside"] * len(material)), classification
        table = execute("parameters.list", {"filter": "user"}, target)
        parameters = {row["name"]: row for row in table["parameters"]}
        assert abs(parameters["width_mm"]["value"] - width) <= 0.0001
        assert abs(parameters["hole_diameter_mm"]["value"] - diameter) <= 0.0001
        assert all(row["error"] is None for row in parameters.values())
        return {"geometry": geometry, "bores": bores, "point_classes": classification,
                "points": void + material, "expected_volume_mm3": expected, "parameters": table}

    output = EVIDENCE / "bracket-desktop-delegated.json"
    try:
        try:
            result = measured_control_check("Actual catalog Bracket after drilling delegation",
                                            "bracket-delegated", token,
                                            [str(binary), "--run-model", str(port),
                                             str(token_file), str(path)],
                                            timeout=45, env=app_env, cwd=cwd)
        except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
            evidence["run_failure"] = type(error).__name__
            try:
                observe()
            except Exception as diagnostic:
                evidence["diagnostic_failure"] = type(diagnostic).__name__
            raise
        observed = json.loads(result.stdout)
        target, geometry = observe()
        assert observed["document_id"] == target and observed["measurement"] == geometry
        assert observed["design"]["backend"] == "solidcraft"
        assert evidence["stage_active"] and evidence["new_tab_unsaved"] and evidence["source_unchanged"]
        evidence["initial"] = verify(target, 60, 8)
        # Keep the query mismatch visible, but do not use viewport observations
        # as geometry evidence. I095 retains the independent exact parity test.
        body = geometry["bodies"][0]["name"]
        rays = [{"origin": [25, y, z], "dir": [0, 0, direction]}
                for y in (-15, 15) for z, direction in ((0.001, -1), (-6.001, 1))]
        try:
            evidence["ray_diagnostic"] = execute("view.pick",
                {"rays": rays, "bodies": [body], "clouds": False}, target)
        except ReferenceRefused:
            evidence["ray_diagnostic"] = {"refused": True}
        design = cwd / "bracket-delegated.sc"
        execute("file.save_as", {"path": str(design.resolve())}, target)
        assert design.is_file()
        execute("document.close", {"document_id": target, "then_activate": original})
        assert set(row["document_id"] for row in execute("document.list", {})["documents"]) == set(previous)
        execute("doc.open", {"path": str(design.resolve()), "new_tab": True})
        opened = execute("document.list", {})
        new = [row for row in opened["documents"] if row["document_id"] not in previous]
        assert len(new) == 1 and opened["active_document_id"] == new[0]["document_id"]
        target = new[0]["document_id"]
        assert Path(new[0]["path"]).resolve() == design.resolve()
        evidence["reopened"] = verify(target, 60, 8)
        for name, value, width, diameter in (
            ("width_mm", 70, 70, 8),
            ("hole_diameter_mm", 10, 70, 10),
        ):
            edit = execute("parameters.change", {"name": name, "expression": value}, target)
            assert edit["errors"] == [], edit
            evidence["edits"][name] = verify(target, width, diameter)
        verify_preserved_geometry(execute, previous)
        assert path.read_bytes() == saved
        evidence["passed"] = True
    finally:
        output.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    print("BRACKET_DELEGATED_EVIDENCE", json.dumps(evidence), flush=True)


def check_draft(port: int, token: str, binary: Path, token_file: Path,
                app_env: dict, cwd: Path, *, profile: bool = False) -> None:
    """Check selected-face Draft through the actual Standard executable."""
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    stem = "draft-profile" if profile else "draft-box"
    path = Path(__file__).resolve().parents[2] / "fixtures" / (stem.replace("-", "_") + ".py")
    saved = path.read_bytes()
    normalized = path.read_text(encoding="utf-8").encode("utf-8")
    blob = hashlib.sha1(f"blob {len(normalized)}\0".encode("ascii") + normalized).hexdigest()
    expected_blob = "1674895ae781570efec2cf6492890adff6268110" if profile else "e5687d63fd4062d30b7badfbcf5b17af5995cb78"
    assert blob == expected_blob, blob
    inventory = execute("document.list", {})
    original = inventory["active_document_id"]
    previous = geometry_baseline(execute, inventory, None)
    evidence = {"source_blob": blob, "passed": False}

    def verify(target, angle):
        geometry = execute("inspect.measure", {}, target)
        assert geometry["body_count"] == 1, geometry
        body = geometry["bodies"][0]
        factor = math.tan(math.radians(angle))
        if profile:
            # The authored trapezoid has area 54 mm²; a flank offset
            # normal to the inclined edge changes its width by sqrt(1.25).
            slope = math.sqrt(1.25) * factor
            volume = 12 * 54 - 12 * 12 * 6 * slope
            outer = max(6, 6 - 12 * slope)
            bounds = (("min", (12, -outer, 0)), ("max", (24, outer, 6)))
        else:
            volume = 20 * 6 * (12 - 20 * factor)
            outer = max(6, 6 - 20 * factor)
            bounds = (("min", (-10, -outer, -3)), ("max", (10, outer, 3)))
        assert body["closed"] is True and abs(body["volume_mm3"] - volume) <= .01, body
        for key, bound in bounds:
            assert all(abs(a - b) <= .0001 for a, b in zip(body["bbox"][key], bound, strict=True)), body
        # Probe both tapered faces at three interior stations. The probes
        # are separated from the predicted boundary by 0.25 mm.
        points = []
        classes = []
        stations = ((x, z) for x in (13, 18, 23) for z in (1, 3, 5)) if profile else (
            (x, 0) for x in (-8, 0, 8))
        for x, z in stations:
            half_width = (6 - .5 * z - (24 - x) * slope if profile
                          else 6 - (x + 10) * factor)
            for sign in (-1, 1):
                points.extend([[x, sign * (half_width - .25), z],
                               [x, sign * (half_width + .25), z]])
                classes.extend(["inside", "outside"])
        classification = execute("inspect.classify_points",
                                 {"body": body["name"], "points": points}, target)
        assert classification["body"] == body["name"] and not classification.get("param_warnings")
        assert [row["class"] for row in classification["results"]] == classes, classification
        table = execute("parameters.list", {"filter": "user"}, target)
        row = next(row for row in table["parameters"] if row["name"] == "draft_deg")
        assert row["error"] is None and row["unit"] == "deg"
        assert abs(row["value"] - angle) <= .0001, row
        return {"geometry": geometry, "expected_volume_mm3": volume,
                "points": points, "point_classes": classification, "angle": row}

    def reopen(target, name):
        design = cwd / name
        execute("file.save_as", {"path": str(design.resolve())}, target)
        assert design.is_file()
        execute("document.close", {"document_id": target, "then_activate": original})
        assert {row["document_id"] for row in execute("document.list", {})["documents"]} == set(previous)
        execute("doc.open", {"path": str(design.resolve()), "new_tab": True})
        opened = execute("document.list", {})
        new = [row for row in opened["documents"] if row["document_id"] not in previous]
        assert len(new) == 1 and opened["active_document_id"] == new[0]["document_id"]
        assert Path(new[0]["path"]).resolve() == design.resolve()
        return new[0]["document_id"]

    try:
        result = measured_control_check("Actual named-profile Draft" if profile else "Actual selected-face Draft", stem, token,
                                        [str(binary), "--run-model", str(port),
                                         str(token_file), str(path)],
                                        timeout=45, env=app_env, cwd=cwd)
        observed = json.loads(result.stdout)
        after = execute("document.list", {})
        new = [row for row in after["documents"] if row["document_id"] not in previous]
        assert len(new) == 1, new
        target = new[0]["document_id"]
        assert target == observed["document_id"] == after["active_document_id"]
        assert new[0]["path"] is None and observed["design"]["backend"] == "solidcraft"
        evidence["initial"] = verify(target, 5)
        evidence["measurement"] = observed["measurement"]
        assert evidence["measurement"] == evidence["initial"]["geometry"]
        evidence["new_tab_unsaved"] = True
        target = reopen(target, stem + "-positive.sc")
        evidence["reopened"] = verify(target, 5)
        edit = execute("parameters.change", {"name": "draft_deg", "expression": "-5 deg"}, target)
        assert edit["errors"] == [], edit
        evidence["edited"] = verify(target, -5)
        target = reopen(target, stem + "-negative.sc")
        evidence["edited_reopened"] = verify(target, -5)
        verify_preserved_geometry(execute, previous)
        assert path.read_bytes() == saved
        evidence.update(passed=True, previous_documents_preserved=True, source_unchanged=True)
    finally:
        (EVIDENCE / ("draft-profile-desktop.json" if profile else "draft-desktop.json")).write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    print("DRAFT_PROFILE_DESKTOP_EVIDENCE" if profile else "DRAFT_DESKTOP_EVIDENCE", json.dumps(evidence), flush=True)


def check_draft_repeat(port: int, token: str, binary: Path, token_file: Path,
                       app_env: dict, cwd: Path, *, cut: bool) -> None:
    """Verify one applied row through the actual executable, not the CBPF test backend."""
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    stem = "draft-cut-row-mirror" if cut else "draft-join-row"
    path = Path(__file__).resolve().parents[2] / "fixtures" / (stem.replace("-", "_") + ".py")
    saved = path.read_bytes()
    normalized = path.read_text(encoding="utf-8").encode("utf-8")
    blob = hashlib.sha1(f"blob {len(normalized)}\0".encode("ascii") + normalized).hexdigest()
    expected_blob = ("c941085b0e09fb0f3af60a6b22a5b773a181921a" if cut
                     else "8675168fa2dd287ab0ab58638335fc3c978f32e1")
    assert blob == expected_blob, blob
    inventory = execute("document.list", {})
    original = inventory["active_document_id"]
    previous = geometry_baseline(execute, inventory, None)
    evidence = {"source_blob": blob, "passed": False}
    design = cwd / (stem + ".sc")

    def verify(target, count):
        geometry = execute("inspect.measure", {}, target)
        assert geometry["body_count"] == 1 and len(geometry["bodies"]) == 1, geometry
        body = geometry["bodies"][0]
        factor = math.tan(math.radians(3))
        delta = 20 * (6 if cut else 5) * (8 - 20 * factor)
        volume = 44 * 60 * 12 + (-2 if cut else 1) * count * delta
        assert body["name"] == "Stock" and body["closed"] is True, body
        assert abs(body["volume_mm3"] - volume) <= .01, body
        for key, bound in (("min", (-22, -30, 0)), ("max", (22, 30, 12 if cut else 17))):
            assert all(abs(a - b) <= .0001 for a, b in zip(body["bbox"][key], bound, strict=True)), body
        # Probe both sides of each authored row member and both mirrored rows.
        # Also test the removed final member after changing the pattern count.
        points, classes = [], []
        half = 4 - 10 * factor
        z = 7 if cut else 14
        for x in ((12, -12) if cut else (12,)):
            for station in range(count):
                y = -15 + 15 * station
                for sign in (-1, 1):
                    points.extend([[x, y + sign * (half - .25), z],
                                   [x, y + sign * (half + .25), z]])
                    classes.extend(["outside", "inside"] if cut else ["inside", "outside"])
            if count == 2:
                points.append([x, 15, z])
                classes.append("inside" if cut else "outside")
        classified = execute("inspect.classify_points",
                             {"body": body["name"], "points": points}, target)
        assert classified["body"] == body["name"] and not classified.get("param_warnings")
        assert [row["class"] for row in classified["results"]] == classes, classified
        table = execute("parameters.list", {"filter": "user"}, target)
        rows = {row["name"]: row for row in table["parameters"]}
        assert rows["repeat_count"]["value"] == count and rows["repeat_count"]["error"] is None
        assert abs(rows["draft_deg"]["value"] - 3) <= .0001 and rows["draft_deg"]["error"] is None
        return {"geometry": geometry, "expected_volume_mm3": volume,
                "points": points, "point_classes": classified,
                "repeat_count": rows["repeat_count"], "angle": rows["draft_deg"]}

    try:
        result = measured_control_check("Actual drafted cut row mirror" if cut else "Actual drafted join row",
                                        stem, token, [str(binary), "--run-model", str(port),
                                                     str(token_file), str(path)],
                                        timeout=45, env=app_env, cwd=cwd)
        observed = json.loads(result.stdout)
        after = execute("document.list", {})
        new = [row for row in after["documents"] if row["document_id"] not in previous]
        assert len(new) == 1 and len(after["documents"]) == len(previous) + 1, new
        target = new[0]["document_id"]
        assert target == observed["document_id"] == after["active_document_id"]
        assert new[0]["path"] is None and observed["design"]["backend"] == "solidcraft"
        evidence["initial"] = verify(target, 3)
        evidence["measurement"] = observed["measurement"]
        assert evidence["measurement"] == evidence["initial"]["geometry"]
        evidence["new_tab_unsaved"] = True
        edit = execute("parameters.change", {"name": "repeat_count", "expression": 2}, target)
        assert edit["errors"] == [], edit
        evidence["edited"] = verify(target, 2)
        execute("file.save_as", {"path": str(design.resolve())}, target)
        assert design.is_file()
        execute("document.close", {"document_id": target, "then_activate": original})
        assert {row["document_id"] for row in execute("document.list", {})["documents"]} == set(previous)
        execute("doc.open", {"path": str(design.resolve()), "new_tab": True})
        opened = execute("document.list", {})
        new = [row for row in opened["documents"] if row["document_id"] not in previous]
        assert len(new) == 1 and opened["active_document_id"] == new[0]["document_id"]
        assert Path(new[0]["path"]).resolve() == design.resolve()
        evidence["edited_reopened"] = verify(new[0]["document_id"], 2)
        verify_preserved_geometry(execute, previous)
        assert path.read_bytes() == saved
        evidence.update(passed=True, previous_documents_preserved=True, source_unchanged=True)
    finally:
        (EVIDENCE / (stem + "-desktop.json")).write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")
    print("DRAFT_REPEAT_DESKTOP_EVIDENCE", stem, json.dumps(evidence), flush=True)


def check_mcp_connection(port, token, binary, app_env, cwd):
    """Actual Remote window and local HTTP client; independent SolidCraft observation."""
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    inventory = execute("document.list", {})
    previous = geometry_baseline(execute, inventory, None)
    revisions = {document: execute("document.revision", {}, document) for document in previous}
    before = read_revision(port, token)
    result = measured_control_check("Actual Remote local MCP connection", "mcp-connection-error", token,
                                    [str(binary), "--gui-mcp-smoke"], timeout=45,
                                    env=dict(app_env, LIBGL_ALWAYS_SOFTWARE="1"), cwd=cwd)
    observed = json.loads(result.stdout)
    assert observed["observation"] == {**before, "document_count": len(previous), "stable": True}
    assert observed["action_ids"] == [1,2,3,4]
    assert all(observed[key] is True for key in ("unauthorized_refused","ungranted_refused",
        "invalid_arguments_refused","missing_result_refused","reconnect_verified","listener_disabled",
        "source_unchanged","workbench_observation_verified"))
    assert execute("document.list", {}) == inventory and read_revision(port, token) == before
    for document, revision in revisions.items():
        assert execute("document.revision", {}, document) == revision
    verify_preserved_geometry(execute, previous)
    observed.update(previous_documents_preserved=True, independent_revision=before,
                    independent_observation_verified=True)
    (EVIDENCE / "mcp-connection-check.json").write_text(json.dumps(observed, indent=2)+"\n", encoding="utf-8")


def check_gui_model(port: int, token: str, binary: Path, token_file: Path,
                    cbpf_source: Path, original: str, before: dict,
                    app_env: dict, cwd: Path, parameter_model: bool = False) -> None:
    """Run an unsaved editor change through the actual window and CAD worker."""
    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    path = cbpf_source / "examples" / ("parameter_box" if parameter_model else "absolute_box") / "model.py"
    saved = path.read_bytes()
    assert (b"width_mm = 60" if parameter_model else b"Box(60,") in saved
    prefix = "gui-parameter" if parameter_model else "gui-model"
    inventory = execute("document.list", {})
    original_ids = {row["document_id"] for row in inventory["documents"]}
    previous = {document: execute("inspect.measure", {}, document) for document in original_ids}
    args = [str(binary), "--gui-model-smoke", str(path)]
    try:
        result = measured("Actual GUI parameter Apply" if parameter_model else "Actual GUI model command", args, capture_output=True, timeout=60,
                          env=dict(app_env, LIBGL_ALWAYS_SOFTWARE="1"), cwd=cwd)
    except subprocess.CalledProcessError as error:
        (EVIDENCE / f"{prefix}-out.txt").write_bytes(
            re.sub(re.escape(token.encode()), b"[redacted]", error.stdout or b"", flags=re.I))
        (EVIDENCE / f"{prefix}-error.txt").write_bytes(
            re.sub(re.escape(token.encode()), b"[redacted]", error.stderr or b"", flags=re.I))
        raise
    (EVIDENCE / f"{prefix}-out.txt").write_bytes(
        re.sub(re.escape(token.encode()), b"[redacted]", result.stdout, flags=re.I))
    (EVIDENCE / f"{prefix}-error.txt").write_bytes(
        re.sub(re.escape(token.encode()), b"[redacted]", result.stderr, flags=re.I))
    # Exactly one JSON object. Extra frames are a smoke protocol failure.
    observed = json.loads(result.stdout)
    assert observed["unsaved_source"] is True and path.read_bytes() == saved
    assert observed["source_tabs"] == 2 and observed["dirty_source_tabs"] == 2
    assert observed["background_source_preserved"] is True
    assert observed["workbench_output_verified"] is True and observed["communication_verified"] is True
    rows = observed["communication"]
    assert len(rows) <= 256 and all(set(row) == {"action_id","action","request_id","operation","status","duration_ms"} for row in rows)
    assert all(row["status"] == "Success" for row in rows)
    assert {row["operation"] for row in rows} >= {"solid.box", "file.new", "inspect.measure", "document.activate"}
    assert {row["action"] for row in rows} >= {"Connect", "Run"}
    assert all(row["action"] in {"Connect", "Check", "Run", "Apply", "Create box", "Disconnect"} for row in rows)
    target = observed["document_id"]
    assert target not in original_ids
    after = execute("document.list", {})
    assert after["active_document_id"] == target and after["start_page"] is False
    new_ids = {target}
    if parameter_model:
        assert len({row["action_id"] for row in rows if row["action"] == "Run"}) == 2
        assert len({row["action_id"] for row in rows if row["action"] == "Apply"}) == 2
        assert any(row["action"] == "Apply" and row["operation"] == "parameters.change" for row in rows)
        assert any(row["operation"] == "parameters.add" for row in rows)
        documents = observed["parameter_documents"]
        assert len(documents) == 3
        assert observed["run_history_verified"] is True
        assert observed["run_history_documents"] == documents
        rerun = observed["rerun_document"]
        assert observed["rerun_history_verified"] is True and rerun["document_id"] == target
        all_documents = [*documents, rerun]
        new_ids = {doc["document_id"] for doc in all_documents}
        assert len(new_ids) == 4 and not new_ids & original_ids
        expected = [(80,3,74,56980), (90,4,82,70520), (90,5,80,68000), (80,3,74,56980)]
        for index, (doc, (width, wall, inner, volume)) in enumerate(zip(all_documents, expected, strict=True)):
            identifier = doc["document_id"]
            independent = execute("inspect.measure", {}, identifier)
            assert independent == doc["measurement"] and independent["body_count"] == 1
            body = independent["bodies"][0]
            assert body["closed"] is True and abs(body["volume_mm3"] - volume) <= .001
            low, high = [-inner/2,-(width-wall)/2,-5], [inner/2,(width-wall)/2,5]
            assert all(abs(a-b)<=.001 for a,b in zip(body["bbox"]["min"],low,strict=True))
            assert all(abs(a-b)<=.001 for a,b in zip(body["bbox"]["max"],high,strict=True))
            revision_before = execute("document.revision", {}, identifier)
            table = execute("parameters.list", {"filter":"all"}, identifier)
            revision = execute("document.revision", {}, identifier)
            assert revision_before == revision
            assert doc["parameter_observation"] == {**revision,"table":table}
            assert {r["name"]:r["value"] for r in table["parameters"] if r["source"] == "user"} == {
                "width_mm":width,"wall_mm":wall,"inner_mm":inner,"height_mm":10,"scale_ratio":2}
            assert table["cycles"] == [] and all(r["error"] is None for r in table["parameters"])
            assert next(r["expression"] for r in table["parameters"] if r["name"]=="inner_mm") == "(width_mm - (2 * wall_mm))"
            assert next(row for row in after["documents"] if row["document_id"] == identifier)["path"] is None
            if index in (1, 2):
                applied = doc["applied_parameters"]
                assert applied["source_document"] == documents[index-1]["document_id"]
                assert applied["source_revision"] == documents[index-1]["parameter_observation"]["revision"]
                assert applied["changes"] == ({"width_mm":90,"wall_mm":4} if index==1 else {"wall_mm":5})
                assert applied["native_batch"] == {"width_mm":width,"wall_mm":wall}
            else:
                assert doc["applied_parameters"] is None
            doc["independent_measurement"] = independent
        mcp_observations = observed["mcp_observations"]
        assert len(mcp_observations) == 2
        for observation, doc, action in zip(mcp_observations, (documents[-1],rerun), ("Apply","Run"), strict=True):
            assert all(observation[key] is True for key in ("ungranted_refused","no_cad_traffic",
                "source_unchanged","workbench_observation_verified","listener_disabled"))
            assert observation["parameters"] == doc["parameter_observation"]
            result = observation["run_result"]
            assert result["document_id"] == doc["document_id"] and result["measurement"] == doc["independent_measurement"]
            assert result["parameters_available"] is True and result["native_calls"] == 6 and result["duration_ms"] >= 0
            trace = observation["communication"]
            exchanges = trace["exchanges"]
            assert trace["omitted"] == 0 and exchanges and exchanges == rows[:len(exchanges)]
            assert exchanges[-1]["action"] == action
        assert mcp_observations[-1]["communication"]["exchanges"] == rows
        observed["mcp_observations_verified"] = True
        observed["parameter_apply_verified"] = True
        observed["rerun_verified"] = True
    assert {row["document_id"] for row in after["documents"]} == original_ids | new_ids
    row = next(row for row in after["documents"] if row["document_id"] == target)
    assert row["path"] is None and row["active"] is True
    geometry = execute("inspect.measure", {}, target)
    assert geometry == observed["measurement"] and geometry["body_count"] == 1
    body = geometry["bodies"][0]
    assert body["closed"] is True and abs(body["volume_mm3"] - (56980 if parameter_model else 18000)) <= 0.001
    for actual, expected in zip(body["bbox"]["min"], [-37, -38.5, -5] if parameter_model else [-22.5, -20, 20], strict=True):
        assert abs(actual - expected) <= 0.001
    for actual, expected in zip(body["bbox"]["max"], [37, 38.5, 5] if parameter_model else [22.5, 20, 30], strict=True):
        assert abs(actual - expected) <= 0.001
    assert observed["design"]["bodies"] == [body["name"]]
    assert observed["native_calls"] == (6 if parameter_model else 1)
    if parameter_model:
        table = execute("parameters.list", {"filter":"all"}, target)
        revision = execute("document.revision", {}, target)
        assert observed["parameter_observation"] == {**revision, "table":table}
        assert observed["parameter_draft_verified"] and observed["parameter_rows_rendered"] == 5
        assert observed["parameter_themes_rendered"] == 3
        assert {r["name"]:r["value"] for r in table["parameters"] if r["source"] == "user"} == {
            "width_mm":80,"wall_mm":3,"inner_mm":74,"height_mm":10,"scale_ratio":2}
        observed["parameter_observation_verified"] = True
    for document, preserved in previous.items():
        assert execute("inspect.measure", {}, document) == preserved
    execute("document.activate", {"document_id": original})
    assert read_revision(port, token) == before
    execute("document.activate", {"document_id": target})
    assert execute("document.list", {})["active_document_id"] == target
    observed.update(independent_measurement=geometry, source_file_unchanged=True,
                    previous_documents_preserved=True, new_tab_active=True)
    (EVIDENCE / f"{prefix}-check.json").write_text(json.dumps(observed, indent=2) + "\n", encoding="utf-8")
    print("I017_GUI_MODEL_EVIDENCE", json.dumps(observed), flush=True)


def expected_box_feedback(geometry: dict, table: dict, diagnostic: str) -> dict:
    """Independent expected public fields for the fixed 1 x 2 x 3 mm fixture."""
    bodies = [{key: body[key] for key in ("name", "closed", "volume_mm3", "bbox")}
              for body in geometry["bodies"]]
    parameters = []
    for row in table["parameters"]:
        # This fixed fixture has only finite integral numeric dimensions.
        assert row["error"] is None
        value = row.get("display_value")
        assert isinstance(value, (int, float)) and int(value) == value
        assert not isinstance(row.get("text"), str)
        parameters.append({"name": row["name"], "expression": row["expression"],
                           "value": str(int(value)), "unit": row["unit"]})
    return {"question": "Explain the measured model", "run_result": {
        "kind": "Run", "outcome": "succeeded", "geometry": {
            "available": True, "body_count": geometry["body_count"], "bodies": bodies},
        "parameters": {"available": True, "rows": parameters}, "diagnostic": diagnostic}}


def check_assistant_blocked(port: int, token: str, binary: Path, original: str,
                            before: dict, app_env: dict, cwd: Path) -> None:
    """Prove the delivered app cannot launch a peer or change existing CAD."""
    from .gui import prepare_assistant_fixture, verify_blocked_assistant

    def execute(command, params, document=None):
        request = {"command": command, "params": params}
        if document is not None:
            request["document"] = document
        return reference_call(port, token, "engine.execute", request)

    inventory = execute("document.list", {})
    previous = {row["document_id"]: execute("inspect.measure", {}, row["document_id"])
                for row in inventory["documents"]}
    with tempfile.TemporaryDirectory(prefix="cbpf-assistant-blocked-", dir=cwd) as directory:
        root = Path(directory)
        saved = prepare_assistant_fixture(root)
        args = [str(binary), "--gui-assistant-model-smoke", sys.executable, str(root)]
        result = measured_control_check("Assistant blocked with live CAD", "assistant-blocked", token, args,
                                        timeout=100, env=dict(app_env, LIBGL_ALWAYS_SOFTWARE="1"), cwd=cwd)
        observed = json.loads(result.stdout)
        verify_blocked_assistant(root, saved, observed)
    after = execute("document.list", {})
    assert after == inventory
    for document, geometry in previous.items():
        assert execute("inspect.measure", {}, document) == geometry
    active = inventory["active_document_id"]
    execute("document.activate", {"document_id": original})
    assert read_revision(port, token) == before
    execute("document.activate", {"document_id": active})
    assert execute("document.list", {}) == inventory
    observed.update(previous_documents_preserved=True, exact_inventory_verified=True,
                    original_revision_preserved=True)
    (EVIDENCE / "assistant-blocked-cad.json").write_text(json.dumps(observed, indent=2) + "\n", encoding="utf-8")
    print("I051_ASSISTANT_BLOCKED_EVIDENCE", json.dumps(observed), flush=True)


def check_wasm_models(cbpf_source: Path, port: int, token: str, token_file: Path,
                      original: str, before: dict, original_geometry: dict) -> None:
    """Independent SolidCraft observations for the engine-only test."""
    wasm = real_cad_fixture(cbpf_source, port, token_file)
    for model in (*wasm["models"].values(), *wasm["generic"]["models"].values(),
                  *wasm["document_local"].values()):
        actual = reference_call(port, token, "engine.execute", {
            "command": "inspect.measure", "params": {}, "document": model["document_id"]})
        if actual != model["measurement"]:
            raise AssertionError("Independent WASM CAD measurement mismatch")
    models = wasm["generic"]["models"]
    parameters = reference_call(port, token, "engine.execute", {
        "command": "parameters.list", "params": {"filter": "user"},
        "document": models["parameter_box"]["document_id"]})
    assert parameters == models["parameter_box"]["parameter_table"]
    sketches = reference_call(port, token, "engine.execute", {
        "command": "document.inspect", "params": {},
        "document": models["sketch_plate"]["document_id"]})["sketches"]
    assert sketches == models["sketch_plate"]["sketches"]
    assert read_revision(port, token) == before
    assert reference_call(port, token, "engine.execute", {
        "command": "inspect.measure", "params": {}, "document": original}) == original_geometry
    wasm["independent_reference_verified"] = True
    wasm["generic"]["independent_reference_verified"] = True
    for model in wasm["document_local"].values():
        for key, command in (("configuration", "config.table"),
                             ("sheet_rules", "sheet.rules"), ("materials", "material.list")):
            state = reference_call(port, token, "engine.execute", {
                "command": command, "params": {}, "document": model["document_id"]})
            assert state == model["state"][key]
    wasm["document_local_reference_verified"] = True
    cancelled = wasm["generic"]["cancellation"]
    for prefix in ("partial", "recovery"):
        actual = reference_call(port, token, "engine.execute", {
            "command": "inspect.measure", "params": {},
            "document": cancelled[f"{prefix}_document_id"]})
        assert actual == cancelled[f"{prefix}_measurement"]
    cancelled["independent_reference_verified"] = True
    (EVIDENCE / "wasm-real-cad.json").write_text(
        json.dumps(wasm, indent=2) + "\n", encoding="utf-8")


def fixture(desktop: Path, binary: Path | None, cbpf_source: Path, gui_binary: Path | None = None,
            *, wasm_cad: bool = False) -> None:
    with tempfile.TemporaryDirectory(prefix="cbpf-control-") as directory:
        root = Path(directory)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        control_dir = (root / "data/SolidCraft/control" if os.name == "nt" else root / "control")
        control_dir.mkdir(parents=True)
        token_file = control_dir / f"{port}.token"
        env = dict(os.environ, SOLIDCRAFT_CONTROL_DIR=str(control_dir),
                   XDG_CONFIG_HOME=str(root / "config"), XDG_DATA_HOME=str(root / "data"),
                   XDG_CACHE_HOME=str(root / "cache"), WINIT_UNIX_BACKEND="x11")
        env.pop("SOLIDCRAFT_CONTROL_TOKEN", None)
        if os.name == "nt":
            env.pop("SOLIDCRAFT_CONTROL_DIR", None)
            env["APPDATA"] = str(root / "config")
            env["LOCALAPPDATA"] = str(root / "data")
        started = time.monotonic()
        try:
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
                    # Seed once, before the worker check. Verify the same existing
                    # body across both the read-only connection and the new box.
                    original = before["document_id"]
                    reference_call(port, token, "engine.execute", {
                        "command": "solid.box", "params": {"length": 5, "width": 6, "height": 7},
                        "document": original})
                    before = read_revision(port, token)
                    original_geometry = reference_call(port, token, "engine.execute", {
                        "command": "inspect.measure", "params": {}, "document": original})
                    assert original_geometry["body_count"] == 1
                    assert abs(original_geometry["bodies"][0]["volume_mm3"] - 210) <= 0.001
                    if wasm_cad:
                        if binary is not None or gui_binary is not None:
                            raise ValueError("WASM engine test must not use a Remote executable")
                        check_wasm_models(cbpf_source, port, token, token_file, original, before, original_geometry)
                        check_scope(port, token, root / "scope")
                        return
                    if binary is None:
                        raise ValueError("Standard product test requires its executable")
                    result = measured_control_check("Direct control check", "direct-control-error", token,
                                      [str(binary), "--solidcraft-check", str(port), str(token_file)],
                                      timeout=15)
                    observed = json.loads(result.stdout)
                    after = read_revision(port, token)
                    after_geometry = reference_call(port, token, "engine.execute", {
                        "command": "inspect.measure", "params": {}, "document": original})
                    if (observed["revision"] != before or before != after
                            or after_geometry != original_geometry):
                        raise AssertionError("Original geometry or revision changed during worker check")
                    inventory = observed["documents"]
                    if inventory["active_document_id"] != before["document_id"] or not any(
                        row["document_id"] == before["document_id"] for row in inventory["documents"]
                    ):
                        raise AssertionError("Active document missing from inventory")
                    discovered = measured_control_check("Automatic local session discovery", "discovery-error", token,
                                          [str(binary), "--solidcraft-discover-check"],
                                          timeout=15, env=env)
                    automatic = json.loads(discovered.stdout)
                    assert automatic["revision"] == before
                    assert automatic["documents"] == inventory
                    assert read_revision(port, token) == before
                    assert reference_call(port, token, "engine.execute", {
                        "command": "inspect.measure", "params": {}, "document": original
                    }) == original_geometry
                    observed["automatic_discovery_verified"] = True
                    print("I022A_DISCOVERY_EVIDENCE", json.dumps({
                        "automatic": True, "document_preserved": True,
                        "standard_windows_path": os.name == "nt"
                    }), flush=True)
                    # Wrong token must be refused by the actual desktop.
                    wrong = root / "wrong.token"
                    wrong.write_text(("0" if token[0] != "0" else "1") + token[1:], encoding="utf-8")
                    denied = subprocess.run([str(binary), "--solidcraft-check", str(port), str(wrong)],
                                            capture_output=True, timeout=15)
                    if denied.returncode == 0 or b"authentication refused" not in denied.stderr:
                        raise AssertionError("Wrong token was not refused")
                    if token.encode() in denied.stderr or wrong.read_bytes() in denied.stderr:
                        raise AssertionError("Token leaked in diagnostic")
                    # Keep the successful connection evidence even if the later box check fails.
                    observed["independent_revision_before"] = before
                    observed["independent_revision_after"] = after
                    observed["wrong_token_refused"] = True
                    observed["independent_geometry_before"] = original_geometry
                    observed["independent_geometry_after"] = after_geometry
                    observed["original_geometry_preserved"] = True
                    observed["closed_desktop_refused"] = None
                    observed["box_check_completed"] = False
                    (EVIDENCE / "control-check.json").write_text(
                        json.dumps(observed, indent=2) + "\n", encoding="utf-8")
                    check_box(port, token, binary, token_file, original, before, original_geometry)
                    observed["box_check_completed"] = True
                    app_env = isolated_environment(env, binary.parent)
                    check_model(port, token, binary, token_file, cbpf_source, original, before,
                                original_geometry, app_env, root)
                    observed["model_check_completed"] = True
                    check_bracket(port, token, binary, token_file, app_env, root)
                    check_draft(port, token, binary, token_file, app_env, root)
                    check_draft(port, token, binary, token_file, app_env, root, profile=True)
                    check_draft_repeat(port, token, binary, token_file, app_env, root, cut=False)
                    check_draft_repeat(port, token, binary, token_file, app_env, root, cut=True)
                    check_primitives(port, token, binary, token_file, cbpf_source, original, before, app_env, root)
                    observed["primitives_check_completed"] = True
                    check_representative_models(port, token, binary, token_file, cbpf_source, original, before, app_env, root)
                    if gui_binary is not None:
                        check_mcp_connection(port, token, gui_binary, app_env, root)
                        check_gui_model(port, token, gui_binary, token_file, cbpf_source,
                                        original, before, app_env, root)
                        observed["gui_model_check_completed"] = True
                        check_gui_model(port, token, gui_binary, token_file, cbpf_source,
                                        original, before, app_env, root, parameter_model=True)
                        check_assistant_blocked(port, token, gui_binary, original, before, app_env, root)
                    check_scope(port, token, root / "scope")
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
        except Exception:
            retain_desktop_failure(root / "desktop.log")
            raise


def control_settings(solidcraft: dict) -> dict:
    return {**solidcraft, "linux": {**solidcraft["linux"], "packages": [
        "libgtk-3-0t64", "libdbus-1-3", "xvfb", "xauth", "libxkbcommon-x11-0", "mesa-vulkan-drivers",
    ]}}


def control(settings: dict, binary: Path, ci: bool, cbpf_source: Path,
            gui_binary: Path | None = None, *, rustpython_revision: str) -> None:
    """Verify the exact application by itself, not a package with a runtime."""
    with tempfile.TemporaryDirectory(prefix="cbpf-single-exe-") as directory:
        root = Path(directory)
        destination = root / "relocated Remote application"
        destination.mkdir()
        relocated = destination / binary.name
        shutil.copy2(binary, relocated)
        digest = hashlib.sha256(binary.read_bytes()).hexdigest()
        assert hashlib.sha256(relocated.read_bytes()).hexdigest() == digest
        assert list(destination.iterdir()) == [relocated]
        relocated_gui = None
        if gui_binary is not None:
            gui_dir = root / "GUI verification only"
            gui_dir.mkdir()
            relocated_gui = gui_dir / binary.name
            shutil.copy2(relocated, relocated_gui)
            assert hashlib.sha256(relocated_gui.read_bytes()).hexdigest() == digest
            # The software renderer belongs to the CI environment only.
            if os.name == "nt":
                driver = gui_binary.parent / "opengl32.dll"
                if driver.is_file():
                    shutil.copy2(driver, gui_dir / driver.name)
        _control_desktop(settings, relocated, ci, cbpf_source, relocated_gui)
        assert list(destination.iterdir()) == [relocated]
        assert hashlib.sha256(relocated.read_bytes()).hexdigest() == digest
        if relocated_gui is not None:
            assert hashlib.sha256(relocated_gui.read_bytes()).hexdigest() == digest
        manifest = {"schema": 1, "engine": "RustPython", "single_executable": True,
                    "remote_checkout": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
                    "cbpf_revision": subprocess.check_output(["git", "-C", str(cbpf_source), "rev-parse", "HEAD"], text=True).strip(),
                    "rustpython_revision": rustpython_revision,
                    "file": relocated.name, "sha256": digest,
                    "size_bytes": relocated.stat().st_size,
                    "relocated_real_cad_verified": True,
                    "relocated_gui_verified": relocated_gui is not None,
                    "gui_executable_sha256": digest if relocated_gui is not None else None,
                    "solidcraft_asset": settings["windows" if os.name == "nt" else "linux"]["name"] if ci else "local installation",
                    "solidcraft_archive_sha256": settings["windows" if os.name == "nt" else "linux"]["sha256"] if ci else None}
        (EVIDENCE / "portable-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        # No preview publication in this candidate until the formal executable
        # report and both platform results are available.


def wasm_control(settings: dict, ci: bool, cbpf_source: Path) -> None:
    """Build and test the isolated engine against SolidCraft without Remote."""
    if not prepare_real_cad_fixture(cbpf_source):
        raise ValueError("WASM command probe evidence missing")
    _control_desktop(settings, None, ci, cbpf_source, wasm_cad=True)


def _control_desktop(settings: dict, binary: Path | None, ci: bool, cbpf_source: Path,
                     gui_binary: Path | None = None, *, wasm_cad: bool = False) -> None:
    if not ci:
        desktop = os.environ.get("SOLIDCRAFT_DESKTOP")
        if not desktop:
            raise ValueError("Set SOLIDCRAFT_DESKTOP to the installed desktop executable")
        fixture(Path(desktop).resolve(), binary, cbpf_source, gui_binary, wasm_cad=wasm_cad)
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
            install_packages(settings["linux"]["packages"])
        name = "solidcraft.exe" if os.name == "nt" else "solidcraft"
        matches = [path for path in destination.rglob(name) if path.is_file()]
        if len(matches) != 1:
            raise ValueError(f"Expected one desktop executable: {matches}")
        desktop = matches[0]
        if os.name != "nt":
            desktop.chmod(0o755)
        record("SolidCraft package setup", time.monotonic() - started)
        if os.name == "nt":
            fixture(desktop, binary, cbpf_source, gui_binary, wasm_cad=wasm_cad)
        else:
            measured("SolidCraft desktop fixture",
                     ["xvfb-run", "-a", sys.executable, "-m", "cbpf_remote_verification.control",
                      str(desktop), str(binary) if binary is not None else "", str(cbpf_source),
                      str(gui_binary) if gui_binary is not None else "",
                      "wasm" if wasm_cad else ""], timeout=300 if wasm_cad else 240)


if __name__ == "__main__":
    fixture(Path(sys.argv[1]), Path(sys.argv[2]) if sys.argv[2] else None, Path(sys.argv[3]),
            Path(sys.argv[4]) if len(sys.argv) > 4 and sys.argv[4] else None,
            wasm_cad=len(sys.argv) > 5 and sys.argv[5] == "wasm")
