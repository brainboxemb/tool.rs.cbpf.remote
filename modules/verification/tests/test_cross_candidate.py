import json
from pathlib import Path
import struct
import tempfile
import unittest

from cbpf_remote_build.cross_windows import TARGET, pe_identity
from cbpf_remote_verification.cross_candidate import candidate_identity


class CrossCandidateTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.binary = self.root / "cbpf-remote.exe"
        self.manifest = self.root / "identity.json"
        data = bytearray(256)
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 60, 64)
        data[64:68] = b"PE\0\0"
        struct.pack_into("<H", data, 68, 0x8664)
        struct.pack_into("<H", data, 84, 240)
        struct.pack_into("<H", data, 88, 0x20b)
        struct.pack_into("<H", data, 156, 2)
        self.binary.write_bytes(data)
        observed = pe_identity(self.binary)
        self.identity = {"schema": 1, "status": "compiled", "target": TARGET,
                         "profile": "dev", "host": "Linux-test", "checkout_sha": "a"*40,
                         "cbpf_revision": "b"*40, "runtime_verified": False,
                         "test_harnesses_compiled": True,
                         "dependency_graphs": {name: "c"*64 for name in ("application","transport","execution")},
                         "first_build": observed, "unchanged_build": observed}
        self.write()

    def write(self, **overrides):
        self.manifest.write_text(json.dumps({**self.identity, **overrides}), encoding="utf-8")

    def check(self):
        return candidate_identity(self.root, "a"*40, "b"*40)

    def test_exact_identity(self):
        self.assertEqual(self.check(), (self.binary.resolve(), self.identity))

    def test_incomplete_or_wrong_checkout_or_target_rejected(self):
        for overrides in ({"status": "incomplete"}, {"checkout_sha": "c"*40},
                          {"cbpf_revision": "d"*40}, {"target": "other"},
                          {"host": "Windows-test"}, {"runtime_verified": True},
                          {"profile": "release"}):
            with self.subTest(overrides=overrides):
                self.write(**overrides)
                with self.assertRaisesRegex(ValueError, "identity"):
                    self.check()

    def test_missing_harness_or_dependency_evidence_rejected(self):
        for overrides in ({"test_harnesses_compiled": False}, {"dependency_graphs": {}},
                          {"dependency_graphs": {"application": "not-a-hash"}}):
            with self.subTest(overrides=overrides):
                self.write(**overrides)
                with self.assertRaisesRegex(ValueError, "evidence"):
                    self.check()

    def test_modified_bytes_rejected_even_with_valid_pe(self):
        with self.binary.open("ab") as stream:
            stream.write(b"changed")
        with self.assertRaisesRegex(ValueError, "executable identity"):
            self.check()

    def test_missing_or_extra_files_rejected(self):
        extra = self.root / "other.dll"
        extra.write_bytes(b"unexpected")
        with self.assertRaisesRegex(ValueError, "inventory"):
            self.check()
        extra.unlink()
        self.binary.unlink()
        with self.assertRaisesRegex(ValueError, "inventory"):
            self.check()
