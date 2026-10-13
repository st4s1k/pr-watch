"""Main's own CI in each repo (mainci.py, the api's main_ci; the cards' read calls it), for the dot before each repo
on the Repos list and the notifications when main goes red or green again: one read of the check runs on the default
branch's newest commit: green, red (since when, which check and its page) or running. Plain functions with GitHub
answered in the test: seconds, no install, no dashboard, no Chrome. Kept with the repo's cards, and the ETag of an
unchanged main through the fake gh: tests/test_mainci.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import checkstate  # noqa: E402
from mainred import api, mainci  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
NOW, LATER = "2026-10-08T14:05:00Z", "2026-10-08T15:30:00Z"
RUNS = f"repos/acme/api/commits/main/check-runs?per_page={mainci.PER_PAGE}"


def page(name):
    return f"https://github.com/acme/api/runs/{name}"


def run(name, conclusion="success", status="completed", at="2026-10-08T14:02:00Z", sha="c" * 40):
    """A check run on main's newest commit as the read gives it (mainci.RUNS: GitHub's fields, picked)."""
    return {"name": name, "status": status, "conclusion": conclusion if status == "completed" else None,
            "url": page(name), "sha": sha, "started": "2026-10-08T13:50:00Z",
            "completed": at if status == "completed" else None}


def failed(name, at="2026-10-08T14:02:00Z"):
    return {"name": name, "url": page(name), "at": at}


class MainCi(unittest.TestCase):

    def setUp(self):
        self.runs, self.failure, self.asked = [], None, []

    def gh(self, host, *args, timeout=None):
        self.asked.append((host, *args))
        if self.failure:
            raise RuntimeError(self.failure)
        return self.runs

    def read(self, before=None, now=NOW):
        return api.main_ci(API, "main", before, now, self.gh)

    def test_green_is_one_read_of_the_check_runs_on_main_s_newest_commit(self):
        self.runs = [run("build"), run("lint", "skipped")]
        self.assertEqual(self.read(), {"state": "green", "sha": "ccccccc", "commit": "c" * 40, "failing": [], "running": 0,
                                       "redSince": None, "readAt": NOW, "error": None})
        self.assertEqual(self.asked, [("github.com", "api", RUNS, "--jq", mainci.RUNS)])

    def test_it_keeps_the_full_sha_of_the_commit_it_read_for_the_dot_s_link_to_its_checks(self):
        self.runs = [run("build", status="in_progress", sha="0123456789abcdef0123456789abcdef01234567")]
        ci = self.read()
        self.assertEqual((ci["state"], ci["sha"], ci["commit"]), ("running", "0123456", "0123456789abcdef0123456789abcdef01234567"))
        self.runs = []
        self.assertEqual((self.read(ci)["sha"], self.read(ci)["commit"]), (None, None), "no check runs: no commit read")
        self.failure = "HTTP 502: Bad Gateway"
        self.assertEqual(self.read(ci, LATER)["commit"], "0123456789abcdef0123456789abcdef01234567",
                         "a read that fails keeps the last commit")
        self.assertIsNone(self.read(None, LATER)["commit"], "never read well: none")

    def test_red_names_the_failing_check_and_its_page(self):
        self.runs = [run("lint"), run("test", "failure", at="2026-10-08T14:04:00Z"), run("build", "timed_out")]
        ci = self.read()
        self.assertEqual((ci["state"], ci["failing"], ci["redSince"]),
                         ("red", [failed("build"), failed("test", "2026-10-08T14:04:00Z")], "2026-10-08T14:02:00Z"),
                         "the earliest to fail first: it turned main red")

    def test_running_while_a_check_still_runs_and_none_failed(self):
        self.runs = [run("build", status="in_progress"), run("lint"), run("e2e", status="queued")]
        ci = self.read()
        self.assertEqual((ci["state"], ci["running"], ci["failing"]), ("running", 2, []))
        self.runs.append(run("test", "failure"))
        self.assertEqual(self.read()["state"], "red", "one failed already: main is red while the others run")

    def test_no_check_runs_is_none_and_the_stale_main_check_is_left_out(self):
        self.assertEqual(self.read()["state"], "none")
        self.runs = [run("Stale main", "failure")]
        self.assertEqual((self.read()["state"], self.read()["failing"]), ("none", []))
        self.assertEqual(checkstate.STALE_MAIN, "stale main", "core names the repos' own check, for every reader")

    def test_red_since_keeps_the_first_red_across_checks_until_main_is_green(self):
        self.runs = [run("build", "failure")]
        ci = self.read()
        self.runs = [run("build", "failure", at="2026-10-08T15:10:00Z", sha="d" * 40)]   # another commit, red too
        ci = self.read(ci, LATER)
        self.assertEqual((ci["sha"], ci["failing"][0]["at"], ci["redSince"]),
                         ("ddddddd", "2026-10-08T15:10:00Z", "2026-10-08T14:02:00Z"))
        self.runs = [run("build", status="in_progress", sha="e" * 40)]   # a fix runs: not green yet
        ci = self.read(ci, LATER)
        self.assertEqual((ci["state"], ci["redSince"]), ("running", "2026-10-08T14:02:00Z"))
        self.runs = [run("build", sha="e" * 40)]
        ci = self.read(ci, LATER)
        self.assertEqual((ci["state"], ci["redSince"]), ("green", None))
        self.runs = [run("build", "failure", at="2026-10-08T16:00:00Z", sha="f" * 40)]
        self.assertEqual(self.read(ci, LATER)["redSince"], "2026-10-08T16:00:00Z", "red again: a new red")

    def test_a_read_that_fails_keeps_the_last_state_and_says_so(self):
        self.runs = [run("build", "failure")]
        last = self.read()
        self.failure = "HTTP 502: Bad Gateway"
        ci = self.read(last, LATER)
        self.assertEqual(ci, dict(last, error="HTTP 502: Bad Gateway", failedAt=LATER))
        self.assertEqual(self.read(ci, "2026-10-08T15:35:00Z")["failedAt"], LATER, "when its reads began to fail")
        self.failure = None
        ci = self.read(ci, "2026-10-08T15:40:00Z")
        self.assertEqual((ci["error"], "failedAt" in ci, ci["readAt"], ci["redSince"]),
                         (None, False, "2026-10-08T15:40:00Z", "2026-10-08T14:02:00Z"))

    def test_a_first_read_that_fails_is_unknown(self):
        self.failure = "HTTP 502: Bad Gateway"
        ci = self.read()
        self.assertEqual((ci["state"], ci["readAt"], ci["error"], ci["failedAt"]),
                         ("unknown", None, "HTTP 502: Bad Gateway", NOW))

    def test_a_long_failure_is_said_on_one_short_line(self):
        self.failure = "HTTP 502: Bad Gateway\n" + "x" * 400
        said = self.read()["error"]
        self.assertNotIn("\n", said)
        self.assertLessEqual(len(said), 200)


if __name__ == "__main__":
    unittest.main()
