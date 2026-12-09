import unittest
from pathlib import Path
from cbpf_remote_build.workspace import ALLOWED, validate, affected_packages, selected_test_command


class WorkspaceTests(unittest.TestCase):
    def metadata(self):
        packages = [{"name": name, "id": name, "dependencies": [
            {"name": dependency, "optional": dependency == "forge-wasmtime-probe"}
            for dependency in sorted(deps)]} for name, deps in ALLOWED.items()]
        return {"workspace_members": list(ALLOWED), "packages": packages}

    def test_allowed_direction(self):
        self.assertEqual(validate(self.metadata())["cbpf-remote-control"], ["serde_json"])

    def test_control_cannot_import_ui_or_engine(self):
        for dependency in ("cbpf-remote-ui", "forge-wasmtime-probe"):
            with self.subTest(dependency=dependency):
                metadata = self.metadata()
                control = next(p for p in metadata["packages"] if p["name"] == "cbpf-remote-control")
                control["dependencies"].append({"name": dependency})
                with self.assertRaisesRegex(ValueError, "invalid dependencies"):
                    validate(metadata)

    def test_engine_must_be_optional(self):
        metadata = self.metadata()
        model = next(p for p in metadata["packages"] if p["name"] == "cbpf-remote-model-execution")
        next(d for d in model["dependencies"] if d["name"] == "forge-wasmtime-probe")["optional"] = False
        with self.assertRaisesRegex(ValueError, "optional"):
            validate(metadata)

    def test_ui_edit_selects_ui_and_application_only(self):
        metadata = self.metadata()
        root = Path.cwd()
        for p in metadata["packages"]:
            directory = "apps/remote" if p["name"] == "cbpf-remote" else "crates/" + p["name"].removeprefix("cbpf-remote-")
            p["manifest_path"] = str(root / directory / "Cargo.toml")
        packages = affected_packages(metadata, root, ["crates/ui/src/lib.rs"])
        self.assertEqual(packages, ["cbpf-remote", "cbpf-remote-ui"])
        self.assertEqual(affected_packages(metadata, root, ["examples/model.py"]), packages)
        self.assertEqual(affected_packages(metadata, root, ["crates/control/src/lib.rs"]),
                         ["cbpf-remote", "cbpf-remote-control", "cbpf-remote-core", "cbpf-remote-ui"])
        self.assertEqual(affected_packages(metadata, root, ["Cargo.lock"]), sorted(ALLOWED))
        self.assertEqual(affected_packages(metadata, root, ["crates/ui/Cargo.toml"]), sorted(ALLOWED))
        self.assertEqual(affected_packages(metadata, root, None), sorted(ALLOWED))
        self.assertEqual(selected_test_command(["cargo", "test", "--locked", "--workspace"], packages),
                         ["cargo", "test", "--locked", "-p", "cbpf-remote", "-p", "cbpf-remote-ui"])
