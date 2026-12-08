import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from buildctl.build import build, package_names, performance
from buildctl.config import read_config, resolve
from buildctl.event import changed_paths, event_base
from buildctl.__main__ import execute


class ConfigTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        # Test the actual project policy rather than a second policy copy.
        project = Path(__file__).resolve().parents[3]
        (self.root / "ci.yml").write_bytes((project / "ci.yml").read_bytes())
        self.owner = self.root / "modules/ci/ci.yml"
        self.owner.parent.mkdir(parents=True)
        self.owner.write_bytes((project / "modules/ci/ci.yml").read_bytes())
        self.config = read_config(self.root)
        self.product = ["build", "test", "gui", "control"]
        self.full = self.product + ["performance"]

    def select(self, tasks="[test, build]", modules="[ci]", branch="issue/1"):
        (self.root / "build.yml").write_text(
            f"schema: 1\nbranch: {branch}\nmodules: {modules}\ntasks: {tasks}\n",
            encoding="utf-8",
        )

    def hosted(self, paths, branch="issue/1", target="dev", event="pull_request"):
        return resolve(self.root, self.config, branch, target,
                       hosted=True, paths=paths, event=event)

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
        result = self.hosted(["src/solidcraft.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "control"])
        self.select("[gui, build]")
        self.assertEqual(self.hosted(["src/solidcraft.rs"])["tasks"], self.product)

    def test_stale_selection(self):
        self.select(tasks="[unknown]")
        result = self.hosted(["src/gui.rs"], branch="issue/2")
        self.assertEqual(result["tasks"], ["build", "test", "gui"])
        self.assertIn("stale", result["reason"])

    def test_dev_ignores_selection(self):
        self.select("[build, gui, performance]", branch="dev")
        self.assertEqual(self.hosted(["src/solidcraft.rs"], branch="dev",
                                     target="", event="push")["tasks"], ["build", "test", "control"])

    def test_main_promotion_and_manual(self):
        self.select("[build]")
        self.assertEqual(self.hosted(["docs/plan.md"], target="main")["tasks"], self.full)
        self.assertEqual(self.hosted(["src/solidcraft.rs"], branch="main",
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
            ("src/gui/window.rs", ["build", "test", "gui"]),
            ("src/solidcraft.rs", ["build", "test", "control"]),
            ("src/connection/worker.rs", ["build", "test", "control"]),
            ("tests/hello.rs", ["build", "test"]),
            ("src/main.rs", self.product),
            ("unknown.txt", self.product),
            ("Cargo.lock", self.full),
            ("modules/ci/src/buildctl/config.py", self.full),
            (".github/workflows/ci.yml", self.full),
        ):
            with self.subTest(path=path):
                self.assertEqual(self.hosted([path])["tasks"], tasks)

    def test_mixed_paths(self):
        self.assertEqual(self.hosted(["docs/plan.md", "src/gui.rs", "src/solidcraft.rs"])["tasks"],
                         self.product)
        self.assertEqual(self.hosted(["docs/plan.md", "ci.yml"])["tasks"], self.full)

    def test_invalid_tasks(self):
        for tasks in ("[unknown]", "[build, build]", "[test]", "build"):
            with self.subTest(tasks=tasks), self.assertRaises(ValueError):
                self.select(tasks=tasks)
                self.hosted(["docs/plan.md"])

    def test_unknown_module(self):
        self.select(modules="[unknown]")
        with self.assertRaises(ValueError):
            self.hosted(["docs/plan.md"])

    def test_module_metadata(self):
        self.owner.write_text("schema: 1\nid: wrong\nkind: python\n", encoding="utf-8")
        with self.assertRaises(ValueError):
            read_config(self.root)

    def test_package_count(self):
        self.assertEqual(package_names("app v0.1.0\nlib v1.0.0\nlib v1.0.0 (*)\n"),
                         {"app v0.1.0", "lib v1.0.0"})


class EventTests(unittest.TestCase):
    def test_event_base(self):
        self.assertEqual(event_base("pull_request", {"pull_request": {"base": {"sha": "base"}}}), "base")
        self.assertEqual(event_base("push", {"before": "old"}), "old")
        self.assertIsNone(event_base("workflow_dispatch", {}))

    def test_missing_base(self):
        self.assertIsNone(changed_paths("0" * 40, "head"))
        self.assertIsNone(changed_paths(None, "head"))
        with patch("buildctl.event.git", side_effect=subprocess.CalledProcessError(1, ["git"])):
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
            with patch("buildctl.event.git", side_effect=git):
                self.assertEqual(set(changed_paths(base, head)), {"src/main.rs", "docs/main.md"})


class ExecutionTests(unittest.TestCase):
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

    def test_failed_module_tests_block_build(self):
        def fail():
            raise ValueError("resolver failure")
        result = execute(["build"], self.tasks, {}, module_tests=fail)
        self.assertEqual(result["module_tests"]["status"], "failed")
        self.assertEqual(result["build"]["status"], "blocked")

    def test_ordinary_build_is_one_command(self):
        settings = {"command": ["cargo", "build", "--locked"],
                    "timed_command": ["cargo", "build", "--locked", "--timings"]}
        with patch("buildctl.build.measured") as measured:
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
                with patch("buildctl.build.measured", side_effect=[None, ValueError("rebuild failed")]):
                    with self.assertRaisesRegex(ValueError, "rebuild failed"):
                        performance({"command": ["cargo", "build"]})
                self.assertEqual(source.read_bytes(), original)
            finally:
                os.chdir(previous)


if __name__ == "__main__":
    unittest.main()
