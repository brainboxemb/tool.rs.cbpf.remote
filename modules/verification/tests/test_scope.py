import unittest
from pathlib import Path
from unittest.mock import Mock

from cbpf_remote_verification.reference import ReferenceRefused
from cbpf_remote_verification.scope import require_scope_refusal, scoped_request


class ScopeTests(unittest.TestCase):
    def test_scope_is_separate_from_cad_params(self):
        grant = Path.cwd().resolve()
        arguments = {"length": 2, "width": 3, "height": 4}
        self.assertEqual(scoped_request("solid.box", arguments, "stage", grant),
                         {"command": "solid.box", "params": arguments, "document": "stage",
                          "allow_paths": [str(grant)], "design_folders": [], "allow_open_design": False})
        self.assertEqual(arguments, {"length": 2, "width": 3, "height": 4})

    def test_missing_target_or_relative_grant_refused(self):
        for target, grant in (("", Path.cwd()), ("stage", Path("relative"))):
            with self.assertRaises(ValueError):
                scoped_request("solid.box", {}, target, grant)

    def test_only_explicit_expected_scope_refusal_counts(self):
        for scope in ("path", "document"):
            action = Mock(side_effect=ReferenceRefused("refused", scope=scope))
            require_scope_refusal(action, scope)
            action.assert_called_once_with()
        for result in (ReferenceRefused("other"), ReferenceRefused("wrong", scope="document"), None):
            action = Mock(side_effect=result)
            with self.assertRaises(AssertionError):
                require_scope_refusal(action, "path")
            action.assert_called_once_with()
        action = Mock(side_effect=TimeoutError("timeout"))
        with self.assertRaises(TimeoutError):
            require_scope_refusal(action, "path")
        action.assert_called_once_with()
