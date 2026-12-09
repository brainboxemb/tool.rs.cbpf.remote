import hashlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import zipfile

from cbpf_remote_build.runtime_input import GUEST, MANIFEST, acquire, unpack_archive, verified


def sha(data):
    return hashlib.sha256(data).hexdigest()


class RuntimeInputTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.guest = b"fixture guest bytes"
        self.lock = b"fixture lock"
        self.settings = {"revision": "runtime-revision", "cbpf_revision": "cbpf-revision", "abi": 4,
                         "guest_sha256": sha(self.guest), "upstream_lock_sha256": sha(self.lock)}
        self.manifest = {"schema": 1, "guest": GUEST,
                         "identity": {"runtime_revision": self.settings["revision"],
                                      "forge_revision": self.settings["cbpf_revision"],
                                      "abi": 4, "sha256": sha(self.guest)},
                         "lock_sha256": sha(self.lock)}

    def archive(self, lock=None):
        stream = io.BytesIO()
        with zipfile.ZipFile(stream, "w") as archive:
            archive.writestr(GUEST, self.guest)
            archive.writestr(MANIFEST, json.dumps(self.manifest))
            archive.writestr("Cargo.lock", self.lock if lock is None else lock)
        data = stream.getvalue()
        self.settings["archive_sha256"] = sha(data)
        return data

    def test_exact_archive(self):
        guest = unpack_archive(self.archive(), self.root / "guest", self.settings)
        self.assertEqual(guest.sha256, sha(self.guest))
        self.assertEqual((guest.directory / GUEST).read_bytes(), self.guest)
        (guest.directory / GUEST).write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "identity"):
            verified(guest.directory, self.settings, "test")

    def test_archive_digest_and_lock(self):
        data = self.archive()
        with self.assertRaisesRegex(ValueError, "archive SHA-256"):
            unpack_archive(data + b"x", self.root / "bad", self.settings)
        with self.assertRaisesRegex(ValueError, "lock SHA-256"):
            unpack_archive(self.archive(b"wrong lock"), self.root / "bad", self.settings)

    def test_revision_and_rebuilt_identity(self):
        self.manifest["identity"]["runtime_revision"] = "wrong"
        with self.assertRaisesRegex(ValueError, "identity"):
            unpack_archive(self.archive(), self.root / "guest", self.settings)
        self.manifest["identity"]["runtime_revision"] = self.settings["revision"]
        self.guest = b"new qualified bytes"
        self.manifest["identity"]["sha256"] = sha(self.guest)
        directory = self.root / "rebuilt"
        directory.mkdir()
        (directory / GUEST).write_bytes(self.guest)
        (directory / MANIFEST).write_text(json.dumps(self.manifest), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "identity"):
            verified(directory, self.settings, "local")
        self.assertEqual(verified(directory, self.settings, "qualified rebuild", exact=False).sha256, sha(self.guest))

    @patch.dict("os.environ", {}, clear=True)
    @patch("cbpf_remote_build.runtime_input.rebuild")
    @patch("cbpf_remote_build.runtime_input.download_archive", return_value=None)
    def test_unavailable_artifact_uses_upstream_qualification(self, download, rebuild):
        self.assertIs(acquire(self.root, self.settings, True, "token"), rebuild.return_value)
        download.assert_called_once_with(self.settings, "token")
        rebuild.assert_called_once_with(self.root, self.settings)
        with self.assertRaisesRegex(ValueError, "CBPF_RUNTIME_GUEST_DIR"):
            acquire(self.root, self.settings, False)
