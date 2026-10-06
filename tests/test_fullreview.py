"""Review now is on every PR card and a press runs a full review, on others' PRs and on yours (bin/fullreview.py): a
press is a full pass (Go first only moves one ahead), its prompt starts start-pass with --full, the start step asks only
that the PR is still one to review, and a full private review makes the ticket's table again. The maintainer: "I want
a review button everywhere, so that I could manually trigger a full review, for others' and mine PRs, on the PR
card". No sandbox: plain functions, gh answered here (nothing reaches GitHub)."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import fullreview  # noqa: E402
import prwatch  # noqa: E402
import selfcriteria  # noqa: E402
import selfreview  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
HEAD, NEXT = "1990000aaaa", "2000000bbbb"
TABLE = [{"ac": "1", "says": "Retries three times", "verdict": "met"},
         {"ac": "2", "says": "Drops a message older than max_age", "verdict": "met"},
         {"ac": "3", "says": "Logs each retry", "verdict": "met"}]


class Pressed(unittest.TestCase):

    def test_a_press_is_a_full_review_go_first_only_moves_a_pass_ahead(self):
        self.assertTrue(fullreview.pressed({"asked": True, "full": True}), "Review now")
        self.assertTrue(fullreview.pressed({"asked": True, "retried": True, "full": True}), "its one more try")
        self.assertTrue(fullreview.pressed({"asked": True, "front": True, "full": True}), "Go first on it after")
        self.assertFalse(fullreview.pressed({"asked": True, "front": True}), "Go first alone")
        self.assertFalse(fullreview.pressed({"asked": True}), "an entry from before: as it was, a recheck")
        self.assertFalse(fullreview.pressed({"why": "auto"}), "a pass that came in by itself: a recheck")
        self.assertEqual((fullreview.flag({"full": True}), fullreview.flag({"why": "auto"})), (" --full", ""))

    def test_others_prompt_starts_start_pass_with_full_only_for_a_press(self):
        config = {"tickets_dir": "/t", "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}
        repo = {"name": "api", "repo": "acme/api", "host": "github.com"}
        pressed = background.prompt_of(config, repo, 203, "s1", "/own", "/h", fullreview.flag({"full": True}))
        self.assertIn("Start the pass in one call: /h/watch-prs.py start-pass api 203 s1 --full (it claims", pressed)
        by_itself = background.prompt_of(config, repo, 203, "s1", "/own", "/h", fullreview.flag({"why": "auto"}))
        self.assertIn("Start the pass in one call: /h/watch-prs.py start-pass api 203 s1 (it claims", by_itself)
        self.assertEqual(background.prompt_of(config, repo, 203, "s1", "/own", "/h"), by_itself, "no flag: none")

    def test_start_pass_s_line_keeps_the_rules_for_earlier_comments(self):
        for words in ("pass: a full review (Review now)", "review the whole PR and its ticket as a first review",
                      "a resolved one is never raised again", "each old comment is kept honest"):
            self.assertIn(words, fullreview.LINE)


class Due(unittest.TestCase):
    """The start step's check for a pressed pass: still one to review, nothing new needed."""

    def due(self, private=False, **pr):
        answer = dict({"state": "OPEN", "isDraft": False, "author": {"login": "lena"}, "additions": 30,
                       "deletions": 10}, **pr)
        with mock.patch.object(prwatch, "gh", return_value=answer) as gh:
            line = fullreview.due(API, 203, private)
        self.assertEqual(gh.call_args[0][:6], ("github.com", "pr", "view", "203", "-R", "acme/api"))
        return line

    def test_an_open_pr_is_due_at_any_head(self):
        self.assertEqual(self.due(), "PR 203 (40 lines)")
        self.assertEqual(self.due(private=True, author={"login": "me"}), "PR 203 (40 lines)", "yours, in private")
        self.assertEqual(self.due(private=True, author={"login": "me"}, isDraft=True), "PR 203 (40 lines)",
                         "a draft of yours gets its private review")

    def test_a_pr_closed_merged_a_draft_or_of_the_wrong_owner_is_not(self):
        for pr, private in (({"state": "MERGED"}, False), ({"state": "CLOSED"}, False), ({"isDraft": True}, False),
                            ({"author": {"login": "me"}}, False), ({}, True)):
            with self.subTest(pr=pr, private=private):
                self.assertIsNone(self.due(private, **pr))

    def test_a_pressed_pass_that_is_not_due_any_more_says_why(self):
        self.assertEqual(background.nothing_new({}, API, 203, {"asked": True, "full": True}),
                         "it is closed, a draft or not one to review now")


class KeptInTheQueue(unittest.TestCase):
    """A press's mark stays on its queue entry through a newer event of the PR and Go first on it; Go first alone never
    adds it, and Review now on an entry that waits (for its author, your pushes, the hours) does."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": self.tmp}
        os.makedirs(background.home(self.config))

    def entry(self, number=203):
        [found] = [entry for entry in background.load(background.home(self.config, "queue.json"), [])
                   if entry["pr"] == number]
        return found

    def test_a_press_stays_a_full_review_through_a_newer_event_and_go_first(self):
        background.queue(self.config, API, 203, 8, "auto", asked=True, full=True)
        self.assertTrue(fullreview.pressed(self.entry()))
        background.queue(self.config, API, 203, 9, "auto")              # a push meanwhile: its newer event
        self.assertEqual((self.entry()["lines"], fullreview.pressed(self.entry())), (9, True))
        background.hurry(self.config, API, 203, front=True)             # Go first on it
        self.assertEqual((self.entry().get("front"), fullreview.pressed(self.entry())), (True, True))

    def test_go_first_alone_stays_a_recheck_review_now_on_a_waiting_entry_is_full(self):
        background.queue(self.config, API, 203, 8, "auto")
        background.hurry(self.config, API, 203, front=True)
        self.assertEqual((self.entry().get("asked"), fullreview.pressed(self.entry())), (True, False))
        background.queue(self.config, API, 204, 8, "auto")
        background.hurry(self.config, API, 204)                         # Review now on one waiting for its author
        self.assertTrue(fullreview.pressed(self.entry(204)))

    def test_its_one_more_try_after_its_time_limit_is_full_as_it_was(self):
        for record, full in (({"asked": True, "full": True}, True), ({"asked": True}, False)):   # Go first's: not
            with self.subTest(record=record):
                background.queue(self.config, API, 203, 8, "auto", retried=True, asked=True,
                                 full=fullreview.pressed(record))
                self.assertEqual((self.entry().get("retried"), fullreview.pressed(self.entry())), (True, full))


class Table(unittest.TestCase):
    """A full private review makes the ticket's table again: self-start prints the fetch, self-end keeps its rows."""

    def test_self_start_prints_the_fetch_for_a_full_review_and_the_rows_for_a_recheck(self):
        record = {"head": HEAD, "ticket": "ABC-7", "acs": TABLE}
        again = selfcriteria.start_lines(("ABC-7", "branch"), record, again=True)
        self.assertEqual(len(again), 1)
        self.assertIn("ticket's text: ~/.claude/skills/jira-ticket/jira-fetch.sh ABC-7 prints it", again[0])
        self.assertTrue(selfcriteria.start_lines(("ABC-7", "branch"), record)[0].startswith("acceptance criteria, at "
                                                                                             "1990000"), "a recheck")
        self.assertEqual(selfcriteria.start_lines(("ABC-7", "branch"), record, fetch=False, again=True), [],
                         "the title and description alone: nothing fetched")

    def test_a_full_review_s_table_replaces_the_earlier_one(self):
        record = selfreview.merge(API, 5, None, {"head": HEAD, "findings": [], "ticket": "ABC-7", "acs": TABLE},
                                  "2026-10-06T10:00:00Z")
        rows = [{"ac": "1", "says": "Retries three times", "verdict": "met"},
                {"ac": "2", "says": "Drops a message older than max_age", "verdict": "met"}]
        full = selfreview.merge(API, 5, record, {"head": NEXT, "findings": [], "ticket": "ABC-7", "acs": rows,
                                                 "pass": "full"}, "2026-10-06T11:00:00Z")
        self.assertEqual([row["ac"] for row in full["acs"]], ["1", "2"], "the criteria the full review found, only")
        recheck = selfreview.merge(API, 5, record, {"head": NEXT, "findings": [], "ticket": "ABC-7", "acs": rows,
                                                    "pass": "recheck"}, "2026-10-06T11:00:00Z")
        self.assertEqual([row["ac"] for row in recheck["acs"]], ["1", "2", "3"], "a recheck's rows over the others")
        kept = selfreview.merge(API, 5, record, {"head": NEXT, "findings": [], "ticket": "ABC-7", "pass": "full"},
                                "2026-10-06T11:00:00Z")
        self.assertEqual(kept["acs"], record["acs"], "a full review that wrote no table: the earlier one stays")


if __name__ == "__main__":
    unittest.main()
