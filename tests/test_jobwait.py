"""An automatic update that waits for running jobs (bin/reviews/jobwait.py, its command line bin/jobwait.py): a job's end tries it again at once. No sandbox: a
temporary state folder, the ps listing and the tmux answers given, the next try's start caught. The wait itself, the
jobs it names now and the try: bin/updates/tests (test_jobwords.py, test_hold.py, test_auto.py)."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from types import SimpleNamespace
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import commands, tmux  # noqa: E402
import background  # noqa: E402
from reviews import jobfiles, passcard, startsoon  # noqa: E402
import jobwait  # noqa: E402
import prwatch  # noqa: E402
import updatetop  # noqa: E402
from updates import api as updates  # noqa: E402

ORDERS, BILLING = "the review of orders #149", "the review of billing #74"
START = jobwait.start                                     # State patches jobwait.start: no test starts a real try


class State(unittest.TestCase):
    """A state folder whose update.json has the automatic update of v1.1.0 waiting for two review passes, both
    running."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "auto_update": True, "label": "local.pr-watch"}
        self.passes([self.record("billing", 74), self.record("orders", 149)])
        self.waits(jobs=[BILLING, ORDERS], why=f"it changes the review machinery while {BILLING} and {ORDERS} run")
        for patch in (mock.patch.object(commands, "outside", return_value=SimpleNamespace(stdout="")),   # ps
                      mock.patch.object(tmux, "alive", return_value=True),                         # tmux
                      mock.patch.object(jobwait.prwatch, "agent_loaded", return_value=True),              # launchctl
                      mock.patch.object(jobwait, "start", return_value=False),     # never a real try from a test
                      mock.patch.object(passcard, "progress", return_value=None),      # a review's step: none yet
                      mock.patch.object(startsoon, "freed"),                             # its worker: nothing next
                      mock.patch.dict(os.environ, {"PR_WATCH_REVIEW_PATTERN": ""})):
            patch.start()
            self.addCleanup(patch.stop)

    def waits(self, **wait):
        """update.json's autoWait for v1.1.0, with these fields."""
        wait = dict({"release": "v1.1.0", "at": "x", "next": "y"}, **wait)
        updates.remember(prwatch.HOST, self.config, autoWait=wait)

    def record(self, repo, number):
        return {"name": f"pr-watch-{repo}-{number}", "repo": repo, "pr": number, "session": f"s-{repo}",
                "startedAt": "2030-01-01T10:00:00Z"}

    def passes(self, records):
        path = background.home(self.config, "sessions.json")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        open(path + ".lock", "w").close()
        with open(path, "w") as out:
            json.dump({record["name"]: record for record in records}, out)

    def end(self, repo):
        """The pass of `repo` ends (watch-prs.py release: background.ended())."""
        return background.ended(self.config, f"s-{repo}")

    def started(self, call):
        """What `call` returns, and how many next tries it started."""
        with mock.patch.object(jobwait, "start", return_value=True) as start:
            return call(), start.call_count


class Ended(State):

    def test_ending_the_last_pass_starts_the_install_without_a_look(self):
        """Each pass's end tries the waiting update at once (its try installs, or writes the jobs left); nothing tries
        while every job it named still runs."""
        self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "both passes run")
        self.assertEqual(self.started(lambda: self.end("orders")), (None, 1))
        self.waits(jobs=[BILLING])
        self.assertEqual(self.started(lambda: self.end("billing")), (None, 1), "the last one")

    def test_a_pass_that_ends_tries_it_now_also_one_run_by_hand(self):
        """A pass's end (watch-prs.py release, self-end, conflict-end: background.ended()) tries the waiting update,
        a background session's and one run by hand (no record), also where no background session ever started."""
        self.waits(jobs=["a review run by hand"])
        self.assertEqual(self.started(lambda: background.ended(self.config, "by-hand")), (None, 1),
                         "no record of it: its loop is over, the try starts")
        self.waits(jobs=["the review of api #212"])
        self.passes([self.record("api", 212)])
        path = background.home(self.config, "sessions.json")
        self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "the pass runs")
        self.assertEqual(self.started(lambda: self.end("api")), (None, 1))
        with open(path) as source:
            self.assertIn("passEndedAt", json.load(source)["pr-watch-api-212"])

    def test_a_wait_written_after_a_job_ended_tries_again(self):
        """A job that ended between the try's look at the jobs and its write of the wait: the write tries again (the
        updates feature's wait calls the top's job_ended once it is written: bin/updates/tests/test_hold.py)."""
        self.waits(jobs=[ORDERS, "the review of api #1"])
        self.assertEqual(self.started(lambda: updatetop.job_ended(self.config)), (True, 1))
        self.waits(jobs=[BILLING, ORDERS])
        self.assertEqual(self.started(lambda: updatetop.job_ended(self.config)), (False, 0))

    def test_nothing_tries_off_shut_down_unloaded_or_with_no_jobs(self):
        with mock.patch.object(jobfiles, "running", return_value=[]):
            self.assertEqual(self.started(lambda: jobwait.ended(dict(self.config, auto_update=False))), (False, 0))
            with mock.patch.object(jobwait.prwatch, "off_state", return_value={"since": "x"}):
                self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "shut down: no updates")
            with mock.patch.object(jobwait.prwatch, "agent_loaded", return_value=False):
                self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0),
                                 "the watcher unloaded: an uninstall ends the sessions")
            self.waits(why="a download failed", jobs=None)
            self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "it waits for no job")
        with mock.patch.object(jobfiles, "running", side_effect=OSError("ps")):
            self.waits(jobs=[ORDERS])
            self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "never raises")
        with mock.patch.object(jobfiles, "running", return_value=[]):
            updates.remember(prwatch.HOST, self.config, autoWait=None)
            self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "a wait the try dropped")


class Start(State):

    def test_the_try_runs_from_the_installed_copy_in_its_own_session(self):
        with mock.patch.object(jobwait.subprocess, "Popen") as popen:
            self.assertTrue(START(self.config))
            [(command,), options] = popen.call_args
            self.assertEqual(command[1:], [os.path.join(os.path.realpath(jobwait.HERE), "jobwait.py"), "retry"])
            self.assertEqual((options["start_new_session"], options["cwd"]), (True, os.path.expanduser("~")))
            kept = os.path.join(self.state, jobfiles.KEPT, "v1.0.0", "pr-watch", "bin")
            with mock.patch.object(jobwait, "HERE", kept):
                os.makedirs(kept)
                self.assertFalse(START(self.config), "a version kept for the jobs is not the installed one")
            self.assertEqual(popen.call_count, 1)


if __name__ == "__main__":
    unittest.main()
