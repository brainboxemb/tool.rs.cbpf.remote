import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from cbpf_remote_verification.license_evidence import collect_license_evidence


class LicenseEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.project = self.root / "project"
        self.project.mkdir()
        (self.project / "Cargo.toml").write_text(
            '[package]\nname="cbpf-remote"\nversion="0.1.0"\nlicense="MIT"\n'
            '[workspace]\n[workspace.package]\nversion="0.1.0"\nlicense="MIT"\n',
            encoding="utf-8")
        (self.project / "LICENSE").write_bytes(b"Project license\r\n")
        self.binary = self.project / "cbpf-remote"
        self.binary.write_bytes(b"actual app")
        self.compiler = self.root / "compiler.json"
        self.output = self.root / "output" / "license-evidence"
        self.app = {"package_id": "path+" + self.project.as_uri() + "#cbpf-remote@0.1.0",
                    "manifest_path": str(self.project / "Cargo.toml"),
                    "workspace": True, "executable": str(self.binary)}

    def dependency(self, name, fields, files=()):
        root = self.root / name
        root.mkdir()
        (root / "Cargo.toml").write_text(
            f'[package]\nname="{name}"\nversion="1.0.0"\n' + fields, encoding="utf-8")
        for path, data in files:
            dest = root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
        return {"package_id": f"registry+https://example.org/index#{name}@1.0.0",
                "manifest_path": str(root / "Cargo.toml"), "workspace": False}

    def write(self, rows, **overrides):
        data = {"command": ["cargo", "build", "--locked"], "exit_code": 0,
                "artifact_count": len(rows), "artifacts": rows, **overrides}
        self.compiler.write_text(json.dumps(data), encoding="utf-8")

    def collect(self):
        return collect_license_evidence(self.compiler, self.binary, self.output, self.project)

    def test_exact_package_identity_deduplication_and_notice_bytes(self):
        dep = self.dependency("example", 'license="MIT OR Apache-2.0"\nlicense-file="legal/copy.txt"\n',
                              [("legal/copy.txt", b"License\r\n"), ("NOTICE", b"Notices\n")])
        self.write([self.app, dep, dep])
        self.output.mkdir(parents=True)
        (self.output / "stale").write_text("stale", encoding="utf-8")
        report = self.collect()
        self.assertEqual(report["package_count"], 2)
        self.assertEqual(report["binary_sha256"], hashlib.sha256(b"actual app").hexdigest())
        self.assertEqual(report["compiler_evidence_sha256"],
                         hashlib.sha256(self.compiler.read_bytes()).hexdigest())
        self.assertEqual(report["project_files"][0]["sha256"], hashlib.sha256(b"Project license\r\n").hexdigest())
        self.assertFalse((self.output / "stale").exists())
        row = next(row for row in report["packages"] if row["name"] == "example")
        self.assertEqual(row["package_id"], dep["package_id"])
        self.assertEqual(row["license"], "MIT OR Apache-2.0")
        self.assertEqual(row["review"], [])
        self.assertEqual({f["path"] for f in row["files"]}, {"NOTICE", "legal/copy.txt"})
        text = self.output / row["folder"] / "legal/copy.txt"
        self.assertEqual(text.read_bytes(), b"License\r\n")
        self.assertEqual(next(f for f in row["files"] if f["path"] == "legal/copy.txt")["sha256"],
                         hashlib.sha256(text.read_bytes()).hexdigest())
        self.assertNotIn(str(self.root), json.dumps(report))
        self.assertEqual(json.loads((self.output / "inventory.json").read_text(encoding="utf-8")), report)

    def test_missing_and_outside_notices_are_review_items(self):
        (self.root / "secret.txt").write_bytes(b"outside")
        bad = self.dependency("bad", 'license-file="../secret.txt"\n')
        missing = self.dependency("missing", 'license="MIT"\nlicense-file="absent.txt"\n')
        undeclared = self.dependency("undeclared", "")
        self.write([self.app, bad, missing, undeclared])
        report = self.collect()
        rows = {r["name"]: r for r in report["packages"]}
        self.assertIn("License file points outside its package", rows["bad"]["review"])
        self.assertIn("License file missing or unreadable", rows["missing"]["review"])
        self.assertIn("No manifest license or license-file declaration", rows["undeclared"]["review"])
        self.assertFalse(list(self.output.rglob("secret.txt")))
        self.assertEqual(rows["bad"]["files"], [])

    def test_workspace_inheritance_and_no_absolute_identity(self):
        root = self.project / "crates" / "control"
        root.mkdir(parents=True)
        (root / "Cargo.toml").write_text(
            '[package]\nname="control"\nversion.workspace=true\nlicense.workspace=true\n',
            encoding="utf-8")
        dep = {"package_id": "path+" + root.as_uri() + "#control@0.1.0",
               "manifest_path": str(root / "Cargo.toml"), "workspace": True}
        self.write([self.app, dep])
        rows = {r["name"]: r for r in self.collect()["packages"]}
        self.assertEqual(rows["control"]["package_id"], "workspace:crates/control#control@0.1.0")
        self.assertEqual(rows["control"]["license"], "MIT")

    def test_failed_or_wrong_build_does_not_leave_stale_success(self):
        self.write([self.app])
        self.collect()
        for change in ({"exit_code": 1}, {"artifact_count": 0}, {"command": ["cargo", "test", "--locked"]}):
            self.write([self.app], **change)
            with self.assertRaisesRegex(ValueError, "Missing successful"):
                self.collect()
            self.assertFalse(self.output.exists())
        self.write([{**self.app, "executable": str(self.root / "another")}])
        with self.assertRaisesRegex(ValueError, "does not identify"):
            self.collect()
        self.write([self.app, {**self.app, "manifest_path": ""}])
        with self.assertRaisesRegex(ValueError, "lacks package identity"):
            self.collect()


if __name__ == "__main__":
    unittest.main()
