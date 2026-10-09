"""A new finding of your own PR numbers on from the highest id its record has, open or fixed (bin/selfreview.py's
merge(), through bin/myprs/findingids.py). Bug: merge() counted the open ones only; with f2, the highest, fixed, the
next pass named its new finding f2, and the replies about the old f2 (talk.json) showed under the new one. No
sandbox: plain functions."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import selfreview  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
OLD, NEW = "3b57126" + "3" * 33, "4440000" + "4" * 33
OPEN = {"id": "f1", "file": "src/retry.py", "line": 4, "problem": "The retry never stops.", "mark": "",
        "since": "new", "link": "https://x/retry.py#L4"}
FIXED = {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The pool has no upper bound.",
         "link": "https://x/db.py#L9"}
STILL = {"file": "src/retry.py", "line": 4, "problem": "The retry never stops.", "earlier": "f1"}


class Merge(unittest.TestCase):

    def merge(self, old, findings, text_only=False):
        return selfreview.merge(API, 5, old, {"head": NEW, "findings": findings, "fixed": []},
                                "2026-10-09T10:00:00Z", text_only)

    def test_a_new_finding_never_takes_a_fixed_one_s_id(self):
        record = self.merge({"head": OLD, "findings": [OPEN], "fixed": [FIXED]},
                            [STILL, {"file": "a.py", "line": 2, "problem": "Leaks a handle."}])
        self.assertEqual([(item["id"], item["since"]) for item in record["findings"]],
                         [("f1", "earlier"), ("f3", "new")], "f2 is the fixed one's")

    def test_one_fixed_by_this_pass_keeps_its_id_too(self):
        """f2 fixed at this head goes to "fixed"; the pass after it still numbers on from f2."""
        first = self.merge({"head": OLD, "findings": [OPEN, dict(FIXED, mark="", since="new")]}, [STILL])
        self.assertEqual([item["id"] for item in first["fixed"]], ["f2"])
        later = self.merge(first, [STILL, {"file": "a.py", "line": 2, "problem": "Leaks a handle."}])
        self.assertEqual([item["id"] for item in later["findings"]], ["f1", "f3"])

    def test_a_pass_on_the_text_alone_counts_the_fixed_too(self):
        title = {"where": "title", "problem": "The title names no ticket."}
        record = self.merge({"head": NEW, "findings": [OPEN], "fixed": [FIXED]}, [title], text_only=True)
        self.assertEqual([item["id"] for item in record["findings"]], ["f1", "f3"])


if __name__ == "__main__":
    unittest.main()
