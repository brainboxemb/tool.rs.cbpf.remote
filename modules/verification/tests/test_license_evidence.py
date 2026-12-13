import hashlib
import json
from pathlib import Path
import tempfile
import shutil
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

    def dependency(self, name, fields, files=(), *, version="1.0.0", registry="https://example.org/index"):
        root = self.root / name
        root.mkdir()
        (root / "Cargo.toml").write_text(
            f'[package]\nname="{name}"\nversion="{version}"\n' + fields, encoding="utf-8")
        for path, data in files:
            dest = root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
        return {"package_id": f"registry+{registry}#{name}@{version}",
                "manifest_path": str(root / "Cargo.toml"), "workspace": False}

    def write(self, rows, **overrides):
        data = {"command": ["cargo", "build", "--locked"], "exit_code": 0,
                "artifact_count": len(rows), "artifacts": rows, **overrides}
        self.compiler.write_text(json.dumps(data), encoding="utf-8")

    def collect(self):
        return collect_license_evidence(self.compiler, self.binary, self.output, self.project)

    def test_pinned_upstream_notice_checkout_bytes(self):
        # These Git blob IDs identify the upstream text, including line endings.
        # Windows checkout must not turn LF into CRLF before evidence collection.
        notices = {
            "cbpf-MIT.txt": "599e487a1e6d892b5cc14ad74132d10e7b12e7f8",
            "rustpython-MIT.txt": "78442e7c9b2f57070949964a025e7d9ad39e637b",
            "python-PSF-LICENSE.txt": "1afbedba92b33c6b418c343f7b4c6948318eb197",
            "egui-MIT.txt": "673ea5f0505d6fa65c6a2b6a753c93b8e19d11b9",
            "egui-APACHE-2.0.txt": "11069edd79019f7dafbe3138841cf289209270dd",
        }
        directory = Path(__file__).resolve().parents[3] / "LICENSES"
        for name, expected in notices.items():
            with self.subTest(name=name):
                data = (directory / name).read_bytes()
                blob = b"blob " + str(len(data)).encode("ascii") + b"\0" + data
                self.assertEqual(hashlib.sha1(blob, usedforsecurity=False).hexdigest(),
                                 expected)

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

    def test_exact_bundled_font_notice_paths(self):
        notices = ("fonts/Hack-Regular.txt", "fonts/OFL.txt", "fonts/UFL.txt",
                   "fonts/egui-icons.txt", "fonts/emoji-icon-font-mit-license.txt")
        contents = {path: (path + "\r\n").encode() for path in notices}
        dep = self.dependency(
            "epaint_default_fonts", 'license="(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0"\n',
            [("LICENSE-MIT", b"Top-level license"), *contents.items(),
             ("fonts/Hack-Regular.ttf", b"not a notice"), ("fonts/unreviewed.txt", b"not reviewed")],
            version="0.37.0", registry="https://github.com/rust-lang/crates.io-index")
        self.write([self.app, dep])
        row = next(r for r in self.collect()["packages"] if r["name"] == "epaint_default_fonts")
        self.assertEqual(row["review"], [])
        self.assertEqual({f["path"] for f in row["files"]}, {"LICENSE-MIT", *notices})
        for item in row["files"]:
            if item["path"] in contents:
                collected = self.output / row["folder"] / item["path"]
                self.assertEqual(collected.read_bytes(), contents[item["path"]])
                self.assertEqual(item["sha256"], hashlib.sha256(contents[item["path"]]).hexdigest())
        self.assertFalse(list(self.output.rglob("*.ttf")))
        self.assertFalse(list(self.output.rglob("unreviewed.txt")))
        (self.root / "epaint_default_fonts" / "fonts/OFL.txt").unlink()
        (self.root / "epaint_default_fonts" / "LICENSE-MIT").unlink()
        row = next(r for r in self.collect()["packages"] if r["name"] == "epaint_default_fonts")
        self.assertIn("Embedded font notice missing or unreadable: fonts/OFL.txt", row["review"])
        self.assertIn("No top-level package license text collected", row["review"])
        self.assertEqual({f["path"] for f in row["files"]}, set(notices) - {"fonts/OFL.txt"})

    def test_unreviewed_font_version_or_registry_is_not_guessed(self):
        for version, registry in (("0.38.0", "https://github.com/rust-lang/crates.io-index"),
                                  ("0.37.0", "https://example.org/index")):
            with self.subTest(version=version, registry=registry):
                dep = self.dependency("epaint_default_fonts", 'license="MIT"\n',
                                      [("LICENSE", b"Top-level"), ("fonts/OFL.txt", b"Nested")],
                                      version=version, registry=registry)
                self.write([self.app, dep])
                row = next(r for r in self.collect()["packages"] if r["name"] == "epaint_default_fonts")
                self.assertIn("Embedded font notice paths require source/version review", row["review"])
                self.assertEqual({f["path"] for f in row["files"]}, {"LICENSE"})
                shutil.rmtree(self.root / "epaint_default_fonts")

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
