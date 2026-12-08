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
            "schema: 1\ndefault_profile: qualify\nprofiles:\n"
            "  qualify: [build, test, gui]\n  fast: [build, test]\n",
            encoding="utf-8",
        )

    def test_default(self):
        self.assertEqual(read_config(self.root)[1], ["build", "test", "gui"])

    def test_override(self):
        (self.root / "build.yml").write_text("schema: 1\nprofile: fast\n", encoding="utf-8")
        self.assertEqual(read_config(self.root)[1], ["build", "test"])
        self.assertEqual(read_config(self.root, stable=True)[1], ["build", "test", "gui"])

    def test_invalid_override(self):
        (self.root / "build.yml").write_text("schema: 1\nprofile: missing\n", encoding="utf-8")
        with self.assertRaises(ValueError):
            read_config(self.root)

    def test_package_count(self):
        self.assertEqual(package_names("app v0.1.0\nlib v1.0.0\nlib v1.0.0 (*)\n"),
                         {"app v0.1.0", "lib v1.0.0"})


if __name__ == "__main__":
    unittest.main()
