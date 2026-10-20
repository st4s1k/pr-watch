"""Which of a reviewer's reviews GitHub counts in a PR's review decision (bin/core/reviewdecision.py): the latest
decisive one. No sandbox: plain functions."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import reviewdecision  # noqa: E402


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


def on(head, number, state, **kw):
    """A review at the commit `head`."""
    return dict(review(number, state, **kw), commit_id=head)


class Dropped(unittest.TestCase):
    """The approval a pass's lock took out of the count: what end-pass puts back (bin/passapproval.py)."""

    def test_the_approval_just_before_the_lock_at_its_head_is_the_one_dropped(self):
        reviews = [on("2150000", 1, "APPROVED"), review(5, "COMMENTED", minute=1), review(2, "DISMISSED", minute=2)]
        self.assertEqual(reviewdecision.dropped_by(reviews, "octo", 2, "2150000")["id"], 1,
                         "a comment between counts for nothing")
        self.assertEqual(reviewdecision.dropped_by(reviews, "octo", "2", "2150000")["id"], 1,
                         "the lock's id as a file keeps it")

    def test_nothing_was_dropped_with_no_approval_one_at_an_older_head_or_one_after_the_lock(self):
        lock, approved = review(2, "DISMISSED", minute=2), on("2150000", 1, "APPROVED")
        for reviews, why in (([lock], "no approval before the lock"),
                             ([on("1111111", 1, "APPROVED"), lock], "an approval at an older head"),
                             ([on("2150000", 1, "CHANGES_REQUESTED"), lock], "a change request before the lock"),
                             ([approved, lock, on("2150000", 3, "APPROVED", minute=3)], "approved again after it"),
                             ([approved, review(2, "DISMISSED", login="lena", minute=2)], "the lock is not ours")):
            self.assertIsNone(reviewdecision.dropped_by(reviews, "octo", 2, "2150000"), why)


def gh(login, state, minute=0, commit="b687840"):
    return {"author": {"login": login}, "state": state, "commit": {"oid": commit},
            "submittedAt": f"2026-10-16T13:{minute:02}:05Z"}


class Latest(unittest.TestCase):

    def test_an_empty_latest_reviews_takes_each_reviewer_s_last_decisive_review_from_reviews(self):
        """Bug (2026-10-16): GitHub Enterprise left a PR's latestReviews empty, its reviews held an approval
        of the head, and Merge waited for it."""
        pr = {"latestReviews": [], "reviews": [gh("ana", "COMMENTED"), gh("ana", "APPROVED", 1),
                                               gh("ana", "COMMENTED", 2), gh("lena", "PENDING", 3)]}
        self.assertEqual([(r["author"]["login"], r["state"]) for r in reviewdecision.latest(pr)],
                         [("ana", "APPROVED")])

    def test_latest_reviews_wins_for_a_reviewer_it_names_and_a_commenter_only_keeps_the_comment(self):
        pr = {"latestReviews": [gh("octo", "CHANGES_REQUESTED", 5)],
              "reviews": [gh("octo", "APPROVED", 1), gh("lena", "COMMENTED", 2)]}
        self.assertEqual([(r["author"]["login"], r["state"]) for r in reviewdecision.latest(pr)],
                         [("octo", "CHANGES_REQUESTED"), ("lena", "COMMENTED")])

    def test_an_approval_with_an_empty_commit_takes_the_commit_of_that_reviewer_s_newest_approval_in_reviews(self):
        """Bug (2026-10-20): GitHub Enterprise gave latestReviews' approval an empty commit, reviews had it, and
        Merge waited for an approval it had."""
        pr = {"latestReviews": [gh("ana", "APPROVED", 5, commit="")],
              "reviews": [gh("ana", "APPROVED", 1, commit="1111111"), gh("ana", "APPROVED", 4, commit="3fae635"),
                          gh("ana", "COMMENTED", 6, commit="9999999"), gh("lena", "APPROVED", 2, commit="2222222")]}
        got = reviewdecision.latest(pr)
        self.assertEqual([(r["author"]["login"], r["commit"]["oid"]) for r in got],
                         [("ana", "3fae635"), ("lena", "2222222")])

    def test_an_approval_with_no_commit_in_either_list_stays_empty(self):
        pr = {"latestReviews": [{"author": {"login": "ana"}, "state": "APPROVED", "commit": None}],
              "reviews": [gh("ana", "APPROVED", 1, commit="")]}
        self.assertFalse((reviewdecision.latest(pr)[0].get("commit") or {}).get("oid"))


if __name__ == "__main__":
    unittest.main()
