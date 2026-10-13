"""Main's own CI in each repo (bin/mainci.py, read by bin/cardread.py), for the dot before each repo on the Repos list
and the notifications when main goes red or green again: at each check, one read of the check runs on the default branch's newest commit,
kept with the repo's cards: green, red (since when, which check and its page) or running. Plain functions with GitHub
answered in the test; the ETag of an unchanged main through the fake gh in a sandbox."""
import atexit
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
UNIT_HOME = tempfile.mkdtemp(prefix="pr-watch-mainci-")
atexit.register(shutil.rmtree, UNIT_HOME, True)
os.environ["HOME"] = UNIT_HOME                         # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(UNIT_HOME, "config.json")
from core import ghreads  # noqa: E402
import mainci  # noqa: E402
import prwatch  # noqa: E402
import repocards  # noqa: E402
import test_minechecks  # noqa: E402
from core import github  # noqa: E402

API = test_minechecks.API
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
        return mainci.read(API, "main", before, now, self.gh)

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


class GitHub(test_minechecks.GitHub):
    """The repo of test_minechecks, with main's check runs."""

    def __init__(self):
        super().__init__()
        self.runs, self.failure = [run("build", "failure")], None

    def gh(self, host, *args, timeout=None):
        if args[0] == "api" and "/check-runs" in args[1]:
            if self.failure:
                raise RuntimeError(self.failure)
            return self.runs
        return super().gh(host, *args, timeout=timeout)


class CardsKeepIt(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.github, self.cards = GitHub(), None

    def read(self):
        """The check's read of the repo, after the last one (its cards kept as the cards file keeps them)."""
        self.cards = repocards.read(API, self.github.gh, self.cards, self.folder)
        return self.cards["mainCi"]

    def test_the_repo_s_cards_keep_main_s_ci_and_its_first_red(self):
        ci = self.read()
        self.assertEqual((ci["state"], ci["failing"], ci["redSince"]),
                         ("red", [failed("build")], "2026-10-08T14:02:00Z"))
        self.github.runs = [run("build", "failure", at="2026-10-08T15:10:00Z", sha="d" * 40)]
        self.assertEqual(self.read()["redSince"], "2026-10-08T14:02:00Z", "from the last check's cards")

    def test_a_failed_read_of_main_leaves_the_cards_read(self):
        self.github.failure = "HTTP 502"
        ci = self.read()
        self.assertEqual((self.cards["error"], self.cards["stale"], ci["state"], ci["error"]),
                         (None, False, "unknown", "HTTP 502"))


class Etag(unittest.TestCase):
    """An unchanged main costs no rate: the read goes with the ETag of its last answer, and GitHub's 304 gives the
    kept one (bin/core/ghreads.py)."""

    def setUp(self):
        from sandbox import Sandbox                     # noqa: E402 (its fake gh answers; nothing reaches GitHub)
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        env = {name: self.box.env[name] for name in ("HOME", "PATH", "PR_WATCH_CONFIG")}
        for patch in (mock.patch.dict(os.environ, env), mock.patch.dict(prwatch.UNREACHED, clear=True),
                      mock.patch.object(github, "sleep", lambda seconds: None),
                      mock.patch.object(ghreads, "PRUNED", set())):
            patch.start()
            self.addCleanup(patch.stop)

    def test_an_unchanged_main_reads_from_its_etag(self):
        self.box.repo("acme/api", lambda data: data.update(check_runs={"main": [{
            "name": "build", "status": "completed", "conclusion": "failure", "details_url": page("build"),
            "head_sha": "c" * 40, "started_at": "2026-10-08T13:50:00Z", "completed_at": "2026-10-08T14:02:00Z"}]}))
        first = mainci.ask(API, "main", prwatch.gh)
        self.assertEqual(first, [run("build", "failure")])
        self.assertEqual(mainci.ask(API, "main", prwatch.gh), first)
        asked = [call["args"] for call in self.box.calls() if RUNS in call["args"] and "flaky" not in call]
        self.assertEqual(len(asked), 2)
        self.assertNotIn("-H", asked[0])
        self.assertTrue(asked[1][asked[1].index("-H") + 1].startswith('If-None-Match: W/"'), asked[1])
        where = os.path.join(self.box.state, ghreads.FOLDER)
        [name] = os.listdir(where)
        with open(os.path.join(where, name)) as source:
            kept = json.load(source)
        kept["out"] = json.dumps([run("lint")])
        with open(os.path.join(where, name), "w") as out:
            json.dump(kept, out)
        self.assertEqual(mainci.ask(API, "main", prwatch.gh), [run("lint")], "the kept answer, not a new one")


if __name__ == "__main__":
    unittest.main()
