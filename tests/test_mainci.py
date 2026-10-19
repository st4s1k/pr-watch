"""Main's own CI in each repo (bin/mainred/, its api's main_ci), as the top reads it: at each check the cards' read
(bin/cardread.py) keeps it with the repo's cards, and the read goes with the ETag of an unchanged main through the
fake gh in a sandbox. The read itself, on plain functions with GitHub answered in the test:
bin/mainred/tests/test_mainci.py."""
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
from mainred import api as mainred  # noqa: E402
import prwatch  # noqa: E402
import repocards  # noqa: E402
import test_minechecks  # noqa: E402
from core import github  # noqa: E402

API = test_minechecks.API
NOW = "2026-10-08T14:05:00Z"
RUNS = "repos/acme/api/commits/main/check-runs?per_page=100"


def page(name):
    return f"https://github.com/acme/api/runs/{name}"


def run(name, conclusion="success", status="completed", at="2026-10-08T14:02:00Z", sha="c" * 40):
    """A check run on main's newest commit as the read gives it (GitHub's fields, picked)."""
    return {"name": name, "status": status, "conclusion": conclusion if status == "completed" else None,
            "url": page(name), "sha": sha, "started": "2026-10-08T13:50:00Z",
            "completed": at if status == "completed" else None}


def failed(name, at="2026-10-08T14:02:00Z"):
    return {"name": name, "url": page(name), "at": at}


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

    def test_a_red_dependabot_run_never_turns_main_red(self):
        self.github.runs = [run("build"), run("Dependabot", "failure")]
        ci = self.read()
        self.assertEqual((ci["state"], ci["failing"], ci["redSince"]), ("green", [], None))

    def test_a_red_build_with_a_red_dependabot_run_names_only_the_build(self):
        self.github.runs = [run("build", "failure"), run("Dependabot", "failure")]
        self.assertEqual(self.read()["failing"], [failed("build")])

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

    def read(self):
        return mainred.main_ci(API, "main", None, NOW, prwatch.gh)

    def test_an_unchanged_main_reads_from_its_etag(self):
        self.box.repo("acme/api", lambda data: data.update(check_runs={"main": [{
            "name": "build", "status": "completed", "conclusion": "failure", "details_url": page("build"),
            "head_sha": "c" * 40, "started_at": "2026-10-08T13:50:00Z", "completed_at": "2026-10-08T14:02:00Z"}]}))
        first = self.read()
        self.assertEqual((first["state"], first["failing"]), ("red", [failed("build")]))
        self.assertEqual(self.read(), first)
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
        self.assertEqual(self.read()["state"], "green", "the kept answer, not a new one")

if __name__ == "__main__":
    unittest.main()
