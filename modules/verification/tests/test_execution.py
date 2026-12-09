import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_verification.execution import execution, cbpf_source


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
        with patch("cbpf_remote_verification.package.EVIDENCE", self.evidence), \
                patch("cbpf_remote_verification.package.subprocess.check_output",
                      return_value=tree) as graph, \
                patch("cbpf_remote_verification.package.measured") as measure:
            execution(self.settings, False)
        self.assertIn("-p", graph.call_args.args[0])
        self.assertIn("fixture", graph.call_args.args[0])
        self.assertEqual(measure.call_args.args[1], self.settings["command"])
        self.assertEqual(measure.call_args.kwargs["env"]["CBPF_TEST_PYTHON"], sys.executable)
        self.assertEqual((self.evidence / "execution-cargo-tree.txt").read_text(), tree)

    def test_unexpected_dependency_blocks_execution(self):
        with patch("cbpf_remote_verification.package.EVIDENCE", self.evidence), \
                patch("cbpf_remote_verification.package.subprocess.check_output",
                      return_value="fixture v0.1.0\neframe v0.37.0\n"), \
                patch("cbpf_remote_verification.package.measured") as measure:
            with self.assertRaisesRegex(ValueError, "dependency graph"):
                execution(self.settings, False)
        measure.assert_not_called()


    def test_explicit_source_verification_checks_pin_and_runs_only_package(self):
        settings = {**self.settings, "repository": "https://example.invalid/repo.git",
                    "revision": "a" * 40}
        with patch("cbpf_remote_verification.execution.measured") as checkout, \
                patch("cbpf_remote_verification.execution.subprocess.check_output",
                      return_value=settings["revision"] + "\n"), \
                patch("cbpf_remote_verification.execution.verify_package") as verify:
            cbpf_source(settings, True)
            self.assertEqual(checkout.call_count, 3)
            self.assertIn(settings["revision"], checkout.call_args_list[1].args[1])
            self.assertEqual(verify.call_args.kwargs["name"], "cbpf-source")
            self.assertEqual(verify.call_args.kwargs["env"]["CBPF_TEST_PYTHON"], sys.executable)
            self.assertIn("CBPF_TEST_SOURCE", verify.call_args.kwargs["env"])

    def test_wrong_source_pin_blocks_execution(self):
        settings = {**self.settings, "repository": "https://example.invalid/repo.git",
                    "revision": "a" * 40}
        with patch("cbpf_remote_verification.execution.measured"), \
                patch("cbpf_remote_verification.execution.subprocess.check_output",
                      return_value="b" * 40), \
                patch("cbpf_remote_verification.execution.verify_package") as verify:
            with self.assertRaisesRegex(ValueError, "source revision"):
                cbpf_source(settings, True)
            verify.assert_not_called()


    def test_existing_checkout_is_reused_without_fetch(self):
        with patch("cbpf_remote_verification.execution.measured") as checkout, \
                patch("cbpf_remote_verification.execution.verify_package") as verify:
            cbpf_source(self.settings, False, self.evidence)
            checkout.assert_not_called()
            self.assertEqual(verify.call_args.kwargs["env"]["CBPF_TEST_SOURCE"], str(self.evidence))


if __name__ == "__main__":
    unittest.main()
