import hashlib
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from cbpf_remote_build.test_package import windows_test_package


class PackageTests(unittest.TestCase):
    def setUp(self):
        # Do not publish fixture timings as real build measurements.
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        previous = Path.cwd()
        self.addCleanup(os.chdir, previous)
        os.chdir(self.temp.name)
        self.evidence = Path("build-evidence")
        guest = self.evidence / "runtime-guest"
        guest.mkdir(parents=True)
        (guest / "forge_unified.wasm").write_bytes(b"fixture")
        (guest / "unified-guest.json").write_text("{}")
        self.product = Path("selected/cbpf-remote.exe").resolve()
        self.product.parent.mkdir()
        self.product.write_bytes(b"MZ fixture")
        Path("examples").mkdir()
        Path("examples/model.py").write_text("model")
        Path("docs").mkdir()
        Path("docs/windows-test.md").write_text("instructions")
        self.settings = {"guest_sha256": hashlib.sha256(b"fixture").hexdigest(),
                         "revision": "runtime", "cbpf_revision": "cbpf"}
        (self.evidence / "runtime-check.json").write_text(json.dumps(self.settings))
        (self.evidence / "runtime-cad-check.json").write_text(json.dumps(
            {"compiled_runtime_reused": True, "original_preserved": True,
             "product_sha256": hashlib.sha256(self.product.read_bytes()).hexdigest()}))
        (self.evidence / "timings.txt").write_text("")

    @patch("cbpf_remote_build.test_package.measured")
    def test_package_uses_selected_executable_and_hash_inventory(self, run):
        run.return_value = subprocess.CompletedProcess([], 0, b"Hello, world!\n", b"")
        windows_test_package("checkout", self.settings, self.product, "debug")
        run.assert_called_once()
        with zipfile.ZipFile(self.evidence / "windows-test.zip") as archive:
            self.assertIsNone(archive.testzip())
            self.assertEqual(archive.read("cbpf-remote.exe"), self.product.read_bytes())
            self.assertEqual(json.loads(archive.read("provenance.json"))["checkout"], "checkout")
            self.assertEqual(json.loads(archive.read("provenance.json"))["profile"], "debug")
            entries = archive.read("SHA256SUMS.txt").decode().splitlines()
            self.assertEqual(len(entries), 6)
            for entry in entries:
                sha, name = entry.split("  ", 1)
                self.assertEqual(hashlib.sha256(archive.read(name)).hexdigest(), sha)

    @patch("cbpf_remote_build.test_package.measured")
    def test_unqualified_evidence_refused(self, run):
        (self.evidence / "runtime-cad-check.json").write_text(json.dumps(
            {"compiled_runtime_reused": False, "original_preserved": True}))
        with self.assertRaisesRegex(ValueError, "desktop evidence"):
            windows_test_package("checkout", self.settings, self.product, "debug")
        run.assert_not_called()
        self.assertFalse((self.evidence / "windows-test.zip").exists())

    @patch("cbpf_remote_build.test_package.measured")
    def test_mismatching_guest_refused(self, run):
        (self.evidence / "runtime-guest/forge_unified.wasm").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "guest checksum"):
            windows_test_package("checkout", self.settings, self.product, "debug")
        run.assert_not_called()
        self.assertFalse((self.evidence / "windows-test.zip").exists())

    @patch("cbpf_remote_build.test_package.measured")
    def test_changed_executable_refused(self, run):
        self.product.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "does not match desktop evidence"):
            windows_test_package("checkout", self.settings, self.product, "debug")
        run.assert_not_called()
        self.assertFalse((self.evidence / "windows-test.zip").exists())

    @patch("cbpf_remote_build.test_package.measured")
    def test_executable_failure_prevents_package(self, run):
        run.return_value = subprocess.CompletedProcess([], 0, b"wrong", b"")
        with self.assertRaisesRegex(ValueError, "did not start"):
            windows_test_package("checkout", self.settings, self.product, "debug")
        self.assertFalse((self.evidence / "windows-test.zip").exists())
