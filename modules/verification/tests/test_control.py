import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_verification.control import ReferenceRefused, reference_call, retain_desktop_failure


class ReferenceTests(unittest.TestCase):
    token = "0123456789abcdef0123456789abcdef"

    @patch("cbpf_remote_verification.control.socket.create_connection")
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

    @patch("cbpf_remote_verification.control.socket.create_connection")
    def test_timeout_does_not_retry_write(self, connect):
        sock = connect.return_value.__enter__.return_value
        stream = sock.makefile.return_value.__enter__.return_value
        stream.readline.side_effect = TimeoutError("timed out")
        with self.assertRaisesRegex(TimeoutError, "Reference solid.box timed out"):
            reference_call(1234, self.token, "engine.execute", {"command": "solid.box"})
        sock.sendall.assert_called_once()
        connect.assert_called_once()

    @patch("cbpf_remote_verification.control.socket.create_connection")
    def test_refusal_requires_matching_id_and_explicit_error(self, connect):
        sock = connect.return_value.__enter__.return_value
        stream = sock.makefile.return_value.__enter__.return_value
        stream.readline.return_value = b'{"id":1,"ok":false,"error":"refused"}\n'
        with self.assertRaises(ReferenceRefused):
            reference_call(1234, self.token, "engine.execute", {"command": "solid.box"})
        for invalid in (b'{"id":2,"ok":false}\n', b'{"id":1,"ok":true}\n', b'not JSON\n'):
            stream.readline.return_value = invalid
            with self.assertRaises(ValueError) as error:
                reference_call(1234, self.token, "engine.execute", {"command": "solid.box"})
            self.assertNotIsInstance(error.exception, ReferenceRefused)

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


if __name__ == "__main__":
    unittest.main()
