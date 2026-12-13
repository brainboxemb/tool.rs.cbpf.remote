import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_ci.config import full_test_scope, matrix, read_config, resolve, track_tasks
from cbpf_remote_ci.event import changed_paths, event_base, dispatch_scope
from cbpf_remote_ci.__main__ import execute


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
        self.product = ["build", "test", "transport", "execution", "cbpf-source", "gui", "control", "wasm"]
        self.full = self.product + ["performance"]

    def select(self, tasks="[test, build]", modules="[ci, build, verification]", branch="issue/1", platforms="[linux]"):
        (self.root / "build.yml").write_text(
            f"schema: 1\nbranch: {branch}\nmodules: {modules}\ntasks: {tasks}\nplatforms: {platforms}\n",
            encoding="utf-8",
        )

    def hosted(self, paths, branch="issue/1", target="dev", event="pull_request", manual_scope=None):
        return resolve(self.root, self.config, branch, target,
                       hosted=True, paths=paths, event=event, manual_scope=manual_scope)

    def test_local_default(self):
        self.assertEqual(resolve(self.root, self.config, "issue/1")["tasks"], ["build", "test", "transport"])

    def test_local_explicit_and_full(self):
        self.select("[build, control]")
        self.assertEqual(resolve(self.root, self.config, "issue/1")["tasks"], ["build", "control"])
        self.assertEqual(resolve(self.root, self.config, "issue/1", explicit=["test", "build"])["tasks"],
                         ["build", "test"])
        self.assertEqual(resolve(self.root, self.config, "issue/1", full=True)["tasks"], track_tasks(self.full, "standard"))

    def test_local_override_not_hosted(self):
        with self.assertRaises(ValueError):
            resolve(self.root, self.config, hosted=True, explicit=["build"])

    def test_missing_paths(self):
        self.assertEqual(self.hosted(None)["tasks"], self.product)

    def test_matching_selection_adds_to_minimum(self):
        self.select("[test, build]")
        result = self.hosted(["src/gui.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "gui"])
        self.select("[build, control]")
        self.assertEqual(self.hosted(["src/gui.rs"])["tasks"], ["build", "test", "gui", "control"])

    def test_stale_selection(self):
        self.select(tasks="[unknown]")
        result = self.hosted(["src/gui.rs"], branch="issue/2")
        self.assertEqual(result["tasks"], ["build", "test", "gui"])
        self.assertIn("stale", result["reason"])

    def test_dev_ignores_selection(self):
        self.select("[build, gui, performance]", branch="dev")
        self.assertEqual(self.hosted(["src/solidcraft.rs"], branch="dev",
                                     target="", event="push")["tasks"], ["build", "test"])

    def test_stable_affected_tracks(self):
        standard = track_tasks(self.product, "standard")
        for branch, target, event in (("dev", "main", "pull_request"), ("main", "", "push")):
            for paths, expected, tracks in (
                (["src/gui/window.rs"], standard, ["standard"]),
                (["src/project/mod.rs"], standard, ["standard"]),
                (["crates/model-guest/src/lib.rs"], ["wasm"], ["secure-engine"]),
                (["crates/model-execution/src/wasm.rs"], ["wasm"], ["secure-engine"]),
                (["crates/control/src/lib.rs"], self.product, ["standard", "secure-engine"]),
                (["crates/model-execution/src/strict_json.rs"], self.product, ["standard", "secure-engine"]),
                (["crates/model-execution/src/model_validation.rs"], self.product, ["standard", "secure-engine"]),
                (["src/gui/window.rs", "crates/model-guest/src/lib.rs"], self.product, ["standard", "secure-engine"]),
                (["Cargo.lock"], self.product, ["standard", "secure-engine"]),
                (None, self.product, ["standard", "secure-engine"]),
            ):
                with self.subTest(paths=paths, event=event):
                    result = self.hosted(paths, branch=branch, target=target, event=event)
                    self.assertEqual(result["tasks"], expected)
                    self.assertEqual(result["platforms"], ["linux", "windows"])
                    rows = matrix(self.config, result)
                    self.assertEqual([(r["track"], r["platform"]) for r in rows],
                                     [(track, platform) for track in tracks for platform in ("linux", "windows")])
                    self.assertTrue(all(bool(r["binary"]) == (r["track"] == "standard") for r in rows))
            for paths, tests in ((["docs/plan.md"], False), (["modules/ci/tests/test_config.py"], True)):
                result = self.hosted(paths, branch=branch, target=target, event=event)
                self.assertEqual(result["tasks"], [])
                self.assertEqual(result["module_tests"], tests)
                self.assertEqual(len(matrix(self.config, result)), int(tests))

    def test_gui_verifier_is_standard_only(self):
        gui = "modules/verification/src/cbpf_remote_verification/gui.py"
        guest = "crates/model-guest/src/lib.rs"
        for branch, target, event in (("issue/1", "dev", "pull_request"),
                                      ("dev", "", "push"),
                                      ("dev", "main", "pull_request"),
                                      ("main", "", "push")):
            with self.subTest(branch=branch, target=target, event=event):
                result = self.hosted([gui], branch=branch, target=target, event=event)
                expected = (track_tasks(self.product, "standard") if target == "main" or branch == "main"
                            else ["build", "test", "gui", "control"])
                self.assertEqual(result["tasks"], expected)
                self.assertEqual([(row["track"], row["platform"]) for row in matrix(self.config, result)],
                                 [("standard", "linux"), ("standard", "windows")])
                combined = self.hosted([gui, guest], branch=branch, target=target, event=event)
                self.assertIn("wasm", combined["tasks"])
                self.assertEqual({row["track"] for row in matrix(self.config, combined)},
                                 {"standard", "secure-engine"})

    def test_manual_scopes_ignore_temporary_selection(self):
        self.select("[wasm, build, performance]", platforms="[linux]")
        standard = track_tasks(self.product, "standard")
        for scope, tasks, tracks in (
            ("standard", standard, ["standard"]),
            ("secure-engine", ["wasm"], ["secure-engine"]),
            ("all", self.product, ["standard", "secure-engine"]),
            ("performance", track_tasks(self.full, "standard"), ["standard"]),
        ):
            with self.subTest(scope=scope):
                result = self.hosted(None, event="workflow_dispatch", manual_scope=scope)
                self.assertEqual(result["tasks"], tasks)
                self.assertEqual(result["manual_scope"], scope)
                self.assertEqual(result["platforms"], ["linux", "windows"])
                self.assertEqual([r["track"] for r in matrix(self.config, result)],
                                 [track for track in tracks for _ in range(2)])
        for scope in (None, "", "unknown", ["standard"]):
            with self.assertRaises(ValueError):
                self.hosted(None, event="workflow_dispatch", manual_scope=scope)
        with self.assertRaises(ValueError):
            self.hosted(["src/main.rs"], manual_scope="standard")

    def test_full_scope_evidence_does_not_require_performance(self):
        standard = track_tasks(self.product, "standard")
        self.assertTrue(full_test_scope(self.full, standard, "standard"))
        self.assertFalse(full_test_scope(self.full, standard))
        self.assertTrue(full_test_scope(self.full, ["wasm"], "secure-engine"))
        self.assertFalse(full_test_scope(self.full, ["build", "test"], "standard"))
        self.assertTrue(full_test_scope(self.full, self.product))
        self.assertTrue(full_test_scope(self.full, self.full))

    def test_explicit_temporary_benchmark_is_not_dropped(self):
        self.select("[build, performance]")
        result = self.hosted(["src/gui/window.rs"], target="main")
        self.assertEqual(result["tasks"], track_tasks(self.full, "standard"))

    def test_docs_only(self):
        for branch in ("issue/1", "dev", "main"):
            result = self.hosted(["docs/plan.md", "AGENTS.md"], branch=branch, target="", event="push")
            self.assertEqual(result["tasks"], [])
            self.assertFalse(result["module_tests"])
        self.select("[]")
        result = self.hosted(["docs/plan.md", "build.yml"])
        self.assertEqual(result["tasks"], [])
        self.assertTrue(result["module_tests"])

    def test_changelog_scope(self):
        for branch, target, event in (("issue/1", "dev", "pull_request"),
                                      ("dev", "", "push"),
                                      ("dev", "main", "pull_request"),
                                      ("main", "", "push")):
            with self.subTest(branch=branch, target=target, event=event):
                result = self.hosted(["CHANGELOG.md"], branch=branch, target=target, event=event)
                self.assertEqual(result["tasks"], [])
                self.assertFalse(result["module_tests"])
                self.assertEqual(matrix(self.config, result), [])
                for path in ("src/gui/window.rs", "crates/model-guest/src/lib.rs", "unknown.txt"):
                    expected = self.hosted([path], branch=branch, target=target, event=event)
                    combined = self.hosted(["CHANGELOG.md", path], branch=branch, target=target, event=event)
                    self.assertEqual(combined["tasks"], expected["tasks"])
                    self.assertEqual(combined["platforms"], expected["platforms"])
                    self.assertEqual(combined["module_tests"], expected["module_tests"])
        self.assertEqual(self.hosted(["unknown.md"])["tasks"], self.product)
        self.select("[build, test]")
        self.assertEqual(self.hosted(["CHANGELOG.md"])["tasks"], ["build", "test"])

    def test_docs_explicit_work(self):
        self.select("[build, test]")
        self.assertEqual(self.hosted(["docs/plan.md"])["tasks"], ["build", "test"])

    def test_selection_only(self):
        result = self.hosted(["build.yml"])
        self.assertEqual(result["tasks"], [])
        self.assertTrue(result["module_tests"])

    def test_known_paths(self):
        for path, tasks in (
            ("src/gui/window.rs", ["build", "test", "gui", "control"]),
            ("src/solidcraft.rs", ["build", "test"]),
            ("src/connection/worker.rs", ["build", "test", "control"]),
            ("tests/hello.rs", ["build", "test"]),
            ("src/main.rs", ["build", "test", "gui", "control"]),
            ("src/gui/editor/mod.rs", ["build", "test", "gui", "control"]),
            ("src/gui/tests.rs", ["build", "test", "gui"]),
            ("crates/model-execution/src/lib.rs", ["build", "test", "execution", "cbpf-source", "wasm"]),
            ("crates/control/src/lib.rs", ["build", "test", "transport", "control", "wasm"]),
            ("crates/control/src/tests.rs", ["transport"]),
            ("unknown.txt", self.product),
            ("Cargo.lock", self.product),
            ("modules/ci/src/buildctl/config.py", self.product),
            (".github/workflows/ci.yml", self.product),
            (".github/workflows/build-environment.yml", []),
            ("modules/build/src/cbpf_remote_build/image_check.py", []),
            ("modules/build/src/cbpf_remote_build/image_inventory.py", []),
            ("modules/build/src/cbpf_remote_build/image_publish.py", []),
            ("modules/build/src/cbpf_remote_build/build.py", self.product),
            ("modules/build/src/cbpf_remote_build/unknown.py", self.product),
            ("modules/ci/tests/test_packages.py", []),
            ("modules/build/tests/test_build.py", []),
            ("modules/verification/tests/test_control.py", []),
            ("modules/verification/src/cbpf_remote_verification/gui.py", ["build", "test", "gui", "control"]),
            ("modules/verification/src/cbpf_remote_verification/control.py", self.product),
            ("modules/verification/src/cbpf_remote_verification/execution.py", self.product),
            ("src/connection/mod.rs", ["build", "test", "control"]),
            ("src/connection/tests.rs", ["build", "test"]),
            ("src/model_run/tests.rs", ["build", "test"]),
            ("containers/build/Dockerfile", ["build", "test"]),
        ):
            with self.subTest(path=path):
                self.assertEqual(self.hosted([path])["tasks"], tasks)

    def test_mixed_paths(self):
        self.assertEqual(self.hosted(["docs/plan.md", "src/gui.rs", "src/solidcraft.rs"])["tasks"],
                         ["build", "test", "gui"])
        self.assertEqual(self.hosted(["docs/plan.md", "ci.yml"])["tasks"], self.product)
        self.assertEqual(self.hosted(["src/gui.rs", "crates/model-execution/src/lib.rs"])["tasks"],
                         ["build", "test", "execution", "cbpf-source", "gui", "wasm"])

    def test_tooling_only_does_not_run_cad_or_benchmarks(self):
        for path in ("modules/ci/tests/test_config.py", "modules/verification/tests/test_control.py",
                     "modules/build/tests/test_build.py"):
            result = self.hosted([path])
            self.assertEqual(result["tasks"], [])
            self.assertTrue(result["module_tests"])
            self.assertEqual(result["platforms"], ["linux"])
        result = self.hosted(["modules/verification/src/cbpf_remote_verification/control.py"])
        self.assertEqual(result["tasks"], self.product)
        self.assertEqual(result["platforms"], ["linux", "windows"])

    def test_invalid_tasks(self):
        for tasks in ("[unknown]", "[build, build]", "[test]", "[execution, gui]", "build"):
            with self.subTest(tasks=tasks), self.assertRaises(ValueError):
                self.select(tasks=tasks)
                self.hosted(["docs/plan.md"])

    def test_unknown_module(self):
        self.select(modules="[unknown]")
        with self.assertRaises(ValueError):
            self.hosted(["docs/plan.md"])

    def test_platform_scope(self):
        for path in ("src/solidcraft.rs", "src/connection.rs", "src/gui.rs", "src/python/worker.rs"):
            result = self.hosted([path])
            self.assertEqual(result["platforms"], ["linux"])
            self.assertNotIn("control", result["tasks"])
            self.assertNotIn("performance", result["tasks"])
            self.assertEqual([r["platform"] for r in matrix(self.config, result)], ["linux"])
        for path in ("src/windows.rs", "src/platform/windows.rs", "Cargo.lock", "unknown.txt"):
            self.assertEqual(self.hosted([path])["platforms"], ["linux", "windows"])
        self.assertEqual(self.hosted(None)["platforms"], ["linux", "windows"])
        self.assertEqual(self.hosted(["docs/plan.md"], target="main")["platforms"], ["linux"])
        self.assertEqual(self.hosted(None, event="workflow_dispatch", manual_scope="standard")["platforms"], ["linux", "windows"])

    def test_transport_scope(self):
        result = self.hosted(["crates/control/src/lib.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "transport", "control", "wasm"])
        self.assertEqual(result["platforms"], ["linux"])
        result = self.hosted(["crates/control/src/tests.rs"])
        self.assertEqual(result["tasks"], ["transport"])
        self.assertEqual(result["platforms"], ["linux"])
        self.assertEqual(self.hosted(["crates/control/Cargo.toml"])["platforms"],
                         ["linux", "windows"])
        self.assertEqual(self.hosted(["crates/control/src/lib.rs", "crates/model-execution/src/lib.rs"])["tasks"],
                         ["build", "test", "transport", "execution", "cbpf-source", "control", "wasm"])
        self.assertEqual(resolve(self.root, self.config, explicit=["transport"])["tasks"], ["transport"])

    def test_execution_scope(self):
        result = self.hosted(["crates/model-execution/src/lib.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "execution", "cbpf-source", "wasm"])
        self.assertEqual(result["platforms"], ["linux"])
        self.assertEqual(self.hosted(["crates/model-execution/src/tests.rs"])["tasks"], ["execution"])
        self.assertEqual(self.hosted(["crates/model-execution/tests/callback.rs"])["tasks"], ["execution"])
        self.assertEqual(self.hosted(["src/model_run/document.rs"])["tasks"], ["build", "test", "control"])
        self.assertEqual(self.hosted(["crates/model-execution/src/callback/frame.rs"])["tasks"], ["build", "test", "execution", "cbpf-source", "control"])
        self.assertEqual(self.hosted(["crates/model-execution/tests/cbpf_source.rs"])["tasks"], ["execution", "cbpf-source"])
        result = self.hosted(["crates/model-execution/src/embedded/mod.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "execution", "cbpf-source", "control"])
        self.assertEqual(result["platforms"], ["linux", "windows"])
        result = self.hosted(["crates/model-execution/tests/cbpf_source.rs"])
        self.assertEqual(result["tasks"], ["execution", "cbpf-source"])
        self.assertEqual(result["platforms"], ["linux", "windows"])
        self.assertEqual(resolve(self.root, self.config, explicit=["cbpf-source"])["tasks"], ["cbpf-source"])
        self.assertEqual(self.hosted(["crates/model-execution/Cargo.toml"])["platforms"],
                         ["linux", "windows"])
        self.select("[execution]")
        self.assertEqual(resolve(self.root, self.config, "issue/1")["tasks"], ["execution"])
        self.assertEqual(resolve(self.root, self.config, explicit=["execution"])["tasks"], ["execution"])

    def test_wasm_source_scope(self):
        for path in ("crates/model-guest/src/lib.rs", "crates/model-guest/portable.json",
                     "crates/model-guest/build.rs", "crates/model-guest/Cargo.toml"):
            with self.subTest(path=path):
                result = self.hosted([path], branch="dev", target="", event="push")
                self.assertEqual(result["tasks"], ["wasm"])
                self.assertEqual(result["platforms"], ["linux", "windows"] if path.endswith(("/Cargo.toml", "/build.rs")) else ["linux"])
        for test in ("wasm_validation.rs", "wasm_execution_probe.rs"):
            result = self.hosted(["crates/model-execution/tests/" + test])
            self.assertEqual(result["tasks"], ["wasm"])
            self.assertEqual(result["platforms"], ["linux", "windows"])
        result = self.hosted(["crates/model-execution/src/wasm.rs"])
        self.assertEqual(result["tasks"], ["wasm"])
        result = self.hosted(["crates/model-execution/tests/wasm_cad.rs"])
        self.assertEqual(result["tasks"], ["wasm"])
        self.assertEqual(result["platforms"], ["linux", "windows"])

    def test_independent_build_tracks(self):
        ordinary = self.hosted(["src/gui/window.rs"])
        self.assertEqual([r["track"] for r in matrix(self.config, ordinary)], ["standard"])
        engine = self.hosted(["crates/model-guest/src/lib.rs"])
        self.assertEqual([(r["track"], r["binary"]) for r in matrix(self.config, engine)],
                         [("secure-engine", "")])
        shared = self.hosted(["crates/control/src/lib.rs"])
        self.assertEqual([r["track"] for r in matrix(self.config, shared)],
                         ["standard", "secure-engine"])
        self.assertEqual(track_tasks(shared["tasks"], "standard"), ["build", "test", "transport", "control"])
        self.assertEqual(track_tasks(shared["tasks"], "secure-engine"), ["wasm"])
        self.assertEqual(resolve(self.root, self.config, explicit=["wasm"])["tasks"], ["wasm"])
        with self.assertRaisesRegex(ValueError, "separately"):
            resolve(self.root, self.config, explicit=["build", "wasm"])
        with self.assertRaises(ValueError):
            track_tasks(shared["tasks"], "unknown")

    def test_executable_verification_scope(self):
        for path in ("modules/verification/src/cbpf_remote_verification/report.py",
                     "modules/verification/src/cbpf_remote_verification/portable.py"):
            result = self.hosted([path])
            self.assertEqual(result["tasks"], self.product)
            self.assertEqual(result["platforms"], ["linux", "windows"])
        self.assertEqual(self.hosted(["src/model_run/runtime.rs"])["tasks"],
                         ["build", "test", "control"])
        self.assertEqual(self.hosted(["src/gui/window.rs"])["tasks"],
                         ["build", "test", "gui", "control"])

    def test_explicit_control_and_windows(self):
        self.select("[build, test, control]", platforms="[windows]")
        result = self.hosted(["src/connection.rs"])
        self.assertEqual(result["tasks"], ["build", "test", "control"])
        self.assertEqual(result["platforms"], ["linux", "windows"])
        self.select("[build, test]", platforms="[linux]")
        self.assertEqual(self.hosted(["src/windows.rs"])["platforms"], ["linux", "windows"])

    def test_invalid_platform_selection(self):
        for platforms in ("[]", "[macos]", "[linux, linux]", "linux"):
            with self.subTest(platforms=platforms), self.assertRaises(ValueError):
                self.select(platforms=platforms)
                self.hosted(["src/connection.rs"])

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

    def test_discovered_watch_and_ownership(self):
        items = self.config["module_items"]
        self.assertEqual(set(items), {"ci", "build", "verification"})
        self.assertIn("modules/verification/**", items["verification"]["watch"])
        self.assertEqual(items["verification"]["impact"], "self")
        self.select("[build, test]", modules="all")
        self.assertEqual(self.hosted(["docs/plan.md"])["tasks"], ["build", "test"])
        self.assertEqual(self.hosted(["src/gui/editor/state/tests.rs"])["tasks"],
                         ["build", "test", "gui", "control"])
        self.assertEqual(self.hosted(["src/parameters.rs"])["tasks"],
                         ["build", "test", "control"])

    def test_module_metadata(self):
        self.owner.write_text("schema: 1\nid: wrong\nkind: python\n", encoding="utf-8")
        with self.assertRaises(ValueError):
            read_config(self.root)



class EventTests(unittest.TestCase):
    def test_event_base(self):
        self.assertEqual(event_base("pull_request", {"pull_request": {"base": {"sha": "base"}}}), "base")
        self.assertEqual(event_base("push", {"before": "old"}), "old")
        self.assertIsNone(event_base("workflow_dispatch", {}))

    def test_dispatch_scope_from_event_payload(self):
        for scope in ("standard", "secure-engine", "all", "performance"):
            self.assertEqual(dispatch_scope("workflow_dispatch", {"inputs": {"scope": scope}}), scope)
        for payload in (None, {}, {"inputs": {}}, {"inputs": {"scope": "invalid"}}, {"inputs": {"scope": ["standard"]}}):
            with self.assertRaises(ValueError):
                dispatch_scope("workflow_dispatch", payload)
        self.assertIsNone(dispatch_scope("pull_request", {"inputs": {"scope": "standard"}}))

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
    tasks = ["build", "test", "transport", "execution", "cbpf-source", "gui", "control", "performance"]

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

    def test_execution_independent_of_build(self):
        calls = []
        def fail():
            raise ValueError("app compile error")
        result = execute(["execution"], self.tasks, {"execution": lambda: calls.append("execution")})
        self.assertEqual(result["execution"]["status"], "passed")
        self.assertEqual(result["build"]["status"], "skipped")
        result = execute(["build", "test", "execution"], self.tasks,
                         {"build": fail, "execution": lambda: calls.append("execution")})
        self.assertEqual(calls, ["execution", "execution"])
        self.assertEqual(result["test"]["status"], "blocked")
        self.assertEqual(result["execution"]["status"], "passed")

    def test_wasm_failure_does_not_change_standard_result(self):
        tasks = [*self.tasks, "wasm"]
        selected = ["build", "test", "wasm"]
        def fail():
            raise ValueError("isolated engine failed")
        standard = execute(track_tasks(selected, "standard"), tasks,
                           {"build": lambda: None, "test": lambda: None})
        secure = execute(track_tasks(selected, "secure-engine"), tasks, {"wasm": fail})
        self.assertEqual(standard["build"]["status"], "passed")
        self.assertEqual(standard["test"]["status"], "passed")
        self.assertEqual(standard["wasm"]["status"], "skipped")
        self.assertEqual(secure["wasm"]["status"], "failed")
        self.assertEqual(secure["build"]["status"], "skipped")

    def test_transport_independent_of_build(self):
        calls = []
        def fail():
            raise ValueError("app compile error")
        result = execute(["build", "test", "transport"], self.tasks,
                         {"build": fail, "transport": lambda: calls.append("transport")})
        self.assertEqual(calls, ["transport"])
        self.assertEqual(result["test"]["status"], "blocked")
        self.assertEqual(result["transport"]["status"], "passed")

    def test_benchmark_precedes_exact_binary_verification(self):
        calls = []
        tasks = ["build", "test", "gui", "control", "performance"]
        result = execute(tasks, self.tasks,
                         {name: lambda name=name: calls.append(name) for name in tasks})
        self.assertEqual(calls, ["build", "performance", "test", "gui", "control"])
        self.assertTrue(all(result[name]["status"] == "passed" for name in tasks))

    def test_failed_benchmark_blocks_binary_verification_but_not_transport(self):
        calls = []
        def fail():
            raise ValueError("restored build failed")
        result = execute(["build", "test", "transport", "gui", "control", "performance"], self.tasks,
                         {"build": lambda: calls.append("build"), "performance": fail,
                          "transport": lambda: calls.append("transport")})
        self.assertEqual(calls, ["build", "transport"])
        self.assertEqual(result["performance"]["status"], "failed")
        for task in ("test", "gui", "control"):
            self.assertEqual(result[task]["status"], "blocked")

    def test_failed_module_tests_block_build(self):
        def fail():
            raise ValueError("resolver failure")
        result = execute(["build", "execution"], self.tasks, {}, module_tests=fail)
        self.assertEqual(result["module_tests"]["status"], "failed")
        self.assertEqual(result["build"]["status"], "blocked")
        self.assertEqual(result["execution"]["status"], "blocked")



if __name__ == "__main__":
    unittest.main()
