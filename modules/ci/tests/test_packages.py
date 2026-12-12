import importlib.util
import tomllib
import unittest
from pathlib import Path


class PackageTests(unittest.TestCase):
    def test_project_packages_and_dependencies(self):
        root = Path(__file__).resolve().parents[3]
        expected = {
            "build": set(),
            "verification": {"cbpf-remote-build==0.1.0"},
            "ci": {"cbpf-remote-build==0.1.0", "cbpf-remote-verification==0.1.0", "PyYAML==6.0.2"},
        }
        for module, dependencies in expected.items():
            project = tomllib.loads((root / "modules" / module / "pyproject.toml").read_text(
                encoding="utf-8"))["project"]
            self.assertEqual(project["name"], "cbpf-remote-" + module)
            self.assertEqual(set(project["dependencies"]), dependencies)
            spec = importlib.util.find_spec("cbpf_remote_" + module)
            self.assertIsNotNone(spec)
            self.assertTrue(Path(spec.origin).is_file())
        self.assertIsNone(importlib.util.find_spec("buildctl"))
