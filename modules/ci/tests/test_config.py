import subprocess
import tomllib
import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_ci.config import matrix, read_config, resolve
from cbpf_remote_ci.event import changed_paths, event_base
from cbpf_remote_ci.__main__ import execute, module_origins


class ConfigTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        # Test the actual project policy rather than a second policy copy.
        project = Path(__file__).resolve().parents[3]
        (self.root / "ci.yml").write_bytes((project / "ci.yml").read_bytes())
        for module in ("ci", "build", "verification"):
            owner = self.root / "modules" / module / "ci.yml"
            owner.parent.mkdir(parents=True)
            owner.write_bytes((project / "modules" / module / "ci.yml").read_bytes())
        self.owner = self.root / "modules/ci/ci.yml"
        self.config = read_config(self.root)
        self.product = ["build", "test", "runtime", "gui", "control"]
        self.focus = ["build", "test", "runtime"]
        self.tooling = self.focus
        self.full = ["build", "performance", "test", "runtime", "gui", "control"]

    def select(self, tasks="[test, build]", modules="[ci, build, verification]", branch="issue/1", platforms="[linux]"):
        (self.root / "build.yml").write_text(
            f"schema: 1\nbranch: {branch}\nmodules: {modules}\ntasks: {tasks}\nplatforms: {platforms}\n",
            encoding="utf-8",
        )

    def hosted(self, paths, branch="issue/1", target="dev", event="pull_request"):
        return resolve(self.root, self.config, branch, target,
                       hosted=True, paths=paths, event=event)

    def test_external_requirements_match_optional_package_metadata(self):
        module = Path(__file__).resolve().parents[1]
        metadata = tomllib.loads((module / "pyproject.toml").read_text(encoding="utf-8"))
        external = [dep for dep in metadata["project"]["dependencies"]
                    if not dep.startswith("cbpf-remote-")]
        self.assertEqual((module / "requirements.txt").read_text(encoding="utf-8").splitlines(), external)

    def test_import_locations_and_hosted_source_requirement(self):
        from types import SimpleNamespace
        def fake_import(name):
            short = name.removeprefix("cbpf_remote_")
            return SimpleNamespace(__file__=str(self.root / "modules" / short / "src" / name / "__init__.py"))
        with patch("cbpf_remote_ci.__main__.importlib.import_module", side_effect=fake_import):
            self.assertEqual(module_origins(self.root, True)["ci"],
                             "modules/ci/src/cbpf_remote_ci/__init__.py")
        with patch("cbpf_remote_ci.__main__.importlib.import_module",
                   return_value=SimpleNamespace(__file__=str(self.root / "installed/__init__.py"))):
            with self.assertRaisesRegex(ValueError, "must run directly"):
                module_origins(self.root, True)

    def test_local_default(self):
        self.assertEqual(resolve(self.root, self.config, "issue/1")["tasks"], ["build", "test"])

    def test_local_explicit_and_full(self):
        self.select("[build, control]")
        self.assertEqual(resolve(self.root, self.config, "issue/1")["tasks"], ["build", "control"])
        self.assertEqual(resolve(self.root, self.config, "issue/1", explicit=["test", "build"])["tasks"],
                         ["build", "test"])
        self.assertEqual(resolve(self.root, self.config, "issue/1", full=True)["tasks"], self.full)

    def test_local_override_not_hosted(self):
        with self.assertRaises(ValueError):
            resolve(self.root, self.config, hosted=True, explicit=["build"])

    def test_missing_paths(self):
        self.assertEqual(self.hosted(None)["tasks"], self.product)

    def test_matching_selection_adds_to_minimum(self):
        self.select("[test, build]")
        result = self.hosted(["crates/ui/src/lib.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "gui"])
        self.select("[build, control]")
        self.assertEqual(self.hosted(["crates/ui/src/lib.rs"])["tasks"], ["build", "test", "gui", "control"])

    def test_stale_selection(self):
        self.select(tasks="[unknown]")
        result = self.hosted(["crates/ui/src/lib.rs"], branch="issue/2")
        self.assertEqual(result["tasks"], ["build", "test", "gui"])
        self.assertIn("stale", result["reason"])

    def test_dev_ignores_selection(self):
        self.select("[build, gui, performance]", branch="dev")
        self.assertEqual(self.hosted(["crates/control/src/lib.rs"], branch="dev",
                                     target="", event="push")["tasks"], ["build", "test"])

    def test_main_promotion_and_manual(self):
        self.select("[build]")
        self.assertEqual(self.hosted(["docs/plan.md"], target="main")["tasks"], self.full)
        self.assertEqual(self.hosted(["crates/control/src/lib.rs"], branch="main",
                                     target="", event="push")["tasks"], self.full)
        self.assertEqual(self.hosted(None, event="workflow_dispatch")["tasks"], self.full)

    def test_docs_only(self):
        for branch in ("issue/1", "dev", "main"):
            result = self.hosted(["docs/plan.md", "AGENTS.md"], branch=branch, target="", event="push")
            self.assertEqual(result["tasks"], [])
            self.assertFalse(result["module_tests"])
        self.select("[]")
        result = self.hosted(["docs/plan.md", "build.yml"])
        self.assertEqual(result["tasks"], [])
        self.assertTrue(result["module_tests"])

    def test_docs_explicit_work(self):
        self.select("[build, test]")
        self.assertEqual(self.hosted(["docs/plan.md"])["tasks"], ["build", "test"])

    def test_selection_only(self):
        result = self.hosted(["build.yml"])
        self.assertEqual(result["tasks"], [])
        self.assertTrue(result["module_tests"])

    def test_known_paths(self):
        for path, tasks in (
            ("crates/ui/src/window.rs", ["build", "test", "gui"]),
            ("crates/control/src/lib.rs", ["build", "test"]),
            ("crates/core/src/connection/worker.rs", self.focus),
            ("apps/remote/tests/hello.rs", ["build", "test", "runtime", "gui"]),
            ("src/main.rs", self.product),
            ("apps/remote/src/main.rs", ["build", "test", "runtime", "gui"]),
            ("unknown.txt", self.product),
            ("Cargo.lock", self.focus),
            ("modules/ci/src/cbpf_remote_ci/config.py", self.tooling),
            (".github/workflows/ci.yml", self.tooling),
        ):
            with self.subTest(path=path):
                self.assertEqual(self.hosted([path])["tasks"], tasks)

    def test_mixed_paths(self):
        self.assertEqual(self.hosted(["docs/plan.md", "crates/ui/src/lib.rs", "crates/control/src/lib.rs"])["tasks"],
                         ["build", "test", "gui"])
        self.assertEqual(self.hosted(["docs/plan.md", "ci.yml"])["tasks"], self.tooling)

    def test_invalid_tasks(self):
        for tasks in ("[unknown]", "[build, build]", "[test]", "build"):
            with self.subTest(tasks=tasks), self.assertRaises(ValueError):
                self.select(tasks=tasks)
                self.hosted(["docs/plan.md"])

    def test_unknown_module(self):
        self.select(modules="[unknown]")
        with self.assertRaises(ValueError):
            self.hosted(["docs/plan.md"])

    def test_platform_scope(self):
        for path in ("crates/control/src/lib.rs", "crates/core/src/connection.rs", "crates/ui/src/lib.rs", "crates/model-execution/src/runtime.rs"):
            result = self.hosted([path])
            self.assertEqual(result["platforms"], ["linux"])
            self.assertNotIn("control", result["tasks"])
            self.assertNotIn("performance", result["tasks"])
            self.assertEqual([r["platform"] for r in matrix(self.config, result)], ["linux"])
        for path in ("crates/ui/src/windows.rs", "apps/remote/src/platform/windows.rs", "unknown.txt"):
            self.assertEqual(self.hosted([path])["platforms"], ["linux", "windows"])
        self.assertEqual(self.hosted(None)["platforms"], ["linux", "windows"])
        self.assertEqual(self.hosted(["docs/plan.md"], target="main")["platforms"], ["linux", "windows"])
        self.assertEqual(self.hosted(None, event="workflow_dispatch")["platforms"], ["linux", "windows"])

    def test_runtime_scope(self):
        result = self.hosted(["crates/model-execution/examples/runtime_consumer.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "runtime"])
        self.assertEqual(result["platforms"], ["linux"])
        self.assertIn("runtime", self.hosted(["crates/core/src/connection.rs"])["tasks"])
        self.select("[build, test, runtime]")
        self.assertEqual(self.hosted(["crates/core/src/connection.rs"])["tasks"], ["build", "test", "runtime"])

    def test_selected_configuration_and_runner_binary(self):
        ordinary = resolve(self.root, self.config, "issue/1", explicit=["build", "test"])
        # A local plan has no hosted runner matrix; use its selected configuration
        # with an explicit Linux runner to test the artifact path.
        ordinary["platforms"] = ["linux"]
        self.assertEqual(ordinary["configuration"], "ordinary")
        self.assertEqual(matrix(self.config, ordinary)[0]["binary"], "target/debug/cbpf-remote")
        runtime = self.hosted(["crates/ui/src/lib.rs"])
        self.assertEqual(runtime["configuration"], "runtime")
        self.assertEqual(matrix(self.config, runtime)[0]["binary"], "target/debug/cbpf-remote")
        self.assertEqual(matrix(self.config, runtime)[0]["configuration"], "runtime")
        self.assertEqual(matrix(self.config, runtime)[0]["profile"], "dev")
        self.assertEqual(matrix(self.config, runtime)[0]["target_directory"], "debug")

    def test_ui_build_configuration_without_guest_execution(self):
        result = self.hosted(["crates/ui/src/lib.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "gui"])
        self.assertEqual(result["configuration"], "runtime")
        self.assertEqual(self.hosted(["examples/model.py"])["tasks"], ["build", "test", "gui"])
        self.assertEqual(self.hosted(["crates/control/src/windows.rs"])["platforms"], ["linux", "windows"])
        control = self.hosted(["crates/control/src/lib.rs"])
        self.assertEqual(control["tasks"], ["build", "test"])
        self.assertEqual(control["configuration"], "runtime")
        self.assertIn("runtime", self.hosted(["crates/model-execution/src/runtime.rs"])["tasks"])

    def test_build_infrastructure_dev_integration_is_full(self):
        for path in ("ci.yml", "crates/control/Cargo.toml", "rust-toolchain.toml"):
            with self.subTest(path=path):
                result = self.hosted([path], branch="dev", target="", event="push")
                self.assertEqual(result["tasks"], self.full)
                self.assertEqual(result["platforms"], ["linux", "windows"])

    def test_explicit_control_and_windows(self):
        self.select("[build, test, control]", platforms="[windows]")
        result = self.hosted(["crates/core/src/connection.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "runtime", "control"])
        self.assertEqual(result["platforms"], ["linux", "windows"])
        self.select("[build, test]", platforms="[linux]")
        self.assertEqual(self.hosted(["crates/ui/src/windows.rs"])["platforms"], ["linux", "windows"])

    def test_invalid_platform_selection(self):
        for platforms in ("[]", "[macos]", "[linux, linux]", "linux"):
            with self.subTest(platforms=platforms), self.assertRaises(ValueError):
                self.select(platforms=platforms)
                self.hosted(["crates/core/src/connection.rs"])

    def test_docs_only_no_runner_matrix(self):
        result = self.hosted(["docs/plan.md"])
        self.assertEqual(matrix(self.config, result), [])
        self.assertFalse(result["module_tests"])
        selection = self.hosted(["build.yml"])
        self.assertEqual([r["platform"] for r in matrix(self.config, selection)], ["linux"])
        self.assertTrue(selection["module_tests"])

    def test_each_module_has_unique_task_ownership(self):
        for module in ("build", "verification"):
            path = self.root / "modules" / module / "ci.yml"
            original = path.read_text(encoding="utf-8")
            path.write_text(original.replace("tasks:", "other:"), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "task ownership"):
                read_config(self.root)
            path.write_text(original, encoding="utf-8")
        read_config(self.root)

    def test_module_metadata(self):
        self.owner.write_text("schema: 1\nid: wrong\nkind: python\n", encoding="utf-8")
        with self.assertRaises(ValueError):
            read_config(self.root)



class EventTests(unittest.TestCase):
    def test_event_base(self):
        self.assertEqual(event_base("pull_request", {"pull_request": {"base": {"sha": "base"}}}), "base")
        self.assertEqual(event_base("push", {"before": "old"}), "old")
        self.assertIsNone(event_base("workflow_dispatch", {}))

    def test_missing_base(self):
        self.assertIsNone(changed_paths("0" * 40, "head"))
        self.assertIsNone(changed_paths(None, "head"))
        with patch("cbpf_remote_ci.event.git", side_effect=subprocess.CalledProcessError(1, ["git"])):
            self.assertIsNone(changed_paths("a" * 40, "head"))

    def test_real_git_diff_includes_renamed_source(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            def git(*args):
                return subprocess.check_output(["git", "-C", directory, *args], stderr=subprocess.DEVNULL)
            git("init")
            git("config", "user.name", "CI Test")
            git("config", "user.email", "test@example.invalid")
            git("config", "commit.gpgsign", "false")
            (root / "src").mkdir()
            (root / "docs").mkdir()
            (root / "src/main.rs").write_text("code", encoding="utf-8")
            git("add", ".")
            git("commit", "-m", "base")
            base = git("rev-parse", "HEAD").decode().strip()
            (root / "src/main.rs").rename(root / "docs/main.md")
            git("add", "-A")
            git("commit", "-m", "move")
            head = git("rev-parse", "HEAD").decode().strip()
            with patch("cbpf_remote_ci.event.git", side_effect=git):
                self.assertEqual(set(changed_paths(base, head)), {"src/main.rs", "docs/main.md"})


class ExecutionTests(unittest.TestCase):
    def setUp(self):
        # Deliberate negative tests are not product failures or real timings.
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.enterContext(contextlib.redirect_stderr(io.StringIO()))

    tasks = ["build", "test", "gui", "control", "performance"]

    def test_docs_only_runs_nothing(self):
        result = execute([], self.tasks, {})
        self.assertTrue(all(row["status"] == "skipped" for row in result.values()))

    def test_failed_build_blocks_dependents(self):
        def fail():
            raise ValueError("compile error")
        result = execute(["build", "test", "gui"], self.tasks, {"build": fail})
        self.assertEqual(result["build"]["status"], "failed")
        self.assertEqual(result["test"]["status"], "blocked")
        self.assertEqual(result["gui"]["status"], "blocked")
        self.assertEqual(result["control"]["status"], "skipped")

    def test_independent_checks_continue(self):
        def fail():
            raise ValueError("test error")
        calls = []
        result = execute(["build", "test", "control"], self.tasks,
                         {"build": lambda: calls.append("build"), "test": fail,
                          "control": lambda: calls.append("control")})
        self.assertEqual(calls, ["build", "control"])
        self.assertEqual(result["test"]["status"], "failed")
        self.assertEqual(result["control"]["status"], "passed")

    def test_failed_performance_blocks_executable_checks(self):
        def fail():
            raise ValueError("restored build failed")
        result = execute(["build", "performance", "test", "gui"], self.tasks,
                         {"build": lambda: None, "performance": fail})
        self.assertEqual(result["performance"]["status"], "failed")
        self.assertEqual(result["test"]["status"], "blocked")
        self.assertEqual(result["gui"]["status"], "blocked")

    def test_failed_module_tests_block_build(self):
        def fail():
            raise ValueError("resolver failure")
        result = execute(["build"], self.tasks, {}, module_tests=fail)
        self.assertEqual(result["module_tests"]["status"], "failed")
        self.assertEqual(result["build"]["status"], "blocked")



if __name__ == "__main__":
    unittest.main()
