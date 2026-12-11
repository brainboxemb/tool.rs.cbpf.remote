import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_build.guest import prepare_execution_guest, TARGET


class GuestTests(unittest.TestCase):
    def test_exact_staged_guest_and_no_rewrite_on_unchanged_build(self):
        with tempfile.TemporaryDirectory() as directory:
            target = Path(directory)
            artifact = target / TARGET / "guest/cbpf_remote_model_guest.wasm"
            artifact.parent.mkdir(parents=True)
            data = b"\x00asm\x01\x00\x00\x00fixture"
            artifact.write_bytes(data)
            with patch("cbpf_remote_build.guest.target_directory", return_value=target), \
                    patch("cbpf_remote_build.guest.cargo_command") as cargo, \
                    patch("cbpf_remote_build.guest.measured") as setup:
                guest = prepare_execution_guest()
                self.assertEqual(guest.read_bytes(), data)
                self.assertEqual(setup.call_args.args[1], ["rustup", "target", "add", TARGET])
                self.assertIn("execution-test", cargo.call_args.args[1])
                original = guest.stat().st_mtime_ns
                self.assertEqual(prepare_execution_guest(offline=True), guest)
                self.assertEqual(guest.stat().st_mtime_ns, original)
                self.assertEqual(setup.call_count, 1)
                self.assertIn("--offline", cargo.call_args.args[1])
                artifact.write_bytes(b"not wasm")
                with self.assertRaisesRegex(ValueError, "Invalid compiled execution guest"):
                    prepare_execution_guest(target_ready=True)
                self.assertEqual(guest.read_bytes(), data)
