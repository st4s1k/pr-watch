"""The review sessions' side of an update (bin/reviews/jobfiles.py): the jobs that run, Update's stop, and the sessions' links
that keep a version through an update. No sandbox: temporary folders, the ps listing and the sessions' state given.
What a release changes and the jobs in words: bin/updates/tests/ (test_releasefiles, test_jobwords, test_hold)."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from types import SimpleNamespace
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import commands, installed, tmux  # noqa: E402
import background  # noqa: E402
from reviews import jobfiles, passcard  # noqa: E402
import reviewstop  # noqa: E402


class Running(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state}
        os.makedirs(os.path.join(self.state, "background"))

    def sessions(self, records):
        with open(os.path.join(self.state, "background", "sessions.json"), "w") as out:
            json.dump(records, out)

    def running(self, ps="", alive=True):
        step = {"step": 4, "of": 6, "name": "Find"}
        with mock.patch.object(commands, "outside", return_value=SimpleNamespace(stdout=ps)), \
                mock.patch.object(passcard, "progress", side_effect=lambda status: step if status.endswith("212/status") else None), \
                mock.patch.object(tmux, "alive", return_value=alive), \
                mock.patch.dict(os.environ, {"PR_WATCH_REVIEW_PATTERN": ""}):
            return jobfiles.running(reviewstop, self.config)

    def test_the_passes_that_run_and_a_review_by_hand(self):
        self.sessions({"pr-watch-api-212": {"name": "pr-watch-api-212", "repo": "api", "pr": 212, "session": "s1"},
                       "pr-watch-web-77": {"name": "pr-watch-web-77", "repo": "web", "pr": 77, "private": True},
                       "pr-watch-web-78": {"name": "pr-watch-web-78", "repo": "web", "pr": 78, "conflict": {"files": ["a.py"]}},
                       "pr-watch-api-9": {"name": "pr-watch-api-9", "repo": "api", "pr": 9, "passEndedAt": "x"}})
        os.makedirs(jobfiles.home(self.config, "s1"))     # started with its link
        jobs = self.running()
        self.assertEqual([(job["pr"], job["kind"], job["step"], job["kept"]) for job in jobs],
                         [("api #212", "review", "step 4/6 Find", True), ("web #77", "private review", None, False),
                          ("web #78", "conflict pass", None, False)],
                         "a pass done does not count, nor its window open for questions; only s1 started with its link")
        app = "/Applications/PR Watch.app/Contents/Resources/pr-watch"
        linked = f"/usr/bin/python3 {jobfiles.home(self.config, 's1')}/PR Watch.app/Contents/Resources/pr-watch/bin/review-status.py api 212"
        by_hand = f"/usr/bin/python3 {installed.REPO_DIR}/bin/review-status.py acme/api 3 9002 /tmp/s2"
        self.assertNotIn("review run by hand", [job["kind"] for job in self.running(ps=linked)])
        self.assertEqual(self.running(ps=linked + "\n" + by_hand)[-1],
                         {"pr": None, "kind": "review run by hand", "step": None, "stop": None, "kept": False})
        self.assertEqual(self.running(ps=by_hand)[-1]["kind"], "review run by hand")
        sandbox = "/usr/bin/python3 /var/folders/x/pr-watch-sandbox-1/state/jobs/u/test/bin/review-status.py acme/api 3 9 /tmp/s"
        self.assertNotIn("review run by hand", [job["kind"] for job in self.running(ps=sandbox)],
                         "a test's fake loop under another folder never holds an update")

    def test_a_recheck_in_a_session_whose_pass_is_over_counts(self):
        """Typed into a review's window after its pass ("recheck"), or into a reopened session: its status loop runs
        through the session's link, while sessions.json says the pass is over."""
        self.sessions({"pr-watch-api-9": {"name": "pr-watch-api-9", "repo": "api", "pr": 9, "session": "s9", "passEndedAt": "x"}})
        with open(os.path.join(self.state, "background", "reopened.json"), "w") as out:
            json.dump({"pr-watch-web-4-reopened": {"repo": "web", "pr": 4, "session": "s4"}}, out)
        loops = "\n".join(f"/usr/bin/python3 {jobfiles.home(self.config, session)}/pr-watch/bin/review-status.py x"
                          for session in ("s9", "s4", "s4"))
        self.assertEqual([(job["pr"], job["kind"]) for job in self.running(ps=loops)],
                         [("api #9", "recheck"), ("web #4", "recheck")])

    def test_a_pass_from_before_links_is_not_counted_twice(self):
        """A pass a version before links started calls the scripts in the app: its status loop is its, not a review
        run by hand."""
        self.sessions({"pr-watch-api-212": {"name": "pr-watch-api-212", "repo": "api", "pr": 212, "session": "old"}})
        loop = "/usr/bin/python3 /Applications/PR Watch.app/Contents/Resources/pr-watch/bin/review-status.py api 212"
        self.assertEqual([job["kind"] for job in self.running(ps=loop)], ["review"])
        self.assertEqual(self.running(alive=False),
                         [{"pr": "api #212", "kind": "review", "step": "step 4/6 Find", "stop": ["api", 212], "kept": False}])


class Links(unittest.TestCase):
    """A session's link to the installed copy, the copy kept for it through an update, and both gone after it."""

    def setUp(self):
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root, True)
        self.state = os.path.join(self.root, "state")
        self.config = {"state_dir": self.state}
        self.app = os.path.join(self.root, "Applications", "PR Watch.app")
        os.makedirs(os.path.join(self.app, "Contents", "Resources", "pr-watch", "bin"))
        self.write("v1")
        patch = mock.patch.multiple(installed, APP=self.app,
                                    REPO_DIR=os.path.join(self.app, "Contents", "Resources", "pr-watch"))
        patch.start()
        self.addCleanup(patch.stop)

    def write(self, text):
        with open(os.path.join(self.app, "Contents", "Resources", "pr-watch", "bin", "watch-prs.py"), "w") as out:
            out.write(text)

    def read(self, here):
        with open(os.path.join(here, "watch-prs.py")) as source:
            return source.read()

    def test_a_running_session_keeps_its_version_and_a_new_one_gets_the_new_one(self):
        here = jobfiles.link(self.config, "s1")
        self.assertEqual(here, os.path.join(self.state, "jobs", "s1", "PR Watch.app", "Contents", "Resources", "pr-watch", "bin"))
        self.assertEqual(installed.app_of(os.path.dirname(here)), os.path.dirname(os.path.dirname(os.path.dirname(
            os.path.dirname(here)))), "through its link it is still an app: its state folder is the app's")
        self.assertEqual(jobfiles.scripts(here)[0], os.path.join(here, "watch-prs.py"))
        kept = jobfiles.keep(self.config, "v1.0.0")
        self.write("v2")                                   # the update swaps the app
        self.assertEqual((kept, self.read(here)), (os.path.join(self.state, "app-old", "v1.0.0", "PR Watch.app"), "v1"))
        self.assertEqual(jobfiles.keep(self.config, "v1.0.0"), kept, "kept once")
        self.assertEqual(self.read(jobfiles.link(self.config, "s2")), "v2", "a session that starts now: the new one")
        now = datetime.now(timezone.utc)
        jobfiles.prune(self.config, [{"session": "s1"}, "not a record"], now + timedelta(hours=1))
        self.assertEqual(sorted(os.listdir(os.path.join(self.state, "jobs"))), ["s1"], "s2: gone; s1 runs")
        self.assertTrue(os.path.isdir(kept))
        jobfiles.prune(self.config, [], now)
        self.assertTrue(os.path.isdir(kept), "a link this young may be a session that starts: kept")
        shutil.rmtree(os.path.join(self.state, "jobs", "s1"))
        jobfiles.prune(self.config, [], now)
        self.assertTrue(os.path.isdir(kept), "no link to it, but this young: keep() may be making it")
        jobfiles.prune(self.config, [], now + timedelta(hours=1))
        self.assertEqual((os.listdir(os.path.join(self.state, "jobs")), os.listdir(os.path.join(self.state, "app-old"))),
                         ([], []))

    def test_a_session_reopened_after_an_update_calls_the_new_version(self):
        here = jobfiles.link(self.config, "s1")
        jobfiles.keep(self.config, "v1.0.0")
        self.write("v2")
        self.assertEqual(self.read(here), "v1")
        self.assertEqual(self.read(jobfiles.link(self.config, "s1")), "v2", "--resume: the same session id, the version now")


class Stop(unittest.TestCase):
    """Update's "stop": each pass Stop can stop is stopped as its Stop does; a review run by hand goes on."""

    def test_the_passes_stop_by_update_and_the_review_by_hand_goes_on(self):
        jobs = [{"pr": "api #212", "kind": "review", "step": None, "stop": ["api", 212], "kept": True},
                {"pr": None, "kind": "review run by hand", "step": None, "stop": None, "kept": False}]
        with mock.patch.object(background, "end") as end:
            self.assertEqual(jobfiles.stop(reviewstop, {"state_dir": "/nowhere"}, jobs), jobs[1:])
        self.assertEqual(end.call_args_list, [mock.call({"state_dir": "/nowhere"}, "api", 212, by="Update")])


if __name__ == "__main__":
    unittest.main()
