"""bin/reviews/commentfooter.py: the last line of a review comment shows only where the pass may approve."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from reviews import commentfooter  # noqa: E402


def fails():
    raise RuntimeError("GitHub did not answer")


class Footer(unittest.TestCase):
    """The maintainer: "only when the app can approve, then post it"."""

    def test_a_full_review_that_approves_by_itself_into_the_default_branch_gets_the_line(self):
        self.assertEqual(commentfooter.line("full", True, lambda: True), commentfooter.LINE)
        self.assertIn("won't hold back its approval", commentfooter.LINE)

    def test_comments_only_or_the_approval_the_persons_gets_none_and_asks_nothing(self):
        asked = []
        self.assertIsNone(commentfooter.line("comments", True, lambda: asked.append(1) or True))
        self.assertIsNone(commentfooter.line("full", False, lambda: asked.append(1) or True))
        self.assertEqual(asked, [])

    def test_a_pr_into_another_branch_or_a_base_that_cannot_be_read_gets_none(self):
        self.assertIsNone(commentfooter.line("full", True, lambda: False))
        self.assertIsNone(commentfooter.line("full", True, fails))


if __name__ == "__main__":
    unittest.main()
