import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from cbpf_remote_ci.environment import (
    PIN, REPOSITORY, REQUIRED_INPUTS, build_inputs, prepared_image, maintenance_plan, candidate_pin,
)


class EnvironmentTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.pin = self.root / PIN
        self.pin.parent.mkdir(parents=True)
        self.inputs = {path: "a" * 40 for path in REQUIRED_INPUTS}
        self.image = REPOSITORY + "@sha256:" + "b" * 64

    def write_pin(self, **overrides):
        data = {"schema": 1, "image": self.image, "inputs": self.inputs}
        data.update(overrides)
        self.pin.write_text(json.dumps(data), encoding="utf-8")

    def test_exact_inputs_select_prepared_build(self):
        self.write_pin()
        with patch("cbpf_remote_ci.environment.build_inputs", return_value=self.inputs):
            self.assertEqual(prepared_image(self.root, ["build", "test"]),
                             (self.image, "qualified prepared image"))

    def test_unrelated_or_desktop_scope_never_pulls(self):
        self.write_pin()
        with patch("cbpf_remote_ci.environment.build_inputs") as inputs:
            for tasks in ([], ["transport"], ["execution"], ["build", "gui"],
                          ["build", "control"], ["build", "performance"], ["build", "cbpf-source"]):
                with self.subTest(tasks=tasks):
                    self.assertEqual(prepared_image(self.root, tasks)[0], "")
            inputs.assert_not_called()

    def test_missing_or_changed_inputs_fall_back(self):
        self.assertEqual(prepared_image(self.root, ["build"])[0], "")
        self.write_pin()
        for current in ({**self.inputs, "Cargo.lock": "c" * 40},
                        {**self.inputs, "crates/new/Cargo.toml": "d" * 40},
                        {**self.inputs, ".cargo/config.toml": "e" * 40}):
            with patch("cbpf_remote_ci.environment.build_inputs", return_value=current):
                self.assertEqual(prepared_image(self.root, ["build"]),
                                 ("", "prepared-image inputs changed; native fallback"))

    def test_invalid_pin_is_not_silently_accepted(self):
        for image in (REPOSITORY + ":latest", "ghcr.io/other/image@sha256:" + "b" * 64):
            self.write_pin(image=image)
            with self.assertRaisesRegex(ValueError, "Invalid prepared-image pin"):
                prepared_image(self.root, ["build"])

    def test_tracked_input_identity_excludes_product_sources(self):
        def git(*args):
            return subprocess.check_output(["git", "-C", str(self.root), *args],
                                           stderr=subprocess.DEVNULL)
        git("init")
        git("config", "user.name", "CI Test")
        git("config", "user.email", "test@example.invalid")
        git("config", "commit.gpgsign", "false")
        for path in REQUIRED_INPUTS | {"src/main.rs", "crates/control/src/lib.rs", ".cargo/config.toml"}:
            file = self.root / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text("test input", encoding="utf-8")
        git("add", ".")
        git("commit", "-m", "inputs")
        self.assertEqual(set(build_inputs(self.root)), REQUIRED_INPUTS | {".cargo/config.toml"})

    def test_maintenance_skips_exact_pin_and_rebuilds_stale(self):
        with patch("cbpf_remote_ci.environment.build_inputs", return_value=self.inputs):
            self.assertTrue(maintenance_plan(self.root)["rebuild"])
            self.write_pin()
            self.assertFalse(maintenance_plan(self.root)["rebuild"])
            self.assertTrue(maintenance_plan(self.root, force=True)["rebuild"])
            self.write_pin(inputs={**self.inputs, "Cargo.lock": "c" * 40})
            self.assertTrue(maintenance_plan(self.root)["rebuild"])

    def test_candidate_pin_uses_all_actual_inputs(self):
        with patch("cbpf_remote_ci.environment.build_inputs", return_value=self.inputs):
            self.assertEqual(candidate_pin(self.root, self.image),
                             {"schema": 1, "image": self.image, "inputs": self.inputs})
            with self.assertRaisesRegex(ValueError, "Invalid candidate"):
                candidate_pin(self.root, REPOSITORY + ":latest")
