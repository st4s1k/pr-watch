"""Which of a reviewer's reviews GitHub counts in a PR's review decision (bin/reviewdecision.py): the latest
decisive one. No sandbox: plain functions."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import reviewdecision  # noqa: E402


def review(number, state, login="octo", minute=0):
    return {"id": number, "user": {"login": login}, "state": state, "submitted_at": f"2026-09-25T09:{minute:02}:00Z"}


class Decisive(unittest.TestCase):

    def test_a_dismissal_counts_and_a_comment_or_a_draft_does_not(self):
        """A lock dismissed after an approval is the latest that counts: the approval no longer does."""
        reviews = [review(3, "COMMENTED", minute=3), review(1, "APPROVED"), review(2, "DISMISSED", minute=2),
                   review(4, "PENDING", minute=4)]
        self.assertEqual([found["id"] for found in reviewdecision.decisive_of(reviews, "octo")], [1, 2])

    def test_only_the_reviewer_s_own_oldest_first_the_id_breaking_a_tie(self):
        reviews = [review(6, "APPROVED"), review(5, "CHANGES_REQUESTED"), review(7, "APPROVED", login="lena", minute=9)]
        self.assertEqual([found["id"] for found in reviewdecision.decisive_of(reviews, "octo")], [5, 6])


if __name__ == "__main__":
    unittest.main()
