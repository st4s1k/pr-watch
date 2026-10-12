"""A private review's findings each keep the title the pass wrote (bin/selfreview.py's merge(), through
bin/myprs/findingtitle.py): the words of its row on the My PRs card. Item: "My PRs' opened card says whose move it
is, shows where the PR stands, and lists the open items by owner", part 4. No sandbox: plain functions."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
sys.path.insert(0, TESTS)
import selfreview  # noqa: E402
from test_selfreviewids import API, NEW, OLD, STILL, OPEN as UNTITLED  # noqa: E402

OPEN = dict(UNTITLED, title="The retry never stops on a 400")


class Titles(unittest.TestCase):

    def merge(self, old, findings, fixed=()):
        return selfreview.merge(API, 5, old, {"head": NEW, "findings": findings, "fixed": list(fixed)},
                                "2026-10-12T10:00:00Z")

    def test_a_new_finding_keeps_the_title_the_pass_wrote(self):
        record = self.merge({"head": OLD}, [{"file": "a.py", "line": 2, "title": "Leaks a file handle on error",
                                             "problem": "Leaks a handle when the read fails."}])
        self.assertEqual(record["findings"][0]["title"], "Leaks a file handle on error")

    def test_one_named_again_without_a_title_keeps_the_earlier_one_s(self):
        record = self.merge({"head": OLD, "findings": [OPEN]}, [STILL])
        self.assertEqual(record["findings"][0]["title"], "The retry never stops on a 400")
        renamed = self.merge({"head": OLD, "findings": [OPEN]}, [dict(STILL, title="Retry loops forever")])
        self.assertEqual(renamed["findings"][0]["title"], "Retry loops forever", "a new one wins")

    def test_a_finding_without_one_has_none_the_card_shows_its_first_sentence(self):
        record = self.merge({"head": OLD}, [{"file": "a.py", "line": 2, "problem": "Leaks a handle."}])
        self.assertNotIn("title", record["findings"][0])

    def test_a_fixed_one_keeps_its_title(self):
        record = self.merge({"head": OLD, "findings": [OPEN]}, [], fixed=["f1"])
        self.assertEqual(record["fixed"][0]["title"], "The retry never stops on a 400")

    def test_the_pass_is_asked_for_one(self):
        self.assertIn('"title": its point in at most 8 words', selfreview.FINDINGS_FILE)


if __name__ == "__main__":
    unittest.main()
