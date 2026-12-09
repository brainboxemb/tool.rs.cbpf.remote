import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_build.build import build, performance, target_directory


class BuildTests(unittest.TestCase):
    def test_cargo_target_directory_override(self):
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": "/prepared/target"}):
            self.assertEqual(target_directory(), Path("/prepared/target"))
        with patch.dict(os.environ, {}, clear=True):
            self.assertEqual(target_directory(), Path("target"))

    def test_ordinary_build_is_one_command(self):
        settings = {"command": ["cargo", "build", "--locked"],
                    "timed_command": ["cargo", "build", "--locked", "--timings"]}
        with patch("cbpf_remote_build.build.measured") as measured:
            build(settings)
        measured.assert_called_once()
        self.assertEqual(measured.call_args.args[1], settings["command"])

    def test_performance_restores_source_after_failure(self):
        previous = Path.cwd()
        with tempfile.TemporaryDirectory() as directory:
            try:
                os.chdir(directory)
                source = Path("src/main.rs")
                source.parent.mkdir()
                original = b"fn main() {}\n"
                source.write_bytes(original)
                with patch("cbpf_remote_build.build.measured", side_effect=[None, ValueError("rebuild failed")]):
                    with self.assertRaisesRegex(ValueError, "rebuild failed"):
                        performance({"command": ["cargo", "build"]})
                self.assertEqual(source.read_bytes(), original)
            finally:
                os.chdir(previous)


if __name__ == "__main__":
    unittest.main()
