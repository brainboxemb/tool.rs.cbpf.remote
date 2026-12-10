import tempfile
import unittest
from pathlib import Path

from cbpf_remote_build.cross_windows import TARGET
from cbpf_remote_build.cross_tests import GROUPS, expected_targets, test_artifacts


class CrossTestsBuildTests(unittest.TestCase):
    def test_inventory_uses_manifest_test_targets_not_doctests_or_build_scripts(self):
        packages = [{"name": name, "id": name, "targets": [
            {"name": name, "kind": ["lib"], "test": True},
            {"name": "integration", "kind": ["test"], "test": True},
            {"name": "build-script", "kind": ["custom-build"], "test": False},
            {"name": "example", "kind": ["example"], "test": False},
        ]} for name in GROUPS.values()]
        inventory = expected_targets({"packages": packages, "workspace_members": list(GROUPS.values())})
        self.assertEqual(inventory, {group: sorted([name, "integration"]) for group, name in GROUPS.items()})

    def test_only_workspace_test_executables_in_target_are_selected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / TARGET / "debug/deps/test-abc.exe"
            path.parent.mkdir(parents=True)
            path.write_bytes(b"test")
            row = {"workspace": True, "test": True, "target": "test", "executable": str(path)}
            self.assertEqual(test_artifacts({"artifacts": [row, {**row, "test": False},
                {**row, "workspace": False}]}, root), [("test", path.resolve())])
            with self.assertRaisesRegex(ValueError, "duplicate"):
                test_artifacts({"artifacts": [row, row]}, root)
            external = root / "outside.exe"
            external.write_bytes(b"bad")
            with self.assertRaisesRegex(ValueError, "Invalid"):
                test_artifacts({"artifacts": [{**row, "executable": str(external)}]}, root)
            with self.assertRaisesRegex(ValueError, "No test"):
                test_artifacts({"artifacts": [{**row, "test": False}]}, root)
