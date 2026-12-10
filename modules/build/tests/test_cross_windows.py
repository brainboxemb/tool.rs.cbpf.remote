import hashlib
import io
from pathlib import Path
import struct
import tarfile
import tempfile
import unittest
from unittest.mock import patch

from cbpf_remote_build.cross_windows import extract_tool, pe_identity


class CrossWindowsTests(unittest.TestCase):
    def test_pe_requires_amd64_gui_and_hashes_exact_bytes(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "app.exe"
            data = bytearray(256)
            data[:2] = b"MZ"
            struct.pack_into("<I", data, 60, 64)
            data[64:68] = b"PE\0\0"
            struct.pack_into("<H", data, 68, 0x8664)
            struct.pack_into("<H", data, 84, 240)
            struct.pack_into("<H", data, 88, 0x20b)
            struct.pack_into("<H", data, 156, 2)
            path.write_bytes(data)
            self.assertEqual(pe_identity(path)["sha256"], hashlib.sha256(data).hexdigest())
            for offset, value in [(68, 0x14c), (88, 0x10b), (156, 3)]:
                bad = bytearray(data)
                struct.pack_into("<H", bad, offset, value)
                path.write_bytes(bad)
                with self.assertRaises(ValueError):
                    pe_identity(path)
            path.write_bytes(b"MZ")
            with self.assertRaises(ValueError):
                pe_identity(path)

    def test_tool_archive_is_digest_checked_and_only_expected_file_extracted(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            archive = root / "tool.tar.gz"
            with tarfile.open(archive, "w:gz") as bundle:
                for name, value in [("release/cargo-xwin", b"tool"), ("../../other", b"bad")]:
                    info = tarfile.TarInfo(name)
                    info.size = len(value)
                    bundle.addfile(info, io.BytesIO(value))
            target = root / "cargo-xwin"
            with self.assertRaisesRegex(ValueError, "SHA256"):
                extract_tool(archive, target)
            with patch("cbpf_remote_build.cross_windows.ARCHIVE_SHA256",
                       hashlib.sha256(archive.read_bytes()).hexdigest()):
                extract_tool(archive, target)
            self.assertEqual(target.read_bytes(), b"tool")
            self.assertEqual(sorted(p.name for p in root.iterdir()), ["cargo-xwin", "tool.tar.gz"])
