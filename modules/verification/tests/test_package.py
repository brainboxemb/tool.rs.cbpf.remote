import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_verification.package import transport, verify_package


class PackageTests(unittest.TestCase):
    def test_transport_randomness_graph_is_platform_specific(self):
        for platform, expected in (("nt", {"getrandom", "cfg-if"}),
                                   ("posix", {"getrandom", "cfg-if", "libc"})):
            with patch("cbpf_remote_verification.package.os.name", platform), \
                    patch("cbpf_remote_verification.package.verify_package") as verify:
                transport(True)
                settings = verify.call_args.args[0]
                self.assertEqual(set(settings["allowed_packages"]),
                                 {"cbpf-remote-control", "serde_json", "serde_core",
                                  "itoa", "memchr", "zmij"} | expected)


    def test_transport_no_python_or_app_dependency(self):
        settings = {
            "package": "fixture",
            "allowed_packages": ["fixture", "serde_json"],
            "command": ["cargo", "test", "--locked", "-p", "fixture"],
        }
        with tempfile.TemporaryDirectory() as directory:
            with patch("cbpf_remote_verification.package.EVIDENCE", Path(directory)), \
                    patch("cbpf_remote_verification.package.subprocess.check_output",
                          return_value="fixture v0.1.0\nserde_json v1.0.154\n") as graph, \
                    patch("cbpf_remote_verification.package.measured") as measure, \
                    patch("cbpf_remote_verification.package.subprocess.run") as git:
                verify_package(settings, True, name="transport", source="crates/control")
                self.assertIn("fixture", graph.call_args.args[0])
                self.assertEqual(measure.call_args.args[1], settings["command"])
                self.assertIsNone(measure.call_args.kwargs["env"])
                self.assertIn("crates/control", git.call_args.args[0])
                self.assertTrue((Path(directory) / "transport-cargo-tree.txt").exists())
            with patch("cbpf_remote_verification.package.EVIDENCE", Path(directory)), \
                    patch("cbpf_remote_verification.package.subprocess.check_output",
                          return_value="fixture v0.1.0\neframe v0.37.0\n"), \
                    patch("cbpf_remote_verification.package.measured") as measure:
                with self.assertRaisesRegex(ValueError, "dependency graph"):
                    verify_package(settings, False, name="transport", source="crates/control")
                measure.assert_not_called()


if __name__ == "__main__":
    unittest.main()
