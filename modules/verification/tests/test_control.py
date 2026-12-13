from contextlib import redirect_stdout
import io
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_verification.control import retain_desktop_failure, measured_control_check, wasm_control
from cbpf_remote_verification.reference import ReferenceRefused, reference_call


class ReferenceTests(unittest.TestCase):
    token = "0123456789abcdef0123456789abcdef"

    @patch("cbpf_remote_verification.reference.socket.create_connection")
    def test_reference_deadline_and_single_request(self, connect):
        sock = connect.return_value.__enter__.return_value
        stream = sock.makefile.return_value.__enter__.return_value
        stream.readline.return_value = b'{"id":1,"ok":true,"result":{"revision":7}}\n'
        result = reference_call(1234, self.token, "document.revision", {})
        self.assertEqual(result, {"revision": 7})
        connect.assert_called_once_with(("127.0.0.1", 1234), timeout=2)
        sock.settimeout.assert_called_once_with(10)
        sock.sendall.assert_called_once()
        self.assertEqual(json.loads(sock.sendall.call_args.args[0])["method"], "document.revision")

    @patch("cbpf_remote_verification.reference.socket.create_connection")
    def test_reference_timing_phases_and_redaction(self, connect):
        sock = connect.return_value.__enter__.return_value
        stream = sock.makefile.return_value.__enter__.return_value
        for refused, response in (
            (False, {"id": 1, "ok": True, "result": {"revision": 7}}),
            (True, {"id": 1, "ok": False, "error": self.token}),
        ):
            with self.subTest(refused=refused):
                connect.reset_mock()
                stream.readline.return_value = json.dumps(response).encode() + b"\n"
                output = io.StringIO()
                with patch("cbpf_remote_verification.reference.time.monotonic",
                           side_effect=[0, .125, .25, .75, .875, 1]), redirect_stdout(output):
                    if refused:
                        with self.assertRaises(ReferenceRefused):
                            reference_call(1234, self.token, "document.revision", {})
                    else:
                        self.assertEqual(reference_call(1234, self.token, "document.revision", {}),
                                         {"revision": 7})
                line = output.getvalue()
                self.assertIn("Reference document.revision: " +
                              ("refused in " if refused else "") + "1.000 s", line)
                self.assertIn("connect 0.125 s; send 0.125 s; reply wait 0.500 s; "
                              "decode 0.125 s; cleanup 0.125 s", line)
                self.assertNotIn(self.token, line)
                connect.assert_called_once_with(("127.0.0.1", 1234), timeout=2)
                sock.sendall.assert_called_once()
                stream.readline.assert_called_once_with(1024 * 1024)

    @patch("cbpf_remote_verification.reference.socket.create_connection")
    def test_timeout_does_not_retry_write(self, connect):
        sock = connect.return_value.__enter__.return_value
        stream = sock.makefile.return_value.__enter__.return_value
        stream.readline.side_effect = TimeoutError("timed out")
        with self.assertRaisesRegex(TimeoutError, "Reference solid.box timed out"):
            reference_call(1234, self.token, "engine.execute", {"command": "solid.box"})
        sock.sendall.assert_called_once()
        connect.assert_called_once()

    @patch("cbpf_remote_verification.reference.socket.create_connection")
    def test_refusal_requires_matching_id_and_explicit_error(self, connect):
        sock = connect.return_value.__enter__.return_value
        stream = sock.makefile.return_value.__enter__.return_value
        stream.readline.return_value = b'{"id":1,"ok":false,"error":"refused"}\n'
        with self.assertRaises(ReferenceRefused):
            reference_call(1234, self.token, "engine.execute", {"command": "solid.box"})
        for invalid in (b'{"id":2,"ok":false}\n', b'{"id":1,"ok":true}\n', b'not JSON\n',
                        b'{"id":1,"ok":false}\n', b'{"id":1,"ok":false,"error":""}\n'):
            stream.readline.return_value = invalid
            with self.assertRaises(ValueError) as error:
                reference_call(1234, self.token, "engine.execute", {"command": "solid.box"})
            self.assertNotIsInstance(error.exception, ReferenceRefused)

    @patch("cbpf_remote_verification.reference.socket.create_connection")
    def test_scope_refusal_classification_does_not_log_path(self, connect):
        stream = connect.return_value.__enter__.return_value.makefile.return_value.__enter__.return_value
        for reason, scope in (
            ("secret path: outside the folders this agent may use", "path"),
            ("the active design is outside the folders this caller may use", "document"),
            ("unrelated refusal", None),
        ):
            stream.readline.return_value = json.dumps({"id": 1, "ok": False, "error": reason}).encode() + b"\n"
            with self.assertRaises(ReferenceRefused) as refused:
                reference_call(1234, self.token, "engine.execute", {"command": "file.export"})
            self.assertEqual(refused.exception.scope, scope)
            self.assertNotIn(reason, str(refused.exception))

    def test_direct_control_failure_retains_redacted_output_without_retry(self):
        for error in (
            subprocess.CalledProcessError(1, ["remote"], output=b"x"*70000,
                                          stderr=("failure "+self.token.upper()).encode()),
            subprocess.TimeoutExpired(["remote"], 15, output=b"x"*70000,
                                      stderr=("failure "+self.token.upper()).encode()),
        ):
            with self.subTest(error=type(error).__name__), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                with patch("cbpf_remote_verification.control.EVIDENCE", root), \
                     patch("cbpf_remote_verification.control.measured", side_effect=error) as measure:
                    with self.assertRaises(type(error)) as caught:
                        measured_control_check("Direct control check", "direct", self.token,
                                               ["remote"], timeout=15)
                self.assertIs(caught.exception, error)
                measure.assert_called_once_with("Direct control check", ["remote"], capture_output=True, timeout=15)
                out = (root / "direct-stdout.txt").read_bytes()
                err = (root / "direct-stderr.txt").read_bytes()
                self.assertTrue(out.startswith(b"[earlier output omitted]"))
                self.assertLessEqual(len(out), 65536 + 32)
                self.assertIn(b"failure [redacted]", err)
                self.assertNotIn(self.token.encode(), err.lower())

    def test_evidence_write_failure_does_not_replace_command_failure(self):
        error = subprocess.CalledProcessError(1, ["remote"], stderr=b"failure")
        with patch("cbpf_remote_verification.control.measured", side_effect=error), \
             patch("cbpf_remote_verification.control.Path.write_bytes", side_effect=OSError("disk full")):
            with self.assertRaises(subprocess.CalledProcessError) as caught:
                measured_control_check("Direct control check", "direct", self.token, ["remote"], timeout=15)
        self.assertIs(caught.exception, error)

    def test_failure_log_redacts_authentication_data(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            log = root / "desktop.log"
            log.write_text(f"startup\n{self.token.upper()}\nengine busy\n", encoding="utf-8")
            with patch("cbpf_remote_verification.control.EVIDENCE", root):
                retain_desktop_failure(log)
            retained = (root / "desktop-error.log").read_text(encoding="utf-8")
            self.assertIn("engine busy", retained)
            self.assertIn("[redacted-hex]", retained)
            self.assertNotIn(self.token, retained.lower())


class EngineOnlyTests(unittest.TestCase):
    @patch("cbpf_remote_verification.control._control_desktop")
    @patch("cbpf_remote_verification.control.prepare_real_cad_fixture", return_value=True)
    def test_isolated_engine_uses_no_remote_executable(self, prepare, desktop):
        source = Path("vendor/cbpf")
        settings = {"linux": {}, "windows": {}}
        wasm_control(settings, True, source)
        prepare.assert_called_once_with(source)
        desktop.assert_called_once_with(settings, None, True, source, wasm_cad=True)

    @patch("cbpf_remote_verification.control._control_desktop")
    @patch("cbpf_remote_verification.control.prepare_real_cad_fixture", return_value=False)
    def test_missing_engine_evidence_fails_before_desktop(self, prepare, desktop):
        with self.assertRaisesRegex(ValueError, "evidence missing"):
            wasm_control({}, True, Path("vendor/cbpf"))
        desktop.assert_not_called()


if __name__ == "__main__":
    unittest.main()
