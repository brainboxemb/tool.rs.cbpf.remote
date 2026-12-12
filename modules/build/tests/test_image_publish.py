from pathlib import Path
import unittest

from cbpf_remote_build.image_publish import REPOSITORY, build_command, published_reference


class ImagePublishTests(unittest.TestCase):
    def test_exact_tag_and_standard_compression(self):
        command = build_command("a" * 40, Path("metadata.json"))
        output = command[command.index("--output") + 1]
        self.assertIn(f"name={REPOSITORY}:candidate-" + "a" * 40, output)
        self.assertIn("compression=zstd", output)
        self.assertIn("force-compression=true", output)
        self.assertIn("oci-mediatypes=true", output)
        self.assertEqual(command[-1], ".")
        with self.assertRaises(ValueError):
            build_command("latest", Path("metadata.json"))

    def test_digest_required(self):
        self.assertEqual(published_reference({"containerimage.digest": "sha256:" + "b" * 64}),
                         REPOSITORY + "@sha256:" + "b" * 64)
        for metadata in ({}, {"containerimage.digest": "latest"},
                         {"containerimage.digest": None}):
            with self.assertRaises(ValueError):
                published_reference(metadata)
