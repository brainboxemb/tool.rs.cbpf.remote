import unittest
from pathlib import Path
from cbpf_remote_verification.gui import gui_settings, prepare_gui


class GuiPreparationTests(unittest.TestCase):
    def test_local_preparation_preserves_context_manager(self):
        mesa = {"url": "https://example.invalid/mesa.7z", "sha256": "a" * 64}
        settings = gui_settings(mesa)
        self.assertEqual(settings["windows"], mesa)
        self.assertIn("libxkbcommon-x11-0", settings["linux"]["packages"])
        binary = Path("cbpf-remote")
        with prepare_gui(settings, binary, False) as prepared:
            self.assertEqual(prepared, binary)
