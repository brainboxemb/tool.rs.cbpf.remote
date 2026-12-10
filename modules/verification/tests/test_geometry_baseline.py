import unittest

from cbpf_remote_verification.control import geometry_baseline, verify_preserved_geometry


class GeometryBaselineTests(unittest.TestCase):
    def setUp(self):
        self.actual = {"original": {"volume": 210}, "earlier": {"volume": 24000}}
        self.calls = []

    def execute(self, command, params, document):
        self.assertEqual((command, params), ("inspect.measure", {}))
        self.calls.append(document)
        return dict(self.actual[document])

    def inventory(self, *documents):
        return {"documents": [{"document_id": document} for document in documents]}

    def test_only_initial_capture_and_every_post_case_measurement(self):
        before = geometry_baseline(self.execute, self.inventory("original", "earlier"), None)
        self.assertEqual(self.calls, ["original", "earlier"])
        self.calls.clear()
        verify_preserved_geometry(self.execute, before)
        self.actual["new"] = {"volume": 6}
        before["new"] = self.execute("inspect.measure", {}, "new")
        self.assertEqual(self.calls, ["original", "earlier", "new"])
        self.calls.clear()
        next_case = geometry_baseline(self.execute, self.inventory("new", "earlier", "original"), before)
        self.assertIs(next_case, before)
        self.assertEqual(self.calls, [])
        verify_preserved_geometry(self.execute, next_case)
        self.assertEqual(self.calls, ["original", "earlier", "new"])

    def test_mutation_between_cases_cannot_become_new_expected_geometry(self):
        for document in ("original", "earlier"):
            with self.subTest(document=document):
                self.setUp()
                before = geometry_baseline(self.execute, self.inventory("original", "earlier"), None)
                verify_preserved_geometry(self.execute, before)
                self.actual[document]["volume"] += 1
                next_case = geometry_baseline(self.execute, self.inventory("original", "earlier"), before)
                with self.assertRaisesRegex(AssertionError, "Previous document geometry changed"):
                    verify_preserved_geometry(self.execute, next_case)
                self.assertNotEqual(before[document], self.actual[document])

    def test_inventory_add_remove_or_duplicate_refused_before_measurement(self):
        before = geometry_baseline(self.execute, self.inventory("original", "earlier"), None)
        self.calls.clear()
        for ids in (("original",), ("original", "earlier", "new"), ("original", "earlier", "earlier")):
            with self.subTest(ids=ids):
                with self.assertRaises(AssertionError):
                    geometry_baseline(self.execute, self.inventory(*ids), before)
        self.assertEqual(self.calls, [])
