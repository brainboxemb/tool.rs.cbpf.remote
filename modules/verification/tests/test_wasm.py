"""Verify the live fixture is bound to the current qualified guest."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from cbpf_remote_verification.wasm import (check_cad_cancellation, check_cancellation_evidence,
                                          check_document_local_evidence, check_shared_guest_validation, check_model_output, check_named_input, check_embedded_guest, prepare_real_cad_fixture,
                                          real_cad_fixture, verified_execution_guest)


class CancellationEvidenceTests(unittest.TestCase):
    def test_requires_actual_interrupt_and_recovery(self):
        evidence = {"resource": "Interrupt", "progress": 2, "cancel_after_ms": 2000,
                    "elapsed_ms": 2010, "recovery_ms": 800}
        check_cancellation_evidence(evidence)
        for key, value in (("resource", "OutOfFuel"), ("progress", 1),
                           ("elapsed_ms", 15000), ("elapsed_ms", 1999),
                           ("recovery_ms", False), ("recovery_ms", None)):
            with self.subTest(key=key, value=value):
                with self.assertRaisesRegex(ValueError, "cancellation evidence"):
                    check_cancellation_evidence({**evidence, key: value})


def cad_cancellation_evidence():
    return {"pre_cancelled_no_stage": True, "resource": "Cancelled", "native_writes": 1,
            "accepted": 0, "partial_document_id": "partial", "recovery_document_id": "recovery",
            "partial_measurement": {"body_count": 1, "bodies": [{"closed": True, "volume_mm3": 24000.0}]},
            "recovery_measurement": {"body_count": 2, "bodies": [
                {"closed": True, "volume_mm3": 24000.0}, {"closed": True, "volume_mm3": 3000.0}]},
            "recovery_accepted": 2, "original_and_partial_preserved": True,
            "active_document_preserved": True, "unsaved_stage": True,
            "source_file_unchanged": True, "native_rollback_claimed": False,
            "in_flight_native_cancel_qualified": False}


class CadCancellationEvidenceTests(unittest.TestCase):
    def test_requires_partial_geometry_and_distinct_recovery(self):
        check_cad_cancellation(cad_cancellation_evidence())
        for key, value in (("native_writes", 2), ("accepted", 1),
                           ("recovery_document_id", "partial"), ("partial_measurement", {}),
                           ("original_and_partial_preserved", False), ("native_rollback_claimed", True),
                           ("in_flight_native_cancel_qualified", True)):
            with self.subTest(key=key):
                with self.assertRaisesRegex(ValueError, "real CAD cancellation evidence"):
                    check_cad_cancellation({**cad_cancellation_evidence(), key: value})


def document_local_evidence():
    return {name: {"document_id": name, "requests": [{"command": command} for command in commands],
                  "measurement": {"body_count": 1, "bodies": [{"closed": True, "volume_mm3": volume}]},
                  "source_file_unchanged": True, "active_document_preserved": True,
                  "previous_revisions_and_geometry_preserved": True,
                  "original_local_state_preserved": True, "unsaved_stage": True}
            for name, volume, commands in (
                ("configured_body", 6400, ("config.configure", "config.table", "config.row", "config.activate")),
                ("sheet_blank", 6400, ("sheet.rules", "sheet.manage_rules", "sheet.flange")),
                ("presentation", 1000, ("material.list", "material.create", "material.assign", "appearance.assign")))}


class DocumentLocalEvidenceTests(unittest.TestCase):
    def test_requires_all_models_and_independent_preservation(self):
        check_document_local_evidence(document_local_evidence())
        for key, value in (("original_local_state_preserved", False), ("requests", []),
                           ("measurement", {"body_count": 0})):
            evidence = document_local_evidence()
            evidence["sheet_blank"][key] = value
            with self.subTest(key=key):
                with self.assertRaisesRegex(ValueError, "Incomplete document-local CAD evidence"):
                    check_document_local_evidence(evidence)
        with self.assertRaisesRegex(ValueError, "Missing document-local CAD evidence"):
            check_document_local_evidence({})


def shared_guest_validation():
    return {"expected_ir": True, "valid": True, "invalid": True,
            "caught_callback_refused": True, "recovery": True,
            "cad_executed": False, "valid_ms": 1000}


class SharedGuestValidationTests(unittest.TestCase):
    def test_requires_expected_ir_no_cad_and_recovery(self):
        check_shared_guest_validation({"shared_guest_validation": shared_guest_validation()})
        for key, value in (("expected_ir", False), ("caught_callback_refused", False),
                           ("recovery", False), ("cad_executed", True), ("valid_ms", False)):
            with self.subTest(key=key):
                with self.assertRaisesRegex(ValueError, "shared guest validation evidence"):
                    check_shared_guest_validation({"shared_guest_validation":
                        {**shared_guest_validation(), key: value}})
        with self.assertRaisesRegex(ValueError, "shared guest validation evidence"):
            check_shared_guest_validation({})


def model_output_evidence():
    return {"ordered": {"characters": 14, "bytes": 18, "truncated": False, "exact": True},
            "exact": {"characters": 4096, "bytes": 16384, "truncated": False, "exact": True},
            "overflow": {"characters": 4115, "bytes": 8211, "truncated": True, "exact": True},
            "fresh": {"characters": 0, "bytes": 0, "truncated": False, "exact": True}}


def named_input_evidence(execution=True):
    row = {"exact_filename": True, "diagnostic": True, "fresh_default": True,
           "invalid_filename_refused": True}
    if execution:
        row["same_geometry_result"] = True
    return row


class NamedInputTests(unittest.TestCase):
    def test_exact_named_input_evidence(self):
        for execution in (False, True):
            row = named_input_evidence(execution)
            check_named_input({"named_input": row}, execution=execution)
            for key in row:
                with self.subTest(execution=execution, key=key):
                    with self.assertRaisesRegex(ValueError, "named input evidence"):
                        check_named_input({"named_input": {**row, key: 1}}, execution=execution)
            with self.assertRaisesRegex(ValueError, "named input evidence"):
                check_named_input({}, execution=execution)


class ModelOutputTests(unittest.TestCase):
    def test_requires_exact_bounds_and_fresh_output(self):
        check_model_output({"model_output": model_output_evidence()})
        for name, key, value in (("ordered", "bytes", 14), ("exact", "truncated", True),
                                 ("overflow", "characters", 4116), ("fresh", "bytes", 1),
                                 ("fresh", "exact", False)):
            with self.subTest(name=name, key=key):
                rows = model_output_evidence()
                rows[name][key] = value
                with self.assertRaisesRegex(ValueError, "model output evidence"):
                    check_model_output({"model_output": rows})
        with self.assertRaisesRegex(ValueError, "model output evidence"):
            check_model_output({})


class EmbeddedGuestTests(unittest.TestCase):
    def test_requires_exact_embedded_bytes_and_execution(self):
        row = {"exact_bytes": True, "validated_and_ran": True, "bytes": 100}
        check_embedded_guest({"embedded_guest": row}, 100)
        for key, value in (("exact_bytes", False), ("validated_and_ran", False), ("bytes", 99),
                           ("bytes", True)):
            with self.subTest(key=key):
                with self.assertRaisesRegex(ValueError, "embedded guest evidence"):
                    check_embedded_guest({"embedded_guest": {**row, key: value}}, 100)
        with self.assertRaisesRegex(ValueError, "embedded guest evidence"):
            check_embedded_guest({}, 100)


class WasmFixtureTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.evidence = self.root / "evidence"
        self.evidence.mkdir()
        self.target = self.root / "target"
        self.guest = self.target / "wasm32-unknown-unknown/guest/cbpf_remote_model_guest.wasm"
        self.guest.parent.mkdir(parents=True)
        self.guest.write_bytes(b"fixture bytes")
        self.revision = "a" * 40
        self.identity = {"sha256": hashlib.sha256(self.guest.read_bytes()).hexdigest(),
                         "cbpf_revision": self.revision, "features": ["execution-test"],
                         "bytes": self.guest.stat().st_size}
        self.probe = {"imports": ["remote.command"], "synthetic": True,
                      "guest_bytes": self.guest.stat().st_size,
                      "shared_guest_validation": shared_guest_validation(),
                      "model_output": model_output_evidence(),
                      "named_input": named_input_evidence(),
                      "embedded_guest": {"exact_bytes": True, "validated_and_ran": True,
                                         "bytes": self.guest.stat().st_size}}
        for target, value in (("EVIDENCE", self.evidence), ("target_directory", lambda: self.target)):
            patcher = patch("cbpf_remote_verification.wasm." + target, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = patch("cbpf_remote_verification.wasm.subprocess.check_output",
                        return_value=self.revision + "\n")
        patcher.start()
        self.addCleanup(patcher.stop)

    def write_evidence(self, identity=None, probe=None):
        (self.evidence / "wasm-execution-identity.json").write_text(
            json.dumps(self.identity if identity is None else identity), encoding="utf-8")
        (self.evidence / "wasm-execution-probe.json").write_text(
            json.dumps(self.probe if probe is None else probe), encoding="utf-8")

    def test_exact_guest_only(self):
        self.write_evidence()
        self.assertEqual(verified_execution_guest(self.root), self.guest.resolve())
        self.guest.write_bytes(b"changed bytes")
        self.assertEqual(self.guest.stat().st_size, self.identity["bytes"])
        with self.assertRaisesRegex(ValueError, "identity or probe evidence mismatch"):
            verified_execution_guest(self.root)

    def test_revision_import_and_feature_mismatch(self):
        for identity, probe in (
            ({**self.identity, "cbpf_revision": "b" * 40}, self.probe),
            ({**self.identity, "features": []}, self.probe),
            (self.identity, {**self.probe, "imports": []}),
            (self.identity, {**self.probe, "synthetic": False}),
        ):
            with self.subTest(identity=identity, probe=probe):
                self.write_evidence(identity, probe)
                with self.assertRaisesRegex(ValueError, "identity or probe evidence mismatch"):
                    verified_execution_guest(self.root)

    def test_missing_current_probe_blocks_fixture_without_build(self):
        (self.evidence / "wasm-real-cad.json").write_text('{"real_solidcraft": true}', encoding="utf-8")
        with patch("cbpf_remote_verification.wasm.cargo_command") as cargo:
            self.assertFalse(prepare_real_cad_fixture(self.root))
            cargo.assert_not_called()
        result = json.loads((self.evidence / "wasm-real-cad.json").read_text(encoding="utf-8"))
        self.assertEqual(result["status"], "blocked")
        self.assertNotIn("real_solidcraft", result)

    def test_qualified_guest_prepares_only_explicit_test_build(self):
        self.write_evidence()
        with patch("cbpf_remote_verification.wasm.cargo_command") as cargo:
            self.assertTrue(prepare_real_cad_fixture(self.root))
            cargo.assert_called_once()
            self.assertEqual(cargo.call_args.args[1], ["cargo", "test", "--locked", "-p",
                "cbpf-remote-model-execution", "--features", "wasm-cad-fixture", "--test", "wasm_cad", "--no-run"])

    def test_live_evidence_is_bound_to_guest_after_execution(self):
        self.write_evidence()
        evidence = {"real_solidcraft": True, "explicit_empty_folder_scope": True,
                    "guest_bytes": self.guest.stat().st_size,
                    "models": {"absolute_box": {}, "cylinder_z": {}, "plate": {}},
                    "document_local": document_local_evidence(),
                    "generic": {"models": {name: {"requests": [{}] * count,
                        "source_file_unchanged": True, "active_document_preserved": True,
                        "previous_revisions_and_geometry_preserved": True, "unsaved_stage": True}
                        for name, count in (("parameter_box", 6), ("sketch_plate", 6), ("independent_bodies", 2))},
                        "invalid_source_no_cad": True, "load_callback_no_cad": True,
                        "forbidden_after_write_sticky": True, "partial_stage_not_published": True,
                        "cancellation": cad_cancellation_evidence()}}

        def write_result(*args, **kwargs):
            (self.evidence / "wasm-real-cad.json").write_text(json.dumps(evidence), encoding="utf-8")

        for platform, timeout in (("linux", 120), ("win32", 180)):
            with self.subTest(platform=platform), \
                 patch("cbpf_remote_verification.wasm.sys.platform", platform), \
                 patch("cbpf_remote_verification.wasm.cargo_command", side_effect=write_result) as cargo:
                result = real_cad_fixture(self.root, 12345, self.root / "token")
                self.assertEqual(cargo.call_args.kwargs["timeout"], timeout)
                self.assertEqual(result["guest_sha256"], self.identity["sha256"])

        evidence["generic"]["models"]["parameter_box"]["requests"].pop()
        with patch("cbpf_remote_verification.wasm.cargo_command", side_effect=write_result):
            with self.assertRaisesRegex(ValueError, "Incomplete generic live CAD evidence"):
                real_cad_fixture(self.root, 12345, self.root / "token")
        evidence["generic"]["models"]["parameter_box"]["requests"].append({})

        def change_guest(*args, **kwargs):
            write_result(*args, **kwargs)
            self.guest.write_bytes(b"changed bytes")

        with patch("cbpf_remote_verification.wasm.cargo_command", side_effect=change_guest):
            with self.assertRaisesRegex(ValueError, "identity or probe evidence mismatch"):
                real_cad_fixture(self.root, 12345, self.root / "token")

    def test_live_evidence_requires_explicit_scope(self):
        self.write_evidence()
        evidence = {"real_solidcraft": True, "guest_bytes": self.guest.stat().st_size,
                    "models": {"absolute_box": {}, "cylinder_z": {}, "plate": {}}}

        def write_result(*args, **kwargs):
            (self.evidence / "wasm-real-cad.json").write_text(json.dumps(evidence), encoding="utf-8")

        with patch("cbpf_remote_verification.wasm.cargo_command", side_effect=write_result):
            with self.assertRaisesRegex(ValueError, "Missing or mismatched live CAD fixture evidence"):
                real_cad_fixture(self.root, 12345, self.root / "token")
