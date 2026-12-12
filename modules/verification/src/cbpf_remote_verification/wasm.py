"""Compile and run the actual no-import CBPF guest, independent of the GUI."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from cbpf_remote_build.build import EVIDENCE, cargo_command, measured, target_directory

TARGET = "wasm32-unknown-unknown"


def validation(source: Path, revision: str) -> None:
    if subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip() != revision:
        raise ValueError("Wrong pinned CBPF source")
    if subprocess.check_output(["git", "-C", str(source), "status", "--porcelain"], text=True).strip():
        raise ValueError("Modified pinned CBPF source")
    for name in ("wasm-identity.json", "wasm-validation.json", "wasm-epoch.json", "wasm-cancellation.json"):
        (EVIDENCE / name).unlink(missing_ok=True)
    measured("WASM target setup", ["rustup", "target", "add", TARGET])
    env = dict(os.environ,
               CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='--cfg=getrandom_backend="unsupported" -Clink-arg=--max-memory=268435456 -Clink-arg=-zstack-size=16777216')
    cargo_command("Actual CBPF WASM guest build", ["cargo", "build", "--locked", "-p",
                  "cbpf-remote-model-guest", "--target", TARGET, "--profile", "guest"], "wasm-guest", env=env)
    guest = (target_directory() / TARGET / "guest/cbpf_remote_model_guest.wasm").resolve()
    with guest.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    identity = {"target": TARGET, "cbpf_revision": revision, "bytes": guest.stat().st_size,
                "sha256": digest, "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()}
    (EVIDENCE / "wasm-identity.json").write_text(json.dumps(identity, indent=2)+"\n", encoding="utf-8")
    env.update(CBPF_WASM_GUEST=str(guest), CBPF_TEST_SOURCE=str(source),
               CBPF_TEST_PYTHON=sys.executable, CBPF_TEST_EVIDENCE=str(EVIDENCE.resolve()),
               CBPF_WASM_TEST_SECRET="synthetic-host-only-environment-marker")
    cargo_command("Wasmtime CBPF validation tests", ["cargo", "test", "--locked", "-p",
                  "cbpf-remote-model-execution", "--features", "wasm-execution-probe",
                  "--lib", "--test", "wasm_validation", "--", "--include-ignored", "--nocapture"],
                  "wasm-validation", env=env)
    evidence = json.loads((EVIDENCE / "wasm-validation.json").read_text(encoding="utf-8"))
    check_named_input(evidence, execution=False)
    if evidence.get("imports") != 0 or evidence.get("guest_bytes") != identity["bytes"]:
        raise ValueError("Missing or mismatched WASM validation evidence")
    if evidence.get("model_validation_feedback") != {"valid": True, "invalid": True, "unavailable": True, "cad_executed": False}:
        raise ValueError("Missing actual model validation feedback evidence")
    epoch = json.loads((EVIDENCE / "wasm-epoch.json").read_text(encoding="utf-8"))
    if epoch.get("resource") != "Interrupt" or epoch.get("progress") != 2:
        raise ValueError("Missing independent WASM epoch interruption evidence")
    check_cancellation_evidence(json.loads((EVIDENCE / "wasm-cancellation.json").read_text(encoding="utf-8")))
    execution_probe(source, revision, env)


def check_cancellation_evidence(evidence: dict) -> None:
    if (evidence.get("resource") != "Interrupt" or evidence.get("progress") != 2
            or not all(type(evidence.get(key)) in (int, float)
                       for key in ("cancel_after_ms", "elapsed_ms", "recovery_ms"))
            or not 0 < evidence["cancel_after_ms"] <= evidence["elapsed_ms"] < 15000
            or not 0 < evidence["recovery_ms"] < 15000):
        raise ValueError("Missing or invalid WASM cancellation evidence")


def check_shared_guest_validation(evidence: dict) -> None:
    row = evidence.get("shared_guest_validation", {})
    if (not isinstance(row, dict)
            or any(row.get(key) is not True for key in ("expected_ir", "valid", "invalid",
                "caught_callback_refused", "recovery"))
            or row.get("cad_executed") is not False
            or type(row.get("valid_ms")) not in (int, float)
            or not 0 < row["valid_ms"] < 15000):
        raise ValueError("Missing or invalid shared guest validation evidence")


def check_named_input(evidence: dict, *, execution: bool) -> None:
    expected = {"exact_filename": True, "diagnostic": True, "fresh_default": True,
                "invalid_filename_refused": True}
    if execution:
        expected["same_geometry_result"] = True
    row = evidence.get("named_input")
    if not isinstance(row, dict) or set(row) != set(expected) or any(row[key] is not True for key in expected):
        raise ValueError("Missing or invalid named input evidence")


def check_model_output(evidence: dict) -> None:
    cases = evidence.get("model_output", {})
    expected = {"ordered": (14, 18, False), "exact": (4096, 16384, False),
                "overflow": (4115, 8211, True), "fresh": (0, 0, False)}
    if not isinstance(cases, dict) or set(cases) != set(expected):
        raise ValueError("Missing or invalid model output evidence")
    for name, (characters, size, truncated) in expected.items():
        row = cases[name]
        if (not isinstance(row, dict) or row.get("exact") is not True
                or type(row.get("characters")) is not int or row["characters"] != characters
                or type(row.get("bytes")) is not int or row["bytes"] != size
                or row.get("truncated") is not truncated):
            raise ValueError("Missing or invalid model output evidence")


def check_embedded_guest(evidence: dict, size: int) -> None:
    row = evidence.get("embedded_guest", {})
    if (not isinstance(row, dict) or row.get("exact_bytes") is not True
            or row.get("validated_and_ran") is not True or type(row.get("bytes")) is not int
            or row["bytes"] != size):
        raise ValueError("Missing or invalid embedded guest evidence")


def execution_probe(source: Path, revision: str, env: dict) -> None:
    """Build the same guest with one explicit test-only command capability."""
    for name in ("wasm-execution-identity.json", "wasm-execution-probe.json"):
        (EVIDENCE / name).unlink(missing_ok=True)
    # This runs after zero-import qualification. Keep its identity separate.
    cargo_command("Actual CBPF WASM execution probe build", ["cargo", "build", "--locked", "-p",
                  "cbpf-remote-model-guest", "--features", "execution-test", "--target",
                  TARGET, "--profile", "guest"], "wasm-execution-guest", env=env)
    guest = (target_directory() / TARGET / "guest/cbpf_remote_model_guest.wasm").resolve()
    with guest.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    identity = {"target": TARGET, "cbpf_revision": revision, "bytes": guest.stat().st_size,
                "sha256": digest, "features": ["execution-test"],
                "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()}
    (EVIDENCE / "wasm-execution-identity.json").write_text(json.dumps(identity, indent=2)+"\n", encoding="utf-8")
    env = dict(env, CBPF_WASM_EXECUTION_GUEST=str(guest), CBPF_EMBEDDED_WASM_GUEST=str(guest))
    cargo_command("Wasmtime CBPF command probe", ["cargo", "test", "--locked", "-p",
                  "cbpf-remote-model-execution", "--features", "wasm-execution-probe,embedded-wasm",
                  "--test", "wasm_execution_probe", "--", "--include-ignored", "--nocapture"],
                  "wasm-execution-probe", env=env)
    evidence = json.loads((EVIDENCE / "wasm-execution-probe.json").read_text(encoding="utf-8"))
    if (evidence.get("imports") != ["remote.command"] or evidence.get("synthetic") is not True
            or evidence.get("guest_bytes") != identity["bytes"]):
        raise ValueError("Missing or mismatched WASM command probe evidence")
    if any(evidence.get(key) is not True for key in ("pre_cancelled_no_callback", "callback_cancelled", "cancel_recovery")):
        raise ValueError("Missing callback cancellation evidence")
    check_shared_guest_validation(evidence)
    check_model_output(evidence)
    check_named_input(evidence, execution=True)
    check_embedded_guest(evidence, identity["bytes"])
    generic = evidence.get("generic_models", {})
    for name, count in (("independent_bodies", 2), ("parameter_box", 6)):
        row = generic.get(name, {})
        if (row.get("attempts") != count or row.get("accepted") != count
                or len(row.get("observed", [])) != count
                or not row.get("request_bytes") or not row.get("reply_bytes")):
            raise ValueError(f"Missing generic execution evidence: {name}")


REAL_CAD_TEST = "actual_wasm_cad_fixture"
REAL_CAD_COMMAND = ["cargo", "test", "--locked", "-p", "cbpf-remote-model-execution",
                    "--features", "wasm-cad-fixture", "--test", "wasm_cad"]


def verified_execution_guest(source: Path) -> Path:
    identity = json.loads((EVIDENCE / "wasm-execution-identity.json").read_text(encoding="utf-8"))
    evidence = json.loads((EVIDENCE / "wasm-execution-probe.json").read_text(encoding="utf-8"))
    guest = (target_directory() / TARGET / "guest/cbpf_remote_model_guest.wasm").resolve()
    revision = subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip()
    with guest.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if (identity.get("sha256") != digest or identity.get("cbpf_revision") != revision
            or identity.get("features") != ["execution-test"] or identity.get("bytes") != guest.stat().st_size
            or evidence.get("imports") != ["remote.command"] or evidence.get("synthetic") is not True
            or evidence.get("guest_bytes") != identity["bytes"]):
        raise ValueError("Current execution guest identity or probe evidence mismatch")
    check_shared_guest_validation(evidence)
    check_model_output(evidence)
    check_named_input(evidence, execution=True)
    check_embedded_guest(evidence, identity["bytes"])
    return guest


def prepare_real_cad_fixture(source: Path) -> bool:
    (EVIDENCE / "wasm-real-cad.json").unlink(missing_ok=True)
    if not (EVIDENCE / "wasm-execution-probe.json").is_file():
        # The independent source task may have failed; retain native CAD checks.
        print("WASM real CAD fixture blocked: current execution probe evidence absent", flush=True)
        (EVIDENCE / "wasm-real-cad.json").write_text(json.dumps({
            "status": "blocked", "reason": "execution probe evidence absent"}) + "\n", encoding="utf-8")
        return False
    verified_execution_guest(source)
    cargo_command("WASM live CAD fixture build", [*REAL_CAD_COMMAND, "--no-run"], "wasm-real-cad-build")
    return True


def check_document_local_evidence(models: dict) -> None:
    expected = {
        "configured_body": (6400, {"config.configure", "config.table", "config.row", "config.activate"}),
        "sheet_blank": (6400, {"sheet.rules", "sheet.manage_rules", "sheet.flange"}),
        "presentation": (1000, {"material.list", "material.create", "material.assign", "appearance.assign"}),
    }
    if set(models) != set(expected):
        raise ValueError("Missing document-local CAD evidence")
    for name, (volume, commands) in expected.items():
        row = models[name]
        geometry = row.get("measurement", {})
        bodies = geometry.get("bodies", [])
        if (not row.get("document_id")
                or not commands <= {request.get("command") for request in row.get("requests", [])}
                or geometry.get("body_count") != 1 or len(bodies) != 1
                or bodies[0].get("closed") is not True
                or type(bodies[0].get("volume_mm3")) not in (float, int)
                or not abs(bodies[0]["volume_mm3"] - volume) <= 0.001
                or any(row.get(key) is not True for key in ("source_file_unchanged",
                    "active_document_preserved", "previous_revisions_and_geometry_preserved",
                    "original_local_state_preserved", "unsaved_stage"))):
            raise ValueError(f"Incomplete document-local CAD evidence: {name}")


def check_cad_cancellation(evidence: dict) -> None:
    partial = evidence.get("partial_measurement", {})
    recovery = evidence.get("recovery_measurement", {})
    def volumes(measurement):
        bodies = measurement.get("bodies", [])
        if (measurement.get("body_count") != len(bodies)
                or any(body.get("closed") is not True
                       or type(body.get("volume_mm3")) not in (int, float) for body in bodies)):
            return None
        return sorted(round(body["volume_mm3"], 3) for body in bodies)
    if (evidence.get("resource") != "Cancelled" or evidence.get("native_writes") != 1
            or evidence.get("accepted") != 0 or evidence.get("recovery_accepted") != 2
            or not evidence.get("partial_document_id") or not evidence.get("recovery_document_id")
            or evidence["partial_document_id"] == evidence["recovery_document_id"]
            or volumes(partial) != [24000.0] or volumes(recovery) != [3000.0, 24000.0]
            or any(evidence.get(key) is not True for key in ("pre_cancelled_no_stage",
                "original_and_partial_preserved", "active_document_preserved",
                "unsaved_stage", "source_file_unchanged"))
            or evidence.get("native_rollback_claimed") is not False
            or evidence.get("in_flight_native_cancel_qualified") is not False):
        raise ValueError("Missing or invalid real CAD cancellation evidence")


def real_cad_fixture(source: Path, port: int, token_file: Path) -> dict:
    guest = verified_execution_guest(source)
    identity = json.loads((EVIDENCE / "wasm-execution-identity.json").read_text(encoding="utf-8"))
    env = dict(os.environ, CBPF_WASM_EXECUTION_GUEST=str(guest), CBPF_TEST_SOURCE=str(source),
               CBPF_TEST_EVIDENCE=str(EVIDENCE.resolve()), CBPF_WASM_CAD_PORT=str(port),
               CBPF_WASM_CAD_TOKEN_FILE=str(token_file))
    (EVIDENCE / "wasm-real-cad.json").unlink(missing_ok=True)
    cargo_command("WASM live CAD fixture", [*REAL_CAD_COMMAND, REAL_CAD_TEST, "--", "--ignored", "--nocapture"],
                  "wasm-real-cad", env=env, timeout=180 if sys.platform == "win32" else 120)
    evidence = json.loads((EVIDENCE / "wasm-real-cad.json").read_text(encoding="utf-8"))
    if (evidence.get("real_solidcraft") is not True
            or evidence.get("explicit_empty_folder_scope") is not True
            or evidence.get("guest_bytes") != guest.stat().st_size
            or set(evidence.get("models", {})) != {"absolute_box", "cylinder_z", "plate"}):
        raise ValueError("Missing or mismatched live CAD fixture evidence")
    generic = evidence.get("generic", {})
    models = generic.get("models", {})
    if (set(models) != {"parameter_box", "sketch_plate", "independent_bodies"}
            or any(generic.get(key) is not True for key in ("invalid_source_no_cad",
                "load_callback_no_cad", "forbidden_after_write_sticky", "partial_stage_not_published"))):
        raise ValueError("Missing or mismatched generic live CAD evidence")
    for name, count in (("parameter_box", 6), ("sketch_plate", 6), ("independent_bodies", 2)):
        row = models[name]
        if (len(row.get("requests", [])) != count or row.get("source_file_unchanged") is not True
                or row.get("active_document_preserved") is not True
                or row.get("previous_revisions_and_geometry_preserved") is not True
                or row.get("unsaved_stage") is not True):
            raise ValueError(f"Incomplete generic live CAD evidence: {name}")
    check_cad_cancellation(generic.get("cancellation", {}))
    check_document_local_evidence(evidence.get("document_local", {}))
    if verified_execution_guest(source) != guest:
        raise ValueError("Execution guest path changed during the live CAD fixture")
    current = json.loads((EVIDENCE / "wasm-execution-identity.json").read_text(encoding="utf-8"))
    if current != identity:
        raise ValueError("Execution guest identity changed during the live CAD fixture")
    evidence["guest_sha256"] = identity["sha256"]
    return evidence
