"""Inventory is owned by the exact successful Standard build."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import textwrap
import unittest


class LicenseStartupTests(unittest.TestCase):
    def test_build_only_and_restored_performance_own_inventory(self):
        project = Path(__file__).resolve().parents[3]
        env = dict(os.environ)
        env.pop("GITHUB_STEP_SUMMARY", None)
        env["PYTHONPATH"] = os.pathsep.join(str(project / "modules" / module / "src")
                                          for module in ("build", "verification", "ci"))
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                [sys.executable, "-c", textwrap.dedent("""
                    import os
                    from pathlib import Path
                    import sys
                    from unittest.mock import patch
                    from cbpf_remote_ci import __main__ as ci

                    source = Path("vendor/cbpf").resolve()
                    (source / "src/cbpf").mkdir(parents=True)
                    (source / "src/cbpf/__init__.py").write_text("", encoding="utf-8")
                    revision = "a" * 40
                    config = {"tasks": ["build", "test", "gui", "control", "wasm", "performance"],
                              "modules": ["build", "verification", "ci"],
                              "dependencies": {"cbpf": {"revision": revision},
                                               "solidcraft": {"linux": {}, "windows": {}}}}
                    evidence = Path("evidence")
                    binary = (Path("target") / "debug" /
                              ("cbpf-remote.exe" if os.name == "nt" else "cbpf-remote")).resolve()

                    def command_output(args, **kwargs):
                        if args[-1] == "HEAD":
                            return revision + "\\n"
                        if args[-1] == "--show-current":
                            return "test-standard\\n"
                        if args[-1] == "--porcelain":
                            return ""
                        if args == ["rustc", "--version"]:
                            return "rustc test\\n"
                        raise AssertionError(args)

                    for tasks in (["build"], ["build", "performance", "test"]):
                        stale = evidence / "license-evidence"
                        stale.mkdir(parents=True)
                        (stale / "inventory.json").write_text("stale", encoding="utf-8")
                        observed = []
                        resolved = {"tasks": tasks, "platforms": [], "module_tests": False,
                                    "prepared_image": "", "manual_scope": None}

                        def compile_product(benchmark):
                            assert not stale.exists()
                            observed.append(("build", benchmark))

                        def collect(compiler, executable):
                            assert executable == binary
                            observed.append(("inventory", compiler.name))

                        with patch.object(sys, "argv", ["ci", "--tasks", ",".join(tasks)]), \\
                             patch.object(ci, "EVIDENCE", evidence), \\
                             patch.object(ci, "target_directory", return_value=Path("target")), \\
                             patch.object(ci, "read_config", return_value=config), \\
                             patch.object(ci, "resolve", return_value=resolved), \\
                             patch.object(ci.platform, "platform", return_value="test-platform"), \\
                             patch.object(ci.platform, "python_version", return_value="3.12.0"), \\
                             patch.object(ci.subprocess, "check_output", side_effect=command_output), \\
                             patch.object(ci, "verify_reference", return_value=revision), \\
                             patch.object(ci, "build", side_effect=compile_product), \\
                             patch.object(ci, "performance", side_effect=lambda: observed.append(("performance",))), \\
                             patch.object(ci, "collect_standard_inventory", side_effect=collect), \\
                             patch.object(ci, "test", side_effect=lambda *args: observed.append(("test",))):
                            ci.main()
                        expected = ([("build", False), ("inventory", "build-compiler.json")]
                                    if tasks == ["build"] else
                                    [("build", True), ("performance",),
                                     ("inventory", "restored-compiler.json"), ("test",)])
                        assert observed == expected, observed
                """)],
                cwd=directory, env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
