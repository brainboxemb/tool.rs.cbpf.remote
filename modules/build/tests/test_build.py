import os
import contextlib
import io
import tempfile
import subprocess
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_build.build import build, performance


class BuildTests(unittest.TestCase):
    def test_ordinary_build_is_one_command(self):
        settings = {"command": ["cargo", "build", "--locked"],
                    "timed_command": ["cargo", "build", "--locked", "--timings"]}
        with patch("cbpf_remote_build.build.measured") as measured:
            build(settings)
        measured.assert_called_once()
        self.assertEqual(measured.call_args.args[1], settings["command"])

    def test_runtime_build_is_one_command(self):
        command = ["cargo", "build", "--locked", "-p", "cbpf-remote",
                   "-p", "cbpf-remote-model-execution", "--features",
                   "cbpf-remote/model-runtime,cbpf-remote-model-execution/model-runtime",
                   "--bin", "cbpf-remote", "--example", "runtime_consumer"]
        with patch("cbpf_remote_build.build.measured") as measured:
            build({"profile": "dev", "target_directory": "debug", "command": command})
        measured.assert_called_once()
        self.assertEqual(measured.call_args.args[1], command)

    def test_performance_restores_source_after_failure(self):
        previous = Path.cwd()
        with tempfile.TemporaryDirectory() as directory:
            try:
                os.chdir(directory)
                source = Path("crates/ui/src/lib.rs")
                source.parent.mkdir(parents=True)
                original = b"fn main() {}\n"
                source.write_bytes(original)
                Path("build-evidence").mkdir()
                first = subprocess.CompletedProcess([], 0, "", "Fresh cbpf-remote-control v0.1.0")
                with contextlib.redirect_stdout(io.StringIO()), patch("cbpf_remote_build.build.measured", side_effect=[first, ValueError("rebuild failed")]):
                    with self.assertRaisesRegex(ValueError, "rebuild failed"):
                        performance({"command": ["cargo", "build"]})
                self.assertEqual(source.read_bytes(), original)
            finally:
                os.chdir(previous)


if __name__ == "__main__":
    unittest.main()
