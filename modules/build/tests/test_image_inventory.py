import json
import unittest
from unittest.mock import patch

from cbpf_remote_build.image_inventory import registry_manifest


class RegistryInventoryTests(unittest.TestCase):
    def test_selects_linux_image_not_attestation(self):
        image = {"manifests": [
            {"digest": "sha256:attestation", "platform": {"os": "unknown", "architecture": "unknown"}},
            {"digest": "sha256:actual", "platform": {"os": "linux", "architecture": "amd64"}},
        ]}
        manifest = {"layers": [{"digest": "sha256:a", "size": 20}, {"digest": "sha256:b", "size": 30}]}
        with patch("cbpf_remote_build.image_inventory.subprocess.check_output",
                   side_effect=[json.dumps(image), json.dumps(manifest)]) as inspect:
            result = registry_manifest("ghcr.io/test/image@sha256:index")
            self.assertEqual(result["compressed_bytes"], 50)
            self.assertEqual(inspect.call_args.args[0][-1], "ghcr.io/test/image@sha256:actual")

    def test_single_manifest(self):
        with patch("cbpf_remote_build.image_inventory.subprocess.check_output",
                   return_value=json.dumps({"layers": [{"digest": "a", "size": 5}]})):
            self.assertEqual(registry_manifest("image")["compressed_bytes"], 5)
