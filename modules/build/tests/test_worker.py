import os
from pathlib import Path
import tempfile
import unittest

from cbpf_remote_build.worker import worker_paths


class WorkerTests(unittest.TestCase):
    def test_locked_metadata_selects_library_checkout_and_separate_target(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            repo = root / "rustpython checkout"
            for name in ("Lib/encodings/__init__.py", "Lib/PSF-LICENSE", "LICENSE"):
                path = repo / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture", encoding="utf-8")
            revision = "a" * 40
            package = {"name": "rustpython-pylib",
                       "source": f"git+https://github.com/RustPython/RustPython.git?rev={revision}#{revision}",
                       "manifest_path": str(repo / "crates/pylib/Cargo.toml")}
            metadata = {"packages": [package], "target_directory": str(root / "target")}
            settings = {"rustpython_revision": revision, "profile": "worker"}
            worker, library = worker_paths(metadata, settings)
            self.assertEqual(library, repo.resolve())
            name = "cbpf-model-worker.exe" if os.name == "nt" else "cbpf-model-worker"
            self.assertEqual(worker, root / "target/worker" / name)
            package["source"] = "registry+https://example.invalid"
            with self.assertRaisesRegex(ValueError, "locked source"):
                worker_paths(metadata, settings)
