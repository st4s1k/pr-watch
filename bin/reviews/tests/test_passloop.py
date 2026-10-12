"""A pass's status file and its loop (bin/reviews/passloop.py). Your own PRs: a private review has no lock and no status
on GitHub, so its steps begin here at self-start, its end keeps them for the card and a stop drops them; an older
pass's loop on the same file is stopped first. Plain functions, a temporary folder; no process is started (the loop's
Popen and ps are stand-ins). Seconds."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from reviews import api, passcard, passloop, steps  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
NO_TICKET = {"Ticket": {"short": "no ticket", "why": "no ticket named in the branch, title or description"}}


class PrivatePass(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-cardsteps-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder}

    def begin(self, skips=None):
        with mock.patch.object(passloop.subprocess, "Popen") as popen, \
                mock.patch.object(passloop, "stop_loops", return_value=0), \
                mock.patch.object(passloop, "session_folder", return_value=None):
            popen.return_value.pid = 4321
            status, running = api.begin_pass(self.config, API, 199, "s1", api.NO_LOCK,
                                             dict(skips or {}, **api.PRIVATE_SKIPS),
                                             {"repo": "api", "pr": 199, "head": "abc", "private": True})
        return status, running, popen.call_args[0][0]

    def test_its_steps_begin_with_lock_comments_and_verdict_skipped_and_no_claim(self):
        status, running, loop = self.begin()
        self.assertEqual(status, os.path.join(self.folder, "background", "pr-watch-api-199", "status"))
        with open(status) as source:
            self.assertEqual(source.read(), "2 reading the ticket\n")
        self.assertEqual(loop[1:], [passloop.SCRIPT, "github.com/acme/api", "199", "-", status], "a loop with no lock")
        self.assertEqual(passloop.SCRIPT, os.path.join(REPO, "bin", "review-status.py"), "the loop's script, by path")
        self.assertEqual(running, "running (pid 4321), without action counts: no log of this session in "
                                  "~/.claude/projects")
        with open(status + ".pass.json") as source:
            record = json.load(source)
        self.assertNotIn("session", record, "no claim to release when it goes quiet")
        self.assertEqual((record["marker"], record["pid"], record["private"]), ("-", 4321, True))
        self.assertRegex(record["started"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$", "when it began: the lock's minutes")
        card = passcard.progress(status)
        self.assertEqual([(step["name"], step["state"]) for step in card["steps"]], [
            ("Lock", "skipped"), ("Ticket", "working"), ("Code", "waiting"), ("Find", "waiting"),
            ("Comments", "skipped"), ("Verdict", "skipped")])
        self.assertEqual([step["why"] for step in card["steps"] if step["state"] == "skipped"],
                         ["a private review: no lock on GitHub", "a private review: its findings show on My PRs",
                          "a private review: no verdict on GitHub"])
        status, _, _ = self.begin(NO_TICKET)
        with open(status) as source:
            self.assertEqual(source.read(), "3 reading the code\n", "no ticket named: Ticket skipped too")

    def test_its_end_keeps_the_finished_steps_and_a_stop_drops_them(self):
        status, _, _ = self.begin()
        files.write_json(status + ".pass.json", {"repo": "api", "pr": 199, "marker": "-", "sessionDir": "/x/s1"})
        with mock.patch.object(passloop, "finish", return_value="no lock to update") as finish, \
                mock.patch.object(passloop, "stop_loops", return_value=1) as stopped:
            self.assertEqual(api.end_private(self.config, API, 199), "no lock to update")
        finish.assert_called_once_with(API, 199, "-", status, "/x/s1")
        stopped.assert_called_once_with(status)
        self.assertFalse(os.path.exists(status) or os.path.exists(status + steps.SKIPPED))
        self.assertEqual(api.end_private(self.config, API, 199), "no status file: no steps to keep")
        with mock.patch.object(passloop, "finish", side_effect=RuntimeError("boom")), \
                mock.patch.object(passloop, "stop_loops", return_value=0):
            self.begin()
            self.assertEqual(api.end_private(self.config, API, 199), "steps not kept: boom", "never raises")
        status, _, _ = self.begin()
        with mock.patch.object(passloop, "stop_loops", return_value=1) as stopped:
            api.stop_pass(status)
        stopped.assert_called_once_with(status)
        self.assertFalse(os.path.exists(status), "Stop or its time limit: no step left on its card")

    def test_a_pass_that_ends_drops_its_status_and_its_skips(self):
        status, _, _ = self.begin(NO_TICKET)
        api.drop_status(status)
        self.assertFalse(os.path.exists(status) or os.path.exists(status + steps.SKIPPED))
        api.drop_status(status)                            # gone already: no fault


class Loops(unittest.TestCase):
    """Only the loops of this status file are stopped, never a --final, and the whole group of one start-pass began."""

    def test_the_loops_of_this_status_file_are_stopped_and_counted(self):
        listed = "\n".join(["  101 /usr/bin/python3 /x/bin/review-status.py acme/api 7 9001 /s/status /x/s1",
                            "  102 /usr/bin/python3 /x/bin/review-status.py --final acme/api 7 9001 /s/status",
                            "  103 /usr/bin/python3 /x/bin/review-status.py acme/api 8 9002 /s/status-8",
                            "  104 /usr/bin/python3 /x/bin/watch-prs.py check /s/status"])
        gone = subprocess.CompletedProcess([], 0, "", "")      # the second ps: nothing of them is left
        with mock.patch.object(passloop.commands, "outside",
                               side_effect=[subprocess.CompletedProcess([], 0, listed, ""), gone]), \
                mock.patch.object(passloop.os, "getpgid", return_value=101), \
                mock.patch.object(passloop.os, "killpg") as group, mock.patch.object(passloop.os, "kill") as one:
            self.assertEqual(api.stop_status_loops("/s/status"), 1)
        group.assert_called_once_with(101, passloop.signal.SIGTERM)
        one.assert_not_called()


class PassTime(unittest.TestCase):
    """The lock's line of words says how long the pass has run ("· 4 min"), from when its record says it began; the
    finished line says its open comments, kept in the record at its end."""

    def setUp(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-passtime-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.status = os.path.join(folder, "status")

    def test_the_minutes_come_from_when_the_pass_began(self):
        self.assertIsNone(api.pass_minutes(self.status), "no record: a loop a session started itself")
        files.write_json(self.status + ".pass.json", {"marker": "9", "started": "2026-10-12T09:00:00Z"})
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-12T09:04:59Z"}):
            self.assertEqual(api.pass_minutes(self.status), 4)
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-10-12T08:59:00Z"}):
            self.assertEqual(api.pass_minutes(self.status), 0, "a clock set back: never below 0")

    def test_finish_keeps_the_open_comments_for_the_finished_line(self):
        files.write_json(self.status + ".pass.json", {"marker": "9", "head": "abc"})
        with mock.patch.object(passloop.subprocess, "run") as run:
            run.return_value = subprocess.CompletedProcess([], 0, "final status pushed\n", "")
            self.assertEqual(api.finish_pass(API, 7, "9", self.status, None, 2), "final status pushed")
            self.assertEqual(api.finish_pass(API, 7, "9", self.status, None), "final status pushed")
        self.assertEqual(api.pass_record(self.status), {"marker": "9", "head": "abc", "comments": 2},
                         "not known: the count kept stays")


if __name__ == "__main__":
    unittest.main()
