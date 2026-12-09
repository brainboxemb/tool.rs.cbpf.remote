import importlib.metadata
import importlib.util
import unittest


class PackageTests(unittest.TestCase):
    def test_project_packages_and_dependencies(self):
        expected = {
            "build": set(),
            "verification": {"cbpf-remote-build==0.1.0"},
            "ci": {"cbpf-remote-build==0.1.0", "cbpf-remote-verification==0.1.0", "PyYAML==6.0.2"},
        }
        for module, dependencies in expected.items():
            self.assertIsNotNone(importlib.util.find_spec("cbpf_remote_" + module))
            self.assertEqual(set(importlib.metadata.requires("cbpf-remote-" + module) or []), dependencies)
        self.assertIsNone(importlib.util.find_spec("buildctl"))
