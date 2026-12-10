import json
from pathlib import Path
import tempfile
import unittest

from cbpf_remote_build.cross_windows import TARGET, digest
from cbpf_remote_build.cross_tests import GROUPS
from cbpf_remote_verification.cross_tests import test_inventory


class CrossTestsVerificationTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        self.app = root / "app.exe"
        self.app.write_bytes(b"app")
        self.bundle = root / "bundle"
        self.bundle.mkdir()
        rows = []
        for group in GROUPS:
            path = self.bundle / group / "test.exe"
            path.parent.mkdir()
            path.write_bytes(group.encode())
            rows.append({"group": group, "target": "test", "file": f"{group}/test.exe",
                         "sha256": digest(path), "bytes": path.stat().st_size})
        self.identity = {"schema": 1, "checkout_sha": "a"*40, "target": TARGET,
                         "application_sha256": digest(self.app),
                         "targets": {group: ["test"] for group in GROUPS}, "tests": rows}
        self.write()

    def write(self):
        (self.bundle / "identity.json").write_text(json.dumps(self.identity), encoding="utf-8")

    def check(self):
        return test_inventory(self.bundle, "a"*40, self.app)

    def test_exact_inventory(self):
        self.assertEqual(len(self.check()), len(GROUPS))

    def test_changed_binary_or_wrong_checkout_rejected(self):
        self.app.write_bytes(b"other")
        with self.assertRaisesRegex(ValueError, "identity"):
            self.check()

    def test_omitted_target_rejected_even_when_its_file_is_also_removed(self):
        row = self.identity["tests"].pop()
        (self.bundle / row["file"]).unlink()
        self.write()
        with self.assertRaisesRegex(ValueError, "Incomplete"):
            self.check()

    def test_changed_test_and_extra_file_rejected(self):
        row = self.identity["tests"][0]
        path = self.bundle / row["file"]
        original = path.read_bytes()
        path.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "executable"):
            self.check()
        path.write_bytes(original)
        (self.bundle / "other.exe").write_bytes(b"unexpected")
        with self.assertRaisesRegex(ValueError, "inventory"):
            self.check()
