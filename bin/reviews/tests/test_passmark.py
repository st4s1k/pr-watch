"""A PR's mark (bin/reviews/passmark.py) as plain functions: what is news since it, and what a pass's end records. Its
reads of GitHub go through the gh its caller gives (watch-prs.py: prwatch.gh), here a table. Seconds."""
import os
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from reviews import passmark  # noqa: E402


class News(unittest.TestCase):
    """Seen: another reviewer's bare approval started a second pass that found nothing new, and the card sat in Your
    turn with "<them> replied" and Review now."""

    def test_an_approval_with_no_text_also_dismissed_since_is_wordless(self):
        for state, body in (("APPROVED", ""), ("APPROVED", None), ("APPROVED", " \n "), ("DISMISSED", "")):
            with self.subTest(state=state, body=body):
                self.assertTrue(passmark.wordless({"state": state, "body": body}))

    def test_an_approval_with_text_a_change_request_and_a_comment_are_not(self):
        for review in ({"state": "APPROVED", "body": "LGTM, but see the retry."},
                       {"state": "DISMISSED", "body": "No."}, {"state": "CHANGES_REQUESTED", "body": ""},
                       {"state": "COMMENTED", "body": ""}):
            with self.subTest(review=review):
                self.assertFalse(passmark.wordless(review))

    def test_others_since_leaves_out_a_silent_approval_and_counts_one_with_comments(self):
        """mia's comment was drafted before the mark and sent with her approval after it: asked by the review's id."""
        repo = {"host": "github.com", "repo": "acme/api", "me": "octo-reviewer"}
        review = lambda number, login, at, body, state="APPROVED": {
            "id": number, "user": {"login": login}, "state": state, "submitted_at": at, "body": body}
        reviews = [review(1, "james", "2026-10-05T14:17:00Z", ""), review(2, "mia", "2026-10-05T14:18:00Z", ""),
                   review(3, "lena", "2026-10-05T14:19:00Z", "ok"), review(4, "anna", "2026-10-05T14:00:00Z", "ok"),
                   review(5, "bo", "2026-10-05T14:20:00Z", "", "DISMISSED"),
                   review(6, "octo-reviewer", "2026-10-05T14:21:00Z", "Done.", "COMMENTED")]
        answers = {"repos/acme/api/pulls/215/reviews/2/comments": [{"user": {"login": "mia"},
                                                                    "created_at": "2026-10-05T14:05:00Z"}]}
        asked = []
        gh = lambda host, api, path: asked.append(path.split("?")[0]) or answers.get(asked[-1])  # noqa: E731
        mark, noted = {"head": "abc", "at": "2026-10-05T14:12:00Z"}, {}
        self.assertEqual(passmark.others_since(gh, repo, 215, mark, reviews, noted), ["lena", "mia"],
                         "james and bo approved with nothing (bo's dismissed since); anna's is old; yours never counts")
        self.assertEqual(sorted(path for path in asked if "/reviews/" in path),
                         [f"repos/acme/api/pulls/215/reviews/{number}/comments" for number in (1, 2, 5)],
                         "only an approval with no text after the mark is asked about")
        self.assertEqual(noted, {"215": ("2026-10-05T14:12:00Z", [1, 5])})
        state = {"215": dict(mark)}
        passmark.keep_silent(state, noted)
        self.assertEqual(state["215"]["silent"], [1, 5])
        del asked[:]
        noted = {}
        self.assertEqual(passmark.others_since(gh, repo, 215, state["215"], reviews, noted), ["lena", "mia"])
        self.assertEqual([path for path in asked if "/reviews/" in path],
                         ["repos/acme/api/pulls/215/reviews/2/comments"], "the ones the mark keeps are not asked again")
        self.assertEqual(noted, {})

    def test_keep_silent_skips_a_mark_made_again_meanwhile(self):
        state = {"215": {"head": "abc", "at": "2026-10-05T14:30:00Z"}}
        passmark.keep_silent(state, {"215": ("2026-10-05T14:12:00Z", [1]), "216": ("2026-10-05T14:12:00Z", [2])})
        self.assertEqual(state, {"215": {"head": "abc", "at": "2026-10-05T14:30:00Z"}})

    def test_the_since_line_only_at_the_head_already_reviewed(self):
        mark = {"head": "8580264abc", "at": "2026-10-05T14:12:00Z", "clean": True}
        self.assertEqual(passmark.since_line(mark, "8580264abc"),
                         "since: 8580264 was reviewed at 2026-10-05T14:12:00Z; this pass is for what came since (a "
                         "reply, a review, a resolved thread), not a duplicate: read that, then end as usual, also "
                         "when it asks for nothing (end-pass marks it, so it is not news again; --no-mark is for an "
                         "early stop only)")
        for earlier, head in ((mark, "9990000"), (None, "8580264abc"), ({}, "8580264abc")):
            with self.subTest(earlier=earlier, head=head):
                self.assertIsNone(passmark.since_line(earlier, head))


class NoMark(unittest.TestCase):
    """--no-mark is for an early stop only: a pass that ran to its end records its mark."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def status(self, text):
        path = os.path.join(self.folder, f"status-{text.split()[0]}")
        with open(path, "w") as out:
            out.write(text)
        return path

    def test_a_verdict_or_a_note_ends_a_pass_that_ran(self):
        for verdict in ("approve", "request", "comment"):
            with self.subTest(verdict=verdict):
                self.assertEqual(passmark.no_mark_refused(verdict, None, None),
                                 f"--verdict {verdict} ends a pass that ran to its end")
        self.assertEqual(passmark.no_mark_refused("none", "note.md", None),
                         "a triage note ends a pass that ran to its end")

    def test_the_status_at_its_last_step_ends_a_pass_that_ran(self):
        self.assertEqual(passmark.no_mark_refused("none", None, self.status("6 posting the verdict\n")),
                         "its status is at step 6, Verdict: its steps are done")

    def test_an_early_stop_is_not_refused(self):
        for status in (None, self.status("3 reading the code\n"), self.status("5 posting comments\n"),
                       os.path.join(self.folder, "none")):
            with self.subTest(status=status):
                self.assertIsNone(passmark.no_mark_refused("none", None, status))


class Carried(unittest.TestCase):
    EARLIER = {"head": "abc", "at": "2026-10-05T14:12:00Z", "ready": True, "clean": True, "threads": {"open": 0}}

    def test_no_verdict_at_the_same_head_keeps_what_the_earlier_pass_found(self):
        self.assertEqual(passmark.carried(self.EARLIER, "abc", "none"), {"ready": True, "clean": True})
        self.assertEqual(passmark.carried(dict(self.EARLIER, held="conflicts with main"), "abc", "none")["held"],
                         "conflicts with main")

    def test_a_verdict_a_new_head_or_a_mark_by_hand_keeps_nothing(self):
        for head, verdict in (("abc", "request"), ("abc", "comment"), ("def", "none"), ("abc", None)):
            with self.subTest(head=head, verdict=verdict):
                self.assertEqual(passmark.carried(self.EARLIER, head, verdict), {})
        self.assertEqual(passmark.carried(None, "abc", "none"), {})

    def test_your_dropped_approval_stays_with_no_verdict_and_with_findings_that_stand_again(self):
        """A second pass at the head finds the first one's lock before its own, not your approval: the mark keeps
        that it is gone, so the card still offers Approve again."""
        earlier = {"head": "abc", "at": "2026-10-05T14:12:00Z", "dropped": "abc"}
        for verdict in ("none", "request"):
            with self.subTest(verdict=verdict):
                self.assertEqual(passmark.carried(earlier, "abc", verdict), {"dropped": "abc"})
        for head, verdict in (("abc", "comment"), ("abc", "approve"), ("def", "request"), ("abc", None)):
            with self.subTest(head=head, verdict=verdict):
                self.assertEqual(passmark.carried(earlier, head, verdict), {}, "nothing stands, or a new head")


class Found(unittest.TestCase):

    def test_what_a_pass_found_the_false_ones_left_out(self):
        self.assertEqual(passmark.found(), {})
        self.assertEqual(passmark.found(ready=True), {"ready": True, "clean": True})
        self.assertEqual(passmark.found(held="conflicts with main"), {"held": "conflicts with main", "clean": True})
        self.assertEqual(passmark.found(clean=True), {"clean": True})
        self.assertEqual(passmark.found(dropped="abc"), {"dropped": "abc"}, "findings stand: not clean")


if __name__ == "__main__":
    unittest.main()
