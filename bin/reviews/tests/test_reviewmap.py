"""A teammate's PR you review, on "Where it is" (bin/reviews/reviewstates.py, reviewfacts.py, reviewmap.py): the table and
its drawing are clean, every move of dev/specs/review-states.md has a row, and the PR's history, turned from what the
logs keep (events.log, runs, the passes' moves, GitHub's approvals), gives the rows the map draws. Plain functions, a
temporary folder. Seconds."""
import gzip
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import statecheck, statemachine  # noqa: E402
from reviews import passstates, reviewfacts, reviewmap, reviewstates, runs  # noqa: E402

DAY, NEXT = "2026-10-21", "2026-10-22"
SPEC = [(None, "Queued"), (None, "Your turn"), (None, "Draft"), (None, "Not reviewed"),
        ("Draft", "Queued"), ("Draft", "Your turn"), ("Draft", "Not reviewed"), ("Draft", "Merged"), ("Draft", "Closed"),
        ("Queued", "Reviewing now"), ("Queued", "Your turn"), ("Queued", "Draft"), ("Queued", "Not reviewed"),
        ("Queued", "Merged"), ("Queued", "Closed"),
        ("Your turn", "Reviewing now"), ("Your turn", "Queued"), ("Your turn", "Draft"), ("Your turn", "Not reviewed"),
        ("Your turn", "Merged"), ("Your turn", "Closed"),
        ("Reviewing now", "Author's turn"), ("Reviewing now", "Ready for your approval"),
        ("Reviewing now", "Approved"), ("Reviewing now", "Reviewed, nothing open"), ("Reviewing now", "Your turn"),
        ("Reviewing now", "Queued"), ("Reviewing now", "Draft"), ("Reviewing now", "Not reviewed"),
        ("Reviewing now", "Merged"), ("Reviewing now", "Closed"),
        ("Ready for your approval", "Approved"), ("Ready for your approval", "Author's turn"),
        ("Ready for your approval", "Queued"), ("Ready for your approval", "Your turn"),
        ("Ready for your approval", "Reviewing now"), ("Ready for your approval", "Draft"),
        ("Ready for your approval", "Not reviewed"), ("Ready for your approval", "Merged"),
        ("Ready for your approval", "Closed"),
        ("Author's turn", "Approved"), ("Author's turn", "Queued"), ("Author's turn", "Your turn"),
        ("Author's turn", "Reviewing now"), ("Author's turn", "Draft"), ("Author's turn", "Not reviewed"),
        ("Author's turn", "Merged"), ("Author's turn", "Closed"),
        ("Approved", "Author's turn"), ("Approved", "Queued"), ("Approved", "Your turn"), ("Approved", "Reviewing now"),
        ("Approved", "Draft"), ("Approved", "Not reviewed"), ("Approved", "Merged"), ("Approved", "Closed"),
        ("Reviewed, nothing open", "Approved"), ("Reviewed, nothing open", "Author's turn"),
        ("Reviewed, nothing open", "Queued"), ("Reviewed, nothing open", "Your turn"),
        ("Reviewed, nothing open", "Reviewing now"), ("Reviewed, nothing open", "Draft"),
        ("Reviewed, nothing open", "Not reviewed"), ("Reviewed, nothing open", "Merged"),
        ("Reviewed, nothing open", "Closed"),
        ("Not reviewed", "Draft"), ("Not reviewed", "Queued"), ("Not reviewed", "Your turn"),
        ("Not reviewed", "Author's turn"), ("Not reviewed", "Approved"), ("Not reviewed", "Ready for your approval"),
        ("Not reviewed", "Reviewed, nothing open"), ("Not reviewed", "Merged"), ("Not reviewed", "Closed")]


def stamp(minute, hour, day=DAY):
    return f"{day}T{hour:02d}:{minute:02d}:00Z"


class ReviewMap(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-reviewmap-")
        self.addCleanup(shutil.rmtree, self.folder, True)

    def event(self, at, text, decision="auto"):
        with open(os.path.join(self.folder, "events.log"), "a") as out:
            out.write(f"{at} api PR 127 (+4/-1): {text} · review: {decision}\n")

    def run_of(self, start, end, outcome="nothing new", findings=0, kind="recheck"):
        runs.save(self.folder, "api", 127, {"kind": kind, "head": "9c5502d", "startedAt": start, "endedAt": end,
                                                "outcome": outcome, "tone": "amber" if findings else "green",
                                                "findings": findings})

    def kept_round(self, start, end):
        key = "api#127@9c5502d"
        statemachine.seen(self.folder, passstates.REVIEW, key, "running", "session", at=start)
        statemachine.seen(self.folder, passstates.REVIEW, key, "ended", "session", at=end)

    def card(self, **more):
        return dict({"number": 127, "author": "sam", "authorName": "Sam", "turn": "done",
                     "reviewDecision": "APPROVED", "approvedTimes": [stamp(29, 10, NEXT)]}, **more)

    def answer(self, card, merged=()):
        status = lambda: {"repos": [{"name": "api", "prs": [card] if card else []}],  # noqa: E731
                          "merged": {"prs": list(merged), "mine": []}}
        return reviewmap.answer(self.folder, "api", "127", status)

    def api_127(self):
        self.event(stamp(58, 15), "new PR by sam: Pricing rules")
        self.run_of(stamp(58, 15), stamp(4, 16), "2 findings", 2, "full")
        self.event(stamp(7, 16), "new replies or reviews from sam")
        self.kept_round(stamp(7, 16), stamp(10, 16))
        self.event(stamp(36, 17), "new replies or reviews from sam")
        self.kept_round(stamp(36, 17), stamp(40, 17))
        self.event(stamp(58, 21), "pushed 9c5502d -> a1b2c3d")
        self.run_of(stamp(0, 22), stamp(5, 22))
        self.event(stamp(35, 11, NEXT), "new replies or reviews from lena")
        self.run_of(stamp(36, 11, NEXT), stamp(37, 11, NEXT))

    def test_the_table_and_its_layout_draw_clean(self):
        self.assertEqual(statecheck.check(reviewstates.PARTS), [])

    def test_every_move_of_the_spec_has_a_row(self):
        rows = reviewstates.REVIEWED.rows
        missing = [pair for pair in SPEC if not any(pair[0] in row.frm and row.to == pair[1] for row in rows)]
        self.assertEqual(missing, [])

    def test_api_127s_history(self):
        self.api_127()
        code, got = self.answer(self.card())
        self.assertEqual(code, 200)
        done = {row["state"]: row for row in got["done"]}
        self.assertEqual({state: row["count"] for state, row in done.items()},
                         {"Queued": 5, "Reviewing now": 5, "Author's turn": 4})
        self.assertEqual(len(done["Reviewing now"]["rounds"]), 5)
        self.assertEqual(done["Reviewing now"]["rounds"][0],
                         {"at": stamp(58, 15), "kind": "full", "outcome": "2 findings"})
        self.assertEqual(done["Reviewing now"]["rounds"][1]["outcome"], "outcome not kept")
        self.assertEqual((got["now"]["state"], got["now"]["since"]), ("Approved", stamp(37, 11, NEXT)))
        self.assertEqual([row["state"] for row in got["toGo"]], ["Merged"])
        self.assertEqual((got["author"], got["review"], got["partial"]), ("Sam", "api#127", False))
        self.assertIn("reviewed:Reviewing now>Approved", got["taken"])

    def test_a_comments_only_pass_with_nothing_open_is_reviewed_nothing_open(self):
        self.event(stamp(0, 9), "new PR by sam: Pricing rules")
        self.run_of(stamp(1, 9), stamp(5, 9), kind="full")
        card = {"number": 127, "author": "sam", "turn": "done", "commentsClean": stamp(5, 9), "level": "comments"}
        code, got = self.answer(card)
        self.assertEqual((code, got["now"]["state"], got["now"]["since"]), (200, "Reviewed, nothing open", stamp(5, 9)))
        self.assertEqual(got["author"], "sam")

    def test_a_history_that_starts_late_is_partial_and_kept_from_its_first_fact(self):
        self.run_of(stamp(1, 9), stamp(5, 9), "1 finding", 1, "full")
        code, got = self.answer({"number": 127, "author": "sam", "turn": "author"})
        self.assertEqual((code, got["partial"], got["keptFrom"]), (200, True, stamp(1, 9)))
        self.assertEqual(got["now"]["state"], "Author's turn")

    def test_a_card_that_disagrees_with_the_history_gets_one_more_move_by_check(self):
        self.run_of(stamp(1, 9), stamp(5, 9), kind="full")
        card = {"number": 127, "author": "sam", "turn": "queued", "activeAt": stamp(30, 9)}
        code, got = self.answer(card)
        self.assertEqual((got["now"]["state"], got["now"]["since"]), ("Queued", stamp(30, 9)))

    def test_a_resolved_thread_is_news_and_a_claim_after_a_runs_start_is_not_another_round(self):
        self.event(stamp(0, 9), "new PR by sam: Pricing rules")
        self.run_of(stamp(1, 9), stamp(5, 9), "1 finding", 1, "full")
        self.kept_round(stamp(2, 9), stamp(5, 9))          # the session's claim, 60 s after the run's start: the same round
        self.event(stamp(20, 9), "lena resolved 2 of your comments")
        code, got = self.answer({"number": 127, "author": "sam", "turn": "queued", "activeAt": stamp(20, 9)})
        done = {row["state"]: row for row in got["done"]}
        self.assertEqual(len(done["Reviewing now"]["rounds"]), 1)
        self.assertEqual(got["now"]["state"], "Queued")
        self.assertEqual(done["Author's turn"]["count"], 1)
        self.assertEqual(got["now"]["since"], stamp(20, 9), "the resolve put it in line, not a check")

    def test_news_that_lands_in_a_pass_is_applied_at_its_end(self):
        self.event(stamp(0, 9), "new PR by sam: Pricing rules")
        self.run_of(stamp(1, 9), stamp(10, 9), "1 finding", 1, "full")
        self.event(stamp(5, 9), "pushed 9c5502d -> a1b2c3d")
        code, got = self.answer({"number": 127, "author": "sam", "turn": "queued", "activeAt": stamp(5, 9)})
        self.assertEqual((got["now"]["state"], got["now"]["since"]), ("Queued", stamp(10, 9)))
        self.assertEqual(dict((row["state"], row["count"]) for row in got["done"]), {"Reviewing now": 1, "Author's turn": 1})

    def test_the_check_move_is_never_older_than_the_last_move(self):
        self.run_of(stamp(1, 9), stamp(10, 9), kind="full")
        code, got = self.answer({"number": 127, "author": "sam", "turn": "queued", "activeAt": stamp(0, 9)})
        self.assertEqual(got["now"]["since"], stamp(10, 9))

    def test_a_pr_on_no_card_is_a_404(self):
        code, got = self.answer(None)
        self.assertEqual((code, got["ok"]), (404, False))
        code, got = self.answer(None, merged=[{"repo": "api", "number": 127, "author": "sam", "mergedAt": stamp(0, 12)}])
        self.assertEqual((code, got["now"]["state"], got["toGo"]), (200, "Merged", []))


class EventLines(unittest.TestCase):
    def test_yesterdays_events_are_read(self):
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)
        os.makedirs(os.path.join(folder, "archive"))
        with gzip.open(os.path.join(folder, "archive", "events-2026-10-28.log.gz"), "wt") as out:
            out.write("2026-10-28T20:00:00Z api PR 7 (9 lines): pushed abc · review: auto\n")
        with open(os.path.join(folder, "events.log"), "w") as out:
            out.write("2026-10-29T08:00:00Z api PR 7 (9 lines): new replies from jo\n")
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-29T10:00:00Z"}):
            lines = reviewfacts.event_lines(folder)
        self.assertEqual(lines[("api", 7)], [("2026-10-28T20:00:00Z", "pushed abc", "auto"),
                                             ("2026-10-29T08:00:00Z", "new replies from jo", "")])


if __name__ == "__main__":
    unittest.main()
