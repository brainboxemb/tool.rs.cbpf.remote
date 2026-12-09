import json
from pathlib import Path
import tempfile
import unittest

from cbpf_remote_verification.portable import inventory, relocate


class PortableTests(unittest.TestCase):
    def test_archive_relocates_exact_bytes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / "original"
            root.mkdir()
            (root / "runtime").mkdir()
            (root / "runtime" / "fixture.dll").write_bytes(b"fixture")
            expected = inventory(root)
            (root / "manifest.json").write_text(json.dumps({"files": expected}), encoding="utf-8")
            destination = Path(directory) / "relocated preview"
            relocate(root, destination, Path(directory) / "preview.zip")
            self.assertEqual(inventory(destination), expected)
