import unittest
import json
import tempfile
from pathlib import Path
from cbpf_remote_verification.gui import gui_settings, prepare_gui, prepare_assistant_fixture


class GuiPreparationTests(unittest.TestCase):
    def test_local_preparation_preserves_context_manager(self):
        mesa = {"url": "https://example.invalid/mesa.7z", "sha256": "a" * 64}
        settings = gui_settings(mesa)
        self.assertEqual(settings["windows"], mesa)
        self.assertIn("libxkbcommon-x11-0", settings["linux"]["packages"])
        binary = Path("cbpf-remote")
        with prepare_gui(settings, binary, False) as prepared:
            self.assertEqual(prepared, binary)

    def test_assistant_fixture_uses_exact_saved_and_unsaved_source(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            saved = prepare_assistant_fixture(root)
            self.assertEqual((root / "model.py").read_bytes(), saved)
            self.assertEqual(saved, b"# Saved model source\n")
            self.assertTrue((root / "peer.py").is_file())
            data = json.loads((root / "peer.context").read_text(encoding="utf-8"))
            self.assertEqual(set(data), {"question", "source", "cbpf_reference"})
            self.assertEqual(data["source"], 'model = Box(\n# Unsaved "é" ```\n')
            self.assertNotEqual(data["source"].encode(), saved)
            reference = data["cbpf_reference"]
            self.assertEqual(len(reference["entries"]), 1)
            self.assertEqual(reference["entries"][0]["id"], "primitives3d.box")
            self.assertNotIn("file", reference["entries"][0])
            self.assertFalse((root / "peer.complete").exists())
