"""POST /api/page-error on the test kit (bin/errors/pagestart.py, through the errors' routes): a page that could not
start leaves one record in Errors per distinct message, the page named. Seconds: no dashboard, no Chrome. The page's
side is dashboard/startguard.js; tests/test_server.py posts to the address on a running dashboard."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from errors import api  # noqa: E402
from kit import Kit  # noqa: E402


class PageError(unittest.TestCase):

    def setUp(self):
        self.kit = Kit().plug(api)
        self.addCleanup(self.kit.close)

    def post(self, request):
        return self.kit.routes()["POST", "/api/page-error"](request, self.kit.state_dir)

    def records(self):
        return api.read_errors(self.kit.state_dir)

    def test_one_record_per_distinct_message_the_page_named(self):
        self.assertEqual(self.post({"message": "whileShown is\n not   defined", "stack": "at load", "page": "panel"}),
                         (200, {"ok": True}))
        self.post({"message": "whileShown is not defined", "stack": "at load", "page": "panel"})
        [record] = self.records()
        self.assertEqual({key: record[key] for key in ("severity", "source", "message", "detail", "count")},
                         {"severity": "error", "source": "dashboard", "detail": "at load", "count": 2,
                          "message": "The menu-bar panel could not start: whileShown is not defined"})
        self.assertTrue(record["fixHint"].startswith("Press Reload on its line."), record["fixHint"])

    def test_a_page_it_does_not_know_is_the_dashboard_and_no_message_says_so(self):
        self.post({"page": "elsewhere"})
        [record] = self.records()
        self.assertEqual((record["message"], record["detail"]), ("The page could not start: no message", None))

    def test_a_long_message_and_stack_are_cut(self):
        self.post({"message": "x" * 500, "stack": "y" * 5000})
        [record] = self.records()
        self.assertEqual((record["message"][:30], len(record["message"]), len(record["detail"])),
                         ("The page could not start: xxxx", 300, 4000))


if __name__ == "__main__":
    unittest.main()
