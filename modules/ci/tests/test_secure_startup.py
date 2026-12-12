"""The isolated engine runner must not depend on the Standard GUI verifier."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import textwrap
import unittest


class SecureStartupTests(unittest.TestCase):
    def test_secure_task_owner_does_not_import_gui(self):
        project = Path(__file__).resolve().parents[3]
        env = dict(os.environ)
        env.pop("GITHUB_STEP_SUMMARY", None)
        env["PYTHONPATH"] = os.pathsep.join(str(project / "modules" / module / "src")
                                          for module in ("build", "verification", "ci"))
        with tempfile.TemporaryDirectory() as directory:
            result = subprocess.run(
                [sys.executable, "-c", textwrap.dedent("""
                    import json
                    from pathlib import Path
                    import sys
                    from unittest.mock import patch

                    # A clean interpreter: reject GUI imports, including indirect imports.
                    sys.modules["cbpf_remote_verification.gui"] = None
                    sys.modules["cbpf_remote_verification.license_evidence"] = None
                    stale = Path("evidence/license-evidence")
                    stale.mkdir(parents=True)
                    (stale / "inventory.json").write_text("stale", encoding="utf-8")
                    from cbpf_remote_ci import __main__ as ci

                    source = Path("vendor/cbpf").resolve()
                    (source / "src/cbpf").mkdir(parents=True)
                    (source / "src/cbpf/__init__.py").write_text("", encoding="utf-8")
                    revision = "a" * 40
                    # Deliberately omit Mesa. The engine needs only CBPF and the desktop.
                    config = {"tasks": ["build", "test", "gui", "control", "wasm"],
                              "modules": ["build", "verification", "ci"],
                              "dependencies": {"cbpf": {"revision": revision},
                                               "solidcraft": {"linux": {}, "windows": {}}}}
                    resolved = {"tasks": ["wasm"], "platforms": [], "module_tests": False,
                                "prepared_image": "", "manual_scope": None}

                    def command_output(args, **kwargs):
                        if args[-1] == "HEAD":
                            return revision + "\\n"
                        if args[-1] == "--show-current":
                            return "test-secure\\n"
                        if args[-1] == "--porcelain":
                            return ""
                        if args == ["rustc", "--version"]:
                            return "rustc test\\n"
                        raise AssertionError(args)

                    with patch.object(sys, "argv", ["ci", "--tasks", "wasm"]), \\
                         patch.object(ci, "EVIDENCE", Path("evidence")), \\
                         patch.object(ci, "read_config", return_value=config), \\
                         patch.object(ci, "resolve", return_value=resolved), \\
                         patch.object(ci.platform, "platform", return_value="test-platform"), \\
                         patch.object(ci.platform, "python_version", return_value="3.12.0"), \\
                         patch.object(ci.subprocess, "check_output", side_effect=command_output), \\
                         patch.object(ci, "wasm_validation") as validation, \\
                         patch.object(ci, "wasm_control") as control:
                        ci.main()
                        validation.assert_called_once_with(source, revision)
                        control.assert_called_once_with(
                            ci.control_settings(config["dependencies"]["solidcraft"]), False, source)
                    plan = json.loads(Path("evidence/build-plan.json").read_text())
                    results = json.loads(Path("evidence/task-results.json").read_text())
                    assert plan["track"] == "secure-engine" and plan["tasks"] == ["wasm"], plan
                    assert results["wasm"]["status"] == "passed", results
                    assert results["gui"]["status"] == "skipped", results
                    assert sys.modules["cbpf_remote_verification.gui"] is None
                    assert sys.modules["cbpf_remote_verification.license_evidence"] is None
                    assert not stale.exists()
                """)],
                cwd=directory, env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
