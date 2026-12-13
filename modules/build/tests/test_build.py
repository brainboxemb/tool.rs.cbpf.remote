import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from cbpf_remote_build.build import build, performance, target_directory, compiler_observations, verify_reference


class BuildTests(unittest.TestCase):
    def test_cargo_target_directory_override(self):
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": "/prepared/target"}):
            self.assertEqual(target_directory(), Path("/prepared/target"))
        with patch.dict(os.environ, {}, clear=True):
            self.assertEqual(target_directory(), Path("target"))

    def test_reference_bytes_and_revision_are_bound(self):
        import hashlib
        import json
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            folder = root / "src/reference"
            folder.mkdir(parents=True)
            data = b'{"schema":1,"step":"step0125","operations":[],"geometry_types":[]}\n'
            (folder / "modeling.json").write_bytes(data)
            blob = hashlib.sha1(f"blob {len(data)}\0".encode("ascii") + data, usedforsecurity=False).hexdigest()
            (folder / "provenance.json").write_text(json.dumps({"schema":1,"step":"step0125",
                "source_sha":"a"*40,"artifact_blob":blob,"operation_count":0,"geometry_count":0}), encoding="utf-8")
            self.assertEqual(verify_reference(root, "a"*40), "a"*40)
            with self.assertRaisesRegex(ValueError, "identity mismatch"):
                verify_reference(root, "b"*40)
            (folder / "modeling.json").write_bytes(data.replace(b"\n", b"\r\n"))
            with self.assertRaisesRegex(ValueError, "identity mismatch"):
                verify_reference(root, "a"*40)

    def test_ordinary_build_is_one_command(self):
        with patch("cbpf_remote_build.build.cargo_command") as measured:
            build()
        measured.assert_called_once()
        self.assertEqual(measured.call_args.args[1], ["cargo", "build", "--locked"])

    def test_compiler_evidence_separates_external_and_workspace(self):
        import json
        records = [
            {"reason":"compiler-artifact","package_id":"rustpython","fresh":True,"target":{"name":"vm"}},
            {"reason":"compiler-artifact","package_id":"remote","fresh":False,"target":{"name":"app"},
             "manifest_path":"/work/Cargo.toml","executable":"/work/target/debug/app"},
            {"reason":"compiler-artifact","package_id":"serde","fresh":False},
            {"reason":"compiler-message","message":{"rendered":"error: example\n"}},
        ]
        evidence, log = compiler_observations("\n".join(map(json.dumps, records))+"\ntest case ... ok\n", {"remote"})
        self.assertEqual(evidence["external_fresh"], ["rustpython"])
        self.assertEqual(evidence["external_rebuilt"], ["serde"])
        self.assertEqual(evidence["workspace_rebuilt"], ["remote"])
        self.assertEqual(evidence["fresh_artifacts"], 1)
        self.assertEqual(evidence["artifacts"][1]["manifest_path"], "/work/Cargo.toml")
        self.assertEqual(evidence["artifacts"][1]["executable"], "/work/target/debug/app")
        self.assertIn("error: example", log)
        self.assertIn("test case ... ok", log)

    def test_performance_restores_source_after_failure(self):
        previous = Path.cwd()
        with tempfile.TemporaryDirectory() as directory:
            try:
                os.chdir(directory)
                source = Path("src/main.rs")
                source.parent.mkdir()
                original = b"fn main() {}\n"
                source.write_bytes(original)
                with patch("cbpf_remote_build.build.cargo_command", side_effect=[None, ValueError("rebuild failed")]):
                    with self.assertRaisesRegex(ValueError, "rebuild failed"):
                        performance()
                self.assertEqual(source.read_bytes(), original)
            finally:
                os.chdir(previous)


if __name__ == "__main__":
    unittest.main()
