"""bin/passverdict.py: the "verdict:" line start-pass prints says what a pass of the PR's level may end with."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import passverdict  # noqa: E402
import triagenote  # noqa: E402


def settings(level="full", approve=True):
    return {"pass_level": level, "auto_approve": approve, "why": {"auto_approve": "the repo api"}}


class Verdict(unittest.TestCase):

    def test_comments_only_never_approves_nor_requests_changes(self):
        line = passverdict.line(settings("comments"))
        self.assertIn("end with end-pass --verdict comment", line)
        self.assertNotIn("--verdict approve", line)

    def test_a_full_review_that_approves_by_itself_approves_when_nothing_is_outstanding(self):
        self.assertEqual(passverdict.line(settings()), "nothing outstanding: end-pass --verdict approve; findings "
                                                       "stand: --verdict request" + triagenote.ALONE)

    def test_with_approve_by_itself_off_the_approval_is_the_persons_and_says_who_set_it(self):
        line = passverdict.line(settings(approve=False))
        self.assertIn("Approve by itself is off (set by the repo api)", line)
        self.assertIn("end-pass --verdict comment (\"ready for approval\")", line)
        self.assertTrue(line.endswith(triagenote.ALONE))

    def test_it_names_an_ask_on_the_title_and_never_one_on_the_description(self):
        """Item: a pass asked for an empty description; the maintainer, 2026-10-13: "since when it's so important that
        a PR has a description, that we are reviewing?". Someone else's PR: its description is not reviewed."""
        for line in (passverdict.line(settings()), passverdict.line(settings(approve=False))):
            with self.subTest(line=line):
                self.assertIn("\"One ask on the title.\"", line)
                self.assertNotIn("ask on the description", line)
                self.assertIn("the description is not reviewed: never an ask about it", line)


if __name__ == "__main__":
    unittest.main()
