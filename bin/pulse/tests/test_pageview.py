"""The pulse page's words, from a fixed log and fixed cards (bin/pulse/pageview.py, visit.py, api.page): today's moves
newest first, the top line's words since your last visit with their moves, one line per repo with main's CI, the 3
PRs waiting longest; where the counts start (the last visit today, else the working hours' start, else the day's
start); the visits kept. Plain functions in a temporary state folder, in Tokyo's time (no summer time): no install,
no dashboard, no Chrome."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from pulse import api, logfile, visit  # noqa: E402
from zone import local_zone  # noqa: E402

NOW = datetime(2026, 10, 9, 8, 59, tzinfo=timezone.utc)   # 17:59 in Tokyo; its day began 2026-10-08T15:00:00Z
DAY = "2026-10-08T15:00:00Z"
HOURS = {"on": True, "from": "08:00"}                   # the host's working_hours(): 08:00 Tokyo is 23:00Z the day before
LINES = [                                               # pulse.log, oldest first
    {"at": "2026-10-08T14:00:00Z", "repo": "api", "pr": 7, "kind": "merged", "who": "sam", "mine": False},   # yesterday
    {"at": "2026-10-09T00:41:00Z", "repo": "web", "pr": 225, "kind": "new", "who": "alex", "mine": False},
    {"at": "2026-10-09T05:02:00Z", "repo": "web", "pr": None, "kind": "main-red", "who": None, "mine": False, "check": "test"},
    {"at": "2026-10-09T07:58:00Z", "repo": "docs", "pr": 90, "kind": "pushed", "who": "me", "mine": True},
    {"at": "2026-10-09T08:12:00Z", "repo": "api", "pr": 309, "kind": "red", "who": None, "mine": False, "check": "build"},
    {"at": "2026-10-09T08:31:00Z", "repo": "api", "pr": 312, "kind": "approved", "who": "me", "mine": False},
    {"at": "2026-10-09T08:39:00Z", "repo": "api", "pr": 89, "kind": "merged", "who": "sam", "mine": False},
]


def pr(number, turn, active, ci="green", author="lena", name=""):
    return {"number": number, "turn": turn, "activeAt": active, "ci": {"state": ci}, "author": author, "authorName": name}


REPOS = [                                               # the page's repos, as /api/status gives them
    {"name": "api", "mainCi": {"state": "green"}, "prs": [pr(309, "author", "2026-10-09T08:12:00Z", ci="red")]},
    {"name": "web", "mainCi": {"state": "red", "redSince": "2026-10-09T05:02:00Z"},
     "prs": [pr(225, "author", "2026-10-06T08:59:00Z", author="alex", name="Alex Kim"), pr(230, "me", "2026-10-07T08:59:00Z"),
             pr(231, "done", "2026-10-05T08:59:00Z"), pr(232, "reviewing", "2026-10-04T08:59:00Z")]},
    {"name": "docs", "mainCi": {"state": "none"}, "prs": []},
    {"name": "lib", "prs": []},                         # main never read: a repo read before main's CI came
    {"name": "ops", "mainCi": {"state": "running"}, "prs": [pr(5, "ready", "2026-10-08T08:59:00Z")]},
]
MINE = [{"repo": "docs", "number": 90, "activeAt": "2026-10-09T04:59:00Z", "ci": {"state": "green"}}]


class PageWords(unittest.TestCase):

    def setUp(self):
        local_zone(self, "Asia/Tokyo")
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        with open(os.path.join(self.state, logfile.NAME), "w", encoding="utf-8") as log:
            log.write(logfile.text(LINES))
        self.config = {"state_dir": self.state, "repos": [{"name": r["name"], "me": "me"} for r in REPOS]}

    def page(self, hours=HOURS, checked="2026-10-09T08:58:30Z"):
        return api.page(self.config, REPOS, MINE, hours, checked, NOW)

    def test_today_lists_each_move_newest_first_with_its_words_and_card(self):
        today = self.page()["today"]
        self.assertEqual([(row["what"], row["who"], row["when"]) for row in today], [
            ("api #89 merged", "by sam", "17:39 · 20 min ago"),
            ("api #312 approved", "by you", "17:31"),
            ("api #309: build failed", "required", "17:12"),
            ("docs #90: new push", "by you", "16:58"),
            ("web main: test failed", "", "14:02"),
            ("web #225: new PR", "by Alex Kim", "09:41")])   # an author's name from the cards; yesterday's merge is not today
        self.assertEqual([(row["icon"], row["tone"]) for row in today],
                         [("merge", "mg"), ("check", "ok"), ("cross", "red"), ("commit", ""), ("cross", "red"), ("plus", "")])
        self.assertEqual(today[3]["link"], {"repo": "docs", "pr": 90, "mine": True})    # yours: My PRs' card
        self.assertEqual(today[4]["link"], {"repo": "web", "pr": None, "mine": False})  # main: the repo's tab

    def test_the_top_line_counts_since_the_last_visit_and_each_word_lists_its_moves(self):
        visit.seen(self.state, datetime(2026, 10, 9, 5, 0, tzinfo=timezone.utc))      # 14:00: the new PR of 09:41 was seen
        found = self.page()
        self.assertEqual(found["sinceText"], "Since 14:00")
        self.assertEqual([(w["text"], w["tone"]) for w in found["words"]], [
            ("1 pushed", ""), ("1 approved", ""), ("1 merged", ""), ("1 went red", "red"), ("1 main went red", "red")])
        self.assertEqual({w["kind"]: [found["today"][at]["what"] for at in w["moves"]] for w in found["words"]}, {
            "pushed": ["docs #90: new push"], "approved": ["api #312 approved"], "merged": ["api #89 merged"],
            "red": ["api #309: build failed"], "main-red": ["web main: test failed"]})
        self.assertEqual(len(found["today"]), 6)        # Today still shows the whole day

    def test_before_the_days_first_visit_it_counts_from_the_working_hours_start(self):
        visit.seen(self.state, datetime(2026, 10, 8, 12, 0, tzinfo=timezone.utc))     # yesterday, 21:00
        found = self.page()
        self.assertEqual((found["since"], found["sinceText"]), ("2026-10-08T23:00:00Z", "Since 08:00"))
        self.assertEqual(found["words"][0]["text"], "1 new")
        self.assertEqual(self.page(hours={"on": False, "from": "08:00"})["sinceText"], "Since 00:00")   # off: the day

    def test_one_line_per_repo_says_mains_ci_the_open_prs_and_the_oldest_or_the_red(self):
        self.assertEqual([(line["name"], line["main"]["text"], line["main"]["tone"], " · ".join(line["rest"]))
                          for line in self.page()["repos"]], [
            ("api", "main green", "ok", "1 open · 1 red"),                 # a red PR takes the oldest's place
            ("web", "main red since 14:02", "red", "4 open · oldest 5 d"),   # every open PR: #232 runs a review
            ("docs", "no CI on main", "", "1 open · oldest 4 h"),        # your PR counts with the others
            ("lib", "main not read yet", "", "nothing open"),
            ("ops", "main running", "", "1 open · oldest 1 d")])
        self.assertEqual(self.page()["repos"][1]["link"], {"repo": "web", "pr": None, "mine": False})

    def test_waiting_longest_lists_the_three_prs_that_wait_on_someone_with_no_move_for_the_longest(self):
        self.assertEqual([(line["name"], " · ".join(line["parts"])) for line in self.page()["waiting"]], [
            ("web #225", "author's turn · no move 3 d"),
            ("web #230", "your turn · no move 2 d"),
            ("ops #5", "ready for your approval · no move 1 d")])     # approved, drafts and running reviews wait on no one
        self.assertEqual(self.page()["waiting"][0]["link"], {"repo": "web", "pr": 225, "mine": False})

    def test_it_says_when_the_last_check_ended(self):
        self.assertEqual(self.page()["checked"], "checked 17:58")
        self.assertEqual(self.page(checked=None)["checked"], "no check yet")

    def test_a_quiet_day_has_no_words_and_no_rows(self):
        os.remove(os.path.join(self.state, logfile.NAME))
        found = self.page()
        self.assertEqual((found["words"], found["today"]), ([], []))


class Since(unittest.TestCase):
    """Where the counts start."""

    def setUp(self):
        local_zone(self, "Asia/Tokyo")

    def test_the_last_visit_when_it_was_today(self):
        self.assertEqual(visit.since("2026-10-09T00:10:00Z", "08:00", NOW), "2026-10-09T00:10:00Z")
        self.assertEqual(visit.since("2026-10-08T15:30:00Z", "08:00", NOW), "2026-10-08T15:30:00Z")   # 00:30, before the hours

    def test_else_the_working_hours_start_once_it_has_come(self):
        self.assertEqual(visit.since("2026-10-08T12:00:00Z", "08:00", NOW), "2026-10-08T23:00:00Z")   # yesterday's visit
        self.assertEqual(visit.since(None, "08:00", NOW), "2026-10-08T23:00:00Z")
        self.assertEqual(visit.since("2026-10-09T09:30:00Z", "08:00", NOW), "2026-10-08T23:00:00Z")   # a visit after now

    def test_else_the_days_start(self):
        self.assertEqual(visit.since(None, None, NOW), DAY)                    # working hours off
        self.assertEqual(visit.since(None, "19:00", NOW), DAY)                 # they start later today
        self.assertEqual(visit.since(None, "bad", NOW), DAY)


class Visits(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)

    def test_a_visit_is_kept_and_read_back(self):
        self.assertIsNone(visit.last(self.state))
        api.seen(self.state, NOW)
        self.assertEqual(visit.last(self.state), "2026-10-09T08:59:00Z")
        with open(os.path.join(self.state, api.FOLDER, api.VISIT), encoding="utf-8") as kept:
            self.assertEqual(json.load(kept), {"at": "2026-10-09T08:59:00Z"})

    def test_a_file_that_does_not_read_is_no_visit(self):
        os.makedirs(os.path.join(self.state, api.FOLDER))
        with open(visit.path(self.state), "w", encoding="utf-8") as broken:
            broken.write("{half")
        self.assertIsNone(visit.last(self.state))


if __name__ == "__main__":
    unittest.main()
