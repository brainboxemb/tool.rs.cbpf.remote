import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_verification.execution import execution


class ExecutionTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.evidence = Path(temporary.name)
        self.settings = {
            "package": "fixture",
            "allowed_packages": ["fixture", "serde_json"],
            "command": ["cargo", "test", "--locked", "-p", "fixture"],
        }

    def test_independent_package_command(self):
        tree = "fixture v0.1.0\nserde_json v1.0.154\n"
        with patch("cbpf_remote_verification.execution.EVIDENCE", self.evidence), \
                patch("cbpf_remote_verification.execution.subprocess.check_output",
                      return_value=tree) as graph, \
                patch("cbpf_remote_verification.execution.measured") as measure:
            execution(self.settings, False)
        self.assertIn("-p", graph.call_args.args[0])
        self.assertIn("fixture", graph.call_args.args[0])
        self.assertEqual(measure.call_args.args[1], self.settings["command"])
        self.assertEqual(measure.call_args.kwargs["env"]["CBPF_TEST_PYTHON"], sys.executable)
        self.assertEqual((self.evidence / "execution-cargo-tree.txt").read_text(), tree)

    def test_unexpected_dependency_blocks_execution(self):
        with patch("cbpf_remote_verification.execution.EVIDENCE", self.evidence), \
                patch("cbpf_remote_verification.execution.subprocess.check_output",
                      return_value="fixture v0.1.0\neframe v0.37.0\n"), \
                patch("cbpf_remote_verification.execution.measured") as measure:
            with self.assertRaisesRegex(ValueError, "dependency graph"):
                execution(self.settings, False)
        measure.assert_not_called()


if __name__ == "__main__":
    unittest.main()
