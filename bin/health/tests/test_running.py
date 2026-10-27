"""bin/health/running.py: does the session a kept "started" record names run: alive, dead or unknown, never the kept
word alone. Temporary folders, real child processes. Seconds."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import alive, clock  # noqa: E402
from health import running, sessionlist  # noqa: E402

LONG_AGO = "2026-10-01T09:00:00Z"
NOW = datetime(2026, 10, 27, 12, 0, tzinfo=timezone.utc)


class Running(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.list = os.path.join(self.tmp, "sessions")
        os.makedirs(self.list)
        kept, sessionlist.FOLDER = sessionlist.FOLDER, self.list
        self.addCleanup(setattr, sessionlist, "FOLDER", kept)
        now = mock.patch.object(clock, "clock", return_value=NOW)
        now.start()
        self.addCleanup(now.stop)
        self.sleeper = subprocess.Popen(["sleep", "60"])
        self.addCleanup(self.sleeper.kill)

    def session(self, pid, session="s1", **more):
        with open(os.path.join(self.list, f"{pid}.json"), "w") as out:
            json.dump(dict({"pid": pid, "sessionId": session}, **more), out)

    def dead_pid(self):
        done = subprocess.Popen(["true"])
        done.wait()
        return done.pid

    def record(self, **more):
        return dict({"state": "started", "session": "s1", "at": LONG_AGO}, **more)

    def failing_ps(self, code=124):
        return mock.patch.object(alive.commands, "outside",
                                 return_value=subprocess.CompletedProcess(["ps"], code, "", ""))

    def test_a_started_record_whose_session_has_a_live_process_runs(self):
        self.session(self.sleeper.pid)
        self.assertIs(running.of(self.record()), True)

    def test_a_started_record_with_no_live_process_reads_dead(self):
        self.session(self.dead_pid())
        self.assertIs(running.of(self.record()), False, "its file names a pid that is gone")
        self.assertIs(running.of(self.record(session="s2")), False, "no file at all")
        self.assertIs(running.of(self.record(session="")), False, "no session yet")

    def test_ps_failing_reads_unknown_where_kill_finds_the_process_and_dead_where_it_does_not(self):
        self.session(self.sleeper.pid)
        with self.failing_ps():
            self.assertIsNone(running.of(self.record()))
        self.session(self.dead_pid(), "s2")
        with self.failing_ps():
            self.assertIs(running.of(self.record(session="s2")), False)

    def test_a_session_after_a_clear_runs_by_its_window(self):
        """/clear gives the process a new session id; the record keeps the old one and its window."""
        self.session(self.sleeper.pid, "s-after-clear", tmux="pr-watch+dev-api:@2.%2")
        self.assertIs(running.of(self.record(tmux="pr-watch+dev-api")), True)
        self.assertIs(running.of(self.record(tmux="pr-watch+dev-other")), False, "another window")

    def test_no_session_list_on_this_mac_is_unknown(self):
        shutil.rmtree(self.list)
        self.assertIsNone(running.of(self.record()))

    def test_a_record_that_only_began_is_unknown_until_its_process_shows(self):
        began = (NOW - timedelta(seconds=30)).strftime(clock.STAMP)
        self.assertIsNone(running.of(self.record(at=began)))
        self.session(self.sleeper.pid)
        self.assertIs(running.of(self.record(at=began)), True)

    def test_a_record_that_is_not_started_does_not_run(self):
        self.session(self.sleeper.pid)
        for state in ("ended", "failed", "held", "starting", None):
            self.assertIs(running.of(self.record(state=state)), False, str(state))


if __name__ == "__main__":
    unittest.main()
