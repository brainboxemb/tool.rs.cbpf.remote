import json
from pathlib import Path
import tempfile
import unittest

from cbpf_remote_verification.report import generate


class ReportTests(unittest.TestCase):
    def test_missing_evidence_cannot_be_pass(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            result = generate(root, {"platform":"test"}, {"control":{"status":"passed"}})
            self.assertFalse(result["automated_acceptance"])
            self.assertTrue(all(case["status"] != "PASS" for case in result["cases"]))
            self.assertTrue((root / "TEST-REPORT.html").is_file())
            self.assertEqual(json.loads((root / "TEST-RESULTS.json").read_text(encoding="utf-8")), result)

    def test_different_executable_hash_and_failed_rust_test_cannot_pass(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "test-binary.json").write_text('{"sha256":"old","unchanged":true}', encoding="utf-8")
            (root / "portable-manifest.json").write_text(
                '{"sha256":"new","single_executable":true,"relocated_real_cad_verified":true}', encoding="utf-8")
            (root / "rust-test-output.txt").write_text("test one ... ok\ntest two ... FAILED\n", encoding="utf-8")
            result = generate(root, {}, {})
            self.assertFalse(result["automated_acceptance"])
            self.assertEqual(result["cases"][0]["status"], "FAIL")
            self.assertEqual(result["individual_rust_tests"][1]["status"], "FAIL")
