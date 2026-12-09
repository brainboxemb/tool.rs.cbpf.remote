import json
import os
from pathlib import Path
import tempfile
import unittest

from cbpf_remote_build.portable import assemble, inventory, relocate
from cbpf_remote_verification.portable import isolated_environment


class PortableTests(unittest.TestCase):
    def test_archive_contains_worker_and_exact_source_and_relocates(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / ("cbpf-remote.exe" if os.name == "nt" else "cbpf-remote")
            worker = root / ("cbpf-model-worker.exe" if os.name == "nt" else "cbpf-model-worker")
            rustpython = root / "rustpython"
            cbpf = root / "cbpf"
            for path in (binary, worker, rustpython / "Lib/encodings/__init__.py",
                         rustpython / "Lib/PSF-LICENSE", rustpython / "LICENSE",
                         cbpf / "src/cbpf/__init__.py", cbpf / "examples/absolute_box/model.py",
                         cbpf / "examples/absolute_sphere/model.py", cbpf / "examples/cylinder_z/model.py",
                         cbpf / "examples/parameter_box/model.py"):
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"fixture")
            worker.chmod(0o755)
            manifest = assemble(root / "original", binary, worker, rustpython, cbpf,
                                remote_revision="remote", cbpf_revision="cbpf",
                                rustpython_revision="rustpython")
            self.assertIn("runtime/" + worker.name, manifest["files"])
            self.assertIn("runtime/Lib/PSF-LICENSE", manifest["files"])
            self.assertIn("runtime/LICENSE-RustPython.txt", manifest["files"])
            self.assertIn("runtime/cbpf/src/cbpf/__init__.py", manifest["files"])
            for name in ("absolute_box", "absolute_sphere", "cylinder_z", "parameter_box"):
                self.assertIn(f"examples/{name}/model.py", manifest["files"])
            self.assertNotIn("runtime/python.exe", manifest["files"])
            destination = root / "relocated package"
            relocate(root / "original", destination, root / "preview.zip")
            self.assertEqual(inventory(destination), manifest["files"])
            self.assertEqual(json.loads((destination / "manifest.json").read_text()), manifest)
            if os.name != "nt":
                self.assertTrue((destination / "runtime" / worker.name).stat().st_mode & 0o111)
            env = isolated_environment({"PATH": "system-python", "PythonPath": "host",
                                        "RUSTPYTHONPATH": "host", "DISPLAY": ":1",
                                        "VIRTUAL_ENV": "host"}, destination / "runtime")
            self.assertNotIn("PythonPath", env)
            self.assertNotIn("RUSTPYTHONPATH", env)
            self.assertNotIn("VIRTUAL_ENV", env)
            self.assertEqual(env["PATH"], str(destination / "runtime"))
            self.assertEqual(env["DISPLAY"], ":1")
