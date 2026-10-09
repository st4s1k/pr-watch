"""POST /api/rules/check (bin/settings/rulesroute.py), on the host's routes point: the rules' check and the grid for
the Settings form as edited, nothing written. On the test kit: seconds. The page that asks it: tests/test_pages.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from settings import api  # noqa: E402
from kit import Kit  # noqa: E402

CHECK = ("POST", "/api/rules/check")


class Endpoint(unittest.TestCase):

    def setUp(self):
        self.kit = Kit().plug(api)
        self.addCleanup(self.kit.close)
        self.check = self.kit.routes()[CHECK]

    def test_the_check_answers_the_form_as_edited_and_refuses_a_request_without_one(self):
        self.assertEqual(self.check({}, self.kit.state_dir)[0], 400)
        status, answer = self.check({"config": {"me": "me", "repos": [{"repo": "acme/auth"}, {"repo": "typing"}],
                                                "groups": {"dotnet": ["dan"]}, "rules": [
                                                    {"group": "dotnet", "review_level": "comments"}, "junk"]}},
                                    self.kit.state_dir)
        self.assertEqual(status, 200)
        self.assertTrue(answer["ok"])
        self.assertEqual(answer["grid"]["repos"], ["auth"], "a repo still being typed is left out")
        self.assertEqual([rule["rank"] for rule in answer["rules"]], [2, 0])
        self.assertEqual(self.kit.files(), [], "nothing written")

    def test_a_value_no_save_would_take_is_not_checked_and_says_why(self):
        status, answer = self.check({"config": {"me": "me", "repos": [{"repo": "acme/auth"}], "reference_repos": 5}},
                                    self.kit.state_dir)
        self.assertEqual(status, 200)
        self.assertFalse(answer["ok"])
        self.assertTrue(answer["message"].startswith("not checked: "), answer["message"])


if __name__ == "__main__":
    unittest.main()
