"""An automatic update that waits for running jobs (bin/jobwait.py): it names the jobs that run now, never the list
kept when it began, and a job's end tries it again at once. No sandbox: a temporary state folder, the ps listing and
the tmux answers given, the next try's start caught."""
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
import background  # noqa: E402
import channel  # noqa: E402
import jobfiles  # noqa: E402
import jobwait  # noqa: E402
import update  # noqa: E402

ORDERS, BILLING = "the channel of orders #149", "the channel of billing #74"
START = jobwait.start                                     # State patches jobwait.start: no test starts a real try


class State(unittest.TestCase):
    """A state folder whose update.json has the automatic update of v1.1.0 waiting for two channels, both open."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "auto_update": True, "label": "local.pr-watch"}
        os.makedirs(channel.folder(self.config))
        self.channels({"orders#149": self.record("orders", 149), "billing#74": self.record("billing", 74)})
        update.remember(self.config, autoWait={"release": "v1.1.0", "jobs": [BILLING, ORDERS], "at": "x", "next": "y",
                                               "why": f"it changes the review machinery while {BILLING} and {ORDERS} run"})
        for patch in (mock.patch.object(jobfiles.prwatch, "outside", return_value=SimpleNamespace(stdout="")),   # ps
                      mock.patch.object(background, "alive", return_value=True),                         # tmux
                      mock.patch.object(jobwait.prwatch, "agent_loaded", return_value=True),              # launchctl
                      mock.patch.object(jobwait, "start", return_value=False),     # never a real try from a test
                      mock.patch.dict(os.environ, {"PR_WATCH_REVIEW_PATTERN": ""})):
            patch.start()
            self.addCleanup(patch.stop)

    def record(self, repo, number):
        return {"name": f"{repo}-{number}", "repo": repo, "pr": number, "tmux": f"pr-watch-{repo}-{number}",
                "file": os.path.join(channel.folder(self.config), f"{repo}-{number}.md")}

    def channels(self, records):
        channel.save(self.config, records)

    def started(self, call):
        """What `call` returns, and how many next tries it started."""
        with mock.patch.object(jobwait, "start", return_value=True) as start:
            return call(), start.call_count


class Now(State):

    def test_a_channel_closed_since_is_not_named_and_none_left_says_so(self):
        wait = update.read_state(self.config)["autoWait"]
        self.assertEqual(jobwait.live(self.config, wait)["jobs"], [BILLING, ORDERS], "the records' order")
        channel.close(self.config, "orders", 149, "closed on its card")
        shown = jobwait.live(self.config, wait)
        self.assertEqual((shown["jobs"], shown["why"]), ([BILLING], f"it changes the review machinery while {BILLING} runs"),
                         "the kept list still names orders #149")
        channel.close(self.config, "billing", 74, "closed on its card")
        shown = jobwait.live(self.config, wait)
        self.assertEqual((shown["jobs"], shown["why"], shown["release"]), ([], jobwait.NOTHING, "v1.1.0"))

    def test_update_status_says_the_jobs_that_run_now(self):
        with mock.patch.object(update, "local_state", return_value={"behind": 1, "newVersion": "v1.1.0"}):
            self.assertEqual(update.status(self.config)["autoWait"]["jobs"], [BILLING, ORDERS])
            channel.close(self.config, "billing", 74, "closed on its card")
            self.assertEqual(update.status(self.config)["autoWait"]["jobs"], [ORDERS])

    def test_a_wait_for_something_else_or_a_listing_that_fails_stays_as_written(self):
        other = {"release": "v1.1.0", "why": "its download is not on the release yet", "jobs": None}
        self.assertEqual(jobwait.live(self.config, other), other)
        self.assertIsNone(jobwait.live(self.config, None))
        wait = update.read_state(self.config)["autoWait"]
        with mock.patch.object(jobfiles, "running", side_effect=OSError("ps")):
            self.assertEqual(jobwait.live(self.config, wait), wait)


class Ended(State):

    def test_closing_the_last_channel_starts_the_install_without_a_look(self):
        """Each close tries the waiting update at once (its try installs, or writes the jobs left); nothing tries while
        every job it named still runs."""
        self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "both channels run")
        self.assertEqual(self.started(lambda: channel.close(self.config, "orders", 149, "closed on its card")), (True, 1))
        update.remember(self.config, autoWait=dict(update.read_state(self.config)["autoWait"], jobs=[BILLING]))
        self.assertEqual(self.started(lambda: channel.close(self.config, "billing", 74, "no new message for 24 h")),
                         (True, 1), "the last one")
        self.assertEqual(self.started(lambda: channel.close(self.config, "billing", 74, "again")), (True, 0),
                         "closing: no second close, no second try")

    def test_a_pass_that_ends_tries_it_now_also_one_run_by_hand(self):
        """A pass's end (watch-prs.py release, self-end, conflict-end: background.ended()) tries the waiting update,
        a background session's and one run by hand (no record), also where no background session ever started."""
        update.remember(self.config, autoWait=dict(update.read_state(self.config)["autoWait"], jobs=["a review run by hand"]))
        self.assertEqual(self.started(lambda: background.ended(self.config, "by-hand")), (None, 1),
                         "no sessions.json here: its loop is over, the try starts")
        update.remember(self.config, autoWait=dict(update.read_state(self.config)["autoWait"], jobs=["the review of api #212"]))
        path = background.home(self.config, "sessions.json")
        os.makedirs(os.path.dirname(path))
        open(path + ".lock", "w").close()
        record = {"name": "pr-watch-api-212", "repo": "api", "pr": 212, "session": "s1", "startedAt": "2030-01-01T10:00:00Z"}
        with open(path, "w") as out:
            json.dump({"pr-watch-api-212": record}, out)
        with mock.patch.object(background, "progress", return_value=None):
            self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "the pass runs")
            self.assertEqual(self.started(lambda: background.ended(self.config, "s1")), (None, 1))
        with open(path) as source:
            self.assertIn("passEndedAt", json.load(source)["pr-watch-api-212"])

    def test_a_wait_written_after_a_job_ended_tries_again(self):
        """A job that ended between the try's look at the jobs and its write of the wait: the write tries again."""
        why = f"it changes the review machinery while {ORDERS} and the review of api #1 run"
        self.assertEqual(self.started(lambda: update.wait_auto(self.config, "v1.1.0", why, after=300, jobs=[ORDERS, "the review of api #1"])),
                         (None, 1))
        self.assertEqual(self.started(lambda: update.wait_auto(self.config, "v1.1.0", "x", after=300, jobs=[BILLING, ORDERS])), (None, 0))

    def test_nothing_tries_off_shut_down_unloaded_or_with_no_jobs(self):
        with mock.patch.object(jobfiles, "running", return_value=[]):
            self.assertEqual(self.started(lambda: jobwait.ended(dict(self.config, auto_update=False))), (False, 0))
            with mock.patch.object(jobwait.prwatch, "off_state", return_value={"since": "x"}):
                self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "shut down: no updates")
            with mock.patch.object(jobwait.prwatch, "agent_loaded", return_value=False):
                self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0),
                                 "the watcher unloaded: an uninstall ends the sessions")
            update.remember(self.config, autoWait={"release": "v1.1.0", "why": "a download failed", "jobs": None})
            self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "it waits for no job")
        with mock.patch.object(jobfiles, "running", side_effect=OSError("ps")):
            update.remember(self.config, autoWait={"release": "v1.1.0", "jobs": [ORDERS]})
            self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0), "never raises")


class Retry(State):

    def test_one_that_met_another_update_waits_for_it_then_tries_again(self):
        answers = [{"action": "busy", "message": "an update is already running"},
                   {"action": "updated", "message": "PR watch updated to v1.1.0"}]
        with mock.patch.object(update, "auto", side_effect=answers) as auto, \
                mock.patch.object(update, "installing_now", side_effect=[True, True, False]), \
                mock.patch.object(jobwait.time, "sleep") as sleep:
            self.assertEqual(jobwait.retry(self.config)["action"], "updated")
        self.assertEqual((auto.call_count, sleep.call_count), (2, 2))
        with mock.patch.object(update, "auto", return_value={"action": "deferred", "message": "m"}) as auto:
            self.assertEqual(jobwait.retry(self.config)["action"], "deferred")
        self.assertEqual(auto.call_count, 1, "a wait is an answer: no second try")

    def test_one_with_nothing_to_do_drops_the_wait(self):
        """Update pressed meanwhile ("finish"): the copy is up to date, so the wait is spent; kept, every job's end and
        every timer turn would try again."""
        with mock.patch.object(update, "auto", return_value={"action": "deferred", "message": "m"}):
            jobwait.retry(self.config)
        self.assertEqual(update.read_state(self.config)["autoWait"]["jobs"], [BILLING, ORDERS], "still waits")
        with mock.patch.object(update, "auto", return_value={"action": "none", "message": "up to date"}):
            jobwait.retry(self.config)
        self.assertIsNone(update.read_state(self.config)["autoWait"])
        with mock.patch.object(jobfiles, "running", return_value=[]):
            self.assertEqual(self.started(lambda: jobwait.ended(self.config)), (False, 0))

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
