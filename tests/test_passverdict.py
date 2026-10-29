"""bin/reviews/passverdict.py: the "verdict:" line start-pass prints says what a pass of the PR's level may end with."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from reviews import passverdict, reviewthreads  # noqa: E402
from reviews import triagenote  # noqa: E402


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

    def test_a_stacked_pr_never_approves_nor_says_ready_for_approval(self):
        """Errors 947cebe28a91, 560b2245c683, b613117f02bf: auth PR 258, into API-4680, was approved."""
        for approve in (True, False):
            with self.subTest(approve=approve):
                line = passverdict.line(settings(approve=approve), into_default=lambda: False)
                self.assertIn("end-pass --verdict comment", line)
                self.assertNotIn("--verdict approve", line)
                self.assertNotIn("ready for approval", line)
                self.assertIn("findings stand: --verdict request", line)

    def test_a_pr_into_the_default_branch_or_one_whose_base_is_unknown_keeps_its_line(self):
        self.assertIn("--verdict approve", passverdict.line(settings(), into_default=lambda: True))
        def unknown():
            raise RuntimeError("no network")
        self.assertIn("--verdict approve", passverdict.line(settings(), into_default=unknown))

    def test_end_pass_refuses_approve_on_a_stacked_pr_only(self):
        self.assertIn("--verdict comment", passverdict.stacked_refused("approve", lambda: False))
        self.assertIsNone(passverdict.stacked_refused("approve", lambda: True))
        self.assertIsNone(passverdict.stacked_refused("request", lambda: False))
        self.assertIsNone(passverdict.stacked_refused("comment", lambda: False))


if __name__ == "__main__":
    unittest.main()


class LeftOpen(unittest.TestCase):
    """Error 481659492fb1: a note restating the one open thread made the verdict say "2 comments"."""
    NOTE = "**Triage — head `36351e1`.**\nOne thing to fix before merge: the build breaks.\n"

    def left_open(self, threads):
        import tempfile
        with tempfile.NamedTemporaryFile("w", suffix=".md") as note:
            note.write(self.NOTE)
            note.flush()
            return passverdict.left_open(threads, "2026-10-26T16:00:00Z", note.name)

    def test_a_note_restating_an_open_thread_is_not_counted_again(self):
        self.assertEqual(self.left_open([{"id": "a", "resolved": False}]), 1)

    def test_a_note_with_asks_and_no_threads_counts_as_one(self):
        self.assertEqual(self.left_open([]), 1)

    def test_a_fixed_in_reply_in_a_thread_the_pass_resolved_is_not_counted(self):
        """Error cb9f8641f729: a recheck's "Fixed in" close-out made "1 comment, nothing blocking"."""
        thread = {"id": "a", "resolved": True, "by": "me", "own": True, "replied": "2026-10-26T16:05:00Z"}
        self.assertEqual(passverdict.left_open([thread], "2026-10-26T16:00:00Z"), 0)

    def test_a_reply_in_a_thread_the_author_resolved_is_counted(self):
        thread = {"id": "a", "resolved": True, "by": "author", "own": False, "replied": "2026-10-26T16:05:00Z"}
        self.assertEqual(passverdict.left_open([thread], "2026-10-26T16:00:00Z"), 1)


class FixedInCloseOut(unittest.TestCase):
    """Error 9c863087a23f: a recheck of two fixed threads, resolved by someone else, still made "2 comments"."""

    def threads(self, resolver):
        reply = {"author": {"login": "me"}, "createdAt": "2026-10-28T07:00:00Z", "body": "Fixed in `abc1234`: x."}
        node = {"id": "a", "isResolved": True, "resolvedBy": {"login": resolver}, "path": "f.py",
                "comments": {"totalCount": 2, "nodes": [{"author": {"login": "me"}}]},
                "latest": {"nodes": [reply]}}
        page = {"data": {"repository": {"pullRequest": {"reviewThreads": {
            "pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": [node]}}}}}
        real = reviewthreads.github.gh
        reviewthreads.github.gh = lambda *args: page
        self.addCleanup(setattr, reviewthreads.github, "gh", real)
        return reviewthreads.my_threads({"repo": "o/r", "host": "h", "me": "me"}, 1)

    def test_a_fixed_in_reply_is_not_counted_whoever_resolved_the_thread(self):
        threads = self.threads("author")
        self.assertEqual(passverdict.left_open(threads, "2026-10-28T06:00:00Z"), 0)

    def test_a_question_in_a_resolved_thread_is_counted(self):
        threads = self.threads("author")
        threads[0]["replied"] = "2026-10-28T07:00:00Z"
        self.assertEqual(passverdict.left_open(threads, "2026-10-28T06:00:00Z"), 1)
