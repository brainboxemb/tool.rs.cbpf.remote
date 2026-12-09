import json
import unittest

from cbpf_remote_build.image_check import artifact_evidence


class ImageCheckTests(unittest.TestCase):
    def output(self, *artifacts):
        return "\n".join(json.dumps({"reason": "compiler-artifact",
                                     "package_id": name, "fresh": fresh})
                         for name, fresh in artifacts)

    def test_only_workspace_packages_rebuilt(self):
        self.assertEqual(artifact_evidence(self.output(("serde", True), ("remote", False)),
                                           {"remote"}), {
            "fresh_artifacts": 1, "rebuilt_packages": ["remote"],
        })

    def test_external_recompile_or_missing_evidence_fails(self):
        for output in (self.output(("serde", False), ("remote", False)),
                       self.output(("remote", False)), self.output(("serde", True)), ""):
            with self.subTest(output=output), self.assertRaisesRegex(ValueError, "Unexpected"):
                artifact_evidence(output, {"remote"})
