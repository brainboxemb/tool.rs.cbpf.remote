import tempfile
import unittest
from pathlib import Path

from buildctl.build import package_names
from buildctl.config import read_config


class ConfigTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "ci.yml").write_text(
            "schema: 1\nbranches:\n  stable: main\n  development: dev\n"
            "  temporary_prefixes: [issue/]\nroots: {modules: modules}\n"
            "modules: [ci]\ntasks: [build, test, gui, control]\n",
            encoding="utf-8",
        )
        self.owner = self.root / "modules/ci/ci.yml"
        self.owner.parent.mkdir(parents=True)
        self.owner.write_text("schema: 1\nid: ci\nkind: python\n", encoding="utf-8")
        self.full = ["build", "test", "gui", "control"]

    def select(self, tasks="[test, build]", modules="[ci]", branch="issue/1"):
        (self.root / "build.yml").write_text(
            f"schema: 1\nbranch: {branch}\nmodules: {modules}\ntasks: {tasks}\n",
            encoding="utf-8",
        )

    def test_default(self):
        self.assertEqual(read_config(self.root, "issue/1")[1], self.full)

    def test_matching_override(self):
        self.select()
        self.assertEqual(read_config(self.root, "issue/1", "dev")[1], ["build", "test"])

    def test_stale_override(self):
        self.select(tasks="[unknown]")
        self.assertEqual(read_config(self.root, "issue/2")[1], self.full)

    def test_permanent_and_stable_promotion(self):
        for branch in ("dev", "main"):
            self.select(branch=branch)
            self.assertEqual(read_config(self.root, branch)[1], self.full)
        self.select()
        self.assertEqual(read_config(self.root, "issue/1", "main")[1], self.full)

    def test_unknown_branch_prefix(self):
        self.select(branch="other")
        self.assertEqual(read_config(self.root, "other")[1], self.full)

    def test_invalid_tasks(self):
        for tasks in ("[unknown]", "[build, build]", "[test]", "[]", "build"):
            with self.subTest(tasks=tasks), self.assertRaises(ValueError):
                self.select(tasks=tasks)
                read_config(self.root, "issue/1")

    def test_unknown_module(self):
        self.select(modules="[unknown]")
        with self.assertRaises(ValueError):
            read_config(self.root, "issue/1")

    def test_module_metadata(self):
        self.owner.write_text("schema: 1\nid: wrong\nkind: python\n", encoding="utf-8")
        with self.assertRaises(ValueError):
            read_config(self.root)

    def test_package_count(self):
        self.assertEqual(package_names("app v0.1.0\nlib v1.0.0\nlib v1.0.0 (*)\n"),
                         {"app v0.1.0", "lib v1.0.0"})


if __name__ == "__main__":
    unittest.main()
