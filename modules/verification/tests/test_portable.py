from pathlib import Path
import tempfile
import unittest

from cbpf_remote_verification.portable import isolated_environment


class PortableTests(unittest.TestCase):
    def test_isolated_application_environment(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            env = isolated_environment({"PATH": "system-python", "PythonPath": "host",
                                        "RUSTPYTHONPATH": "host", "DISPLAY": ":1",
                                        "VIRTUAL_ENV": "host"}, root)
            self.assertNotIn("PythonPath", env)
            self.assertNotIn("RUSTPYTHONPATH", env)
            self.assertNotIn("VIRTUAL_ENV", env)
            self.assertEqual(env["PATH"], str(root))
            self.assertEqual(env["DISPLAY"], ":1")
