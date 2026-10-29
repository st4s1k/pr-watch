"""Which waiting PRs Auto review takes again once what held them has gone (bin/reviews/autoagain.py): the last decision
of events.log (its kept days and today's), what held a PR, who is busy, the PRs to decide again. Plain functions and a
temporary folder. Seconds."""
import gzip
import json
import os
import re
import shutil
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from reviews import api as reviews  # noqa: E402

FIRST_LOOK = "notify only (first look)"                # FIRST_LOOK

def size_of(text):
    found = re.search(r"\((\d+) lines\)", text)
    return int(found.group(1)) if found else None


NOW = {"PR_WATCH_NOW": "2026-10-29T10:00:00Z"}


class AutoAgain(unittest.TestCase):
    def setUp(self):
        patched = mock.patch.dict(os.environ, NOW)
        patched.start()
        self.addCleanup(patched.stop)

    def folder(self):
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)
        return folder

    def state(self, events=(), queue=(), sessions=None):
        folder = self.folder()
        with open(os.path.join(folder, "events.log"), "w") as out:
            out.writelines(f"2026-10-29T10:00:00Z {line}\n" for line in events)
        os.makedirs(os.path.join(folder, "background"))
        with open(os.path.join(folder, "background", "queue.json"), "w") as out:
            json.dump(list(queue), out)
        with open(os.path.join(folder, "background", "sessions.json"), "w") as out:
            json.dump(sessions or {}, out)
        return folder

    def decisions(self, folder):
        return reviews.last_decisions({"state_dir": folder})

    def again(self, name, current, fresh, last, skip):
        return reviews.again_candidates(name, current, fresh, last, skip, size_of)

    def held(self, why):
        return f"api PR 7 (9 lines): pushed abc · review: notify only ({why})"

    def test_a_pr_held_by_the_daily_limit_is_taken_again(self):
        last = self.decisions(self.state([self.held("daily limit 2 reached")]))
        found = self.again("api", ["PR 7 (9 lines): pushed abc"], [], last, set())
        self.assertEqual([(number, lines, what) for _, number, lines, what in found], [(7, 9, "daily limit")])

    def test_a_pr_held_yesterday_is_taken_again(self):
        folder = self.state()
        os.makedirs(os.path.join(folder, "archive"))
        with gzip.open(os.path.join(folder, "archive", "events-2026-10-28.log.gz"), "wt") as out:
            out.write(f"2026-10-28T20:00:00Z {self.held('daily limit 2 reached')}\n")
        self.assertEqual(self.decisions(folder), {("api", 7): "notify only (daily limit 2 reached)"})

    def test_a_short_passs_line_does_not_replace_the_decision(self):
        events = [self.held("daily limit 2 reached"), "api PR 7 (9 lines): the checks fail · review: check investigation"]
        self.assertEqual(self.decisions(self.state(events)), {("api", 7): "notify only (daily limit 2 reached)"})

    def test_one_held_by_its_repo_switch_says_switch(self):
        what = lambda why: reviews.held_by(f"notify only ({why})")   # noqa: E731
        self.assertEqual([what("repo off"), what("off"), what("rule"), what("over 400 lines")],
                         ["switch", "switch", "rule", "size limit"])

    def test_auto_first_look_and_outside_are_never_taken_again(self):
        for decision in ("auto", FIRST_LOOK, "notify only (outside 08:00–19:00)", "notify only (repo not configured)", ""):
            self.assertIsNone(reviews.held_by(decision), decision)

    def test_a_fresh_line_or_a_queued_or_running_pr_is_left_alone(self):
        events = [f"api PR {n} (9 lines): pushed abc · review: notify only (daily limit 2 reached)" for n in (1, 2, 3)]
        folder = self.state(events, queue=[{"repo": "api", "pr": 2}],
                            sessions={"api-3": {"repo": "api", "pr": 3}, "api-4": {"repo": "api", "pr": 1, "passEndedAt": "x"}})
        busy = reviews.busy_prs(folder)
        self.assertEqual(busy, {("api", 2), ("api", 3)})
        current = [f"PR {n} (9 lines): pushed abc" for n in (1, 2, 3)]
        found = self.again("api", current, [current[0]], self.decisions(folder), busy)
        self.assertEqual(found, [])
        self.assertEqual(reviews.busy_prs(self.folder()), set())     # no files: nobody is busy

    def test_smallest_first_one_per_pr(self):
        events = [f"api PR {n} ({n * 10} lines): pushed abc · review: notify only (rule)" for n in (9, 1)]
        current = ["PR 9 (90 lines): pushed abc", "PR 1 (10 lines): pushed abc", "PR 1 (10 lines): new replies from jo"]
        found = self.again("api", current, [], self.decisions(self.state(events)), set())
        self.assertEqual([(number, lines) for _, number, lines, _ in found], [(1, 10), (9, 90)])
        self.assertEqual(reviews.again_line(1, 10), "PR 1 (10 lines): Auto review on again")
        self.assertEqual(reviews.again_line(1, None), "PR 1: Auto review on again")


if __name__ == "__main__":
    unittest.main()
