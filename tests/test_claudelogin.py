"""Claude Code's login check (bin/claudelogin.py): only `"loggedIn": false`, or a non-zero exit with no JSON, is logged
out; a check that does not answer in time is its own words, never "not logged in"; a good answer is kept 10 min, so
the next start does not run the command again. No sandbox: `claude auth status` answered by a stand-in, a temporary
state folder."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import claudelogin  # noqa: E402

CLAUDE = "/opt/claude"
NOON = datetime(2026, 10, 6, 12, 0, tzinfo=timezone.utc)
LOGGED_IN = '{"loggedIn": true, "authMethod": "claude.ai"}'


def answered(code, out=""):
    """A `claude auth status` that exits with `code` after printing `out`."""
    return lambda command, **_: subprocess.CompletedProcess(command, code, out, "")


def hangs(command, timeout, **_):
    raise subprocess.TimeoutExpired(command, timeout)


class Check(unittest.TestCase):
    def check(self, answer):
        with mock.patch.object(claudelogin.subprocess, "run", side_effect=answer) as run:
            said = claudelogin.check(CLAUDE)
        self.assertEqual(run.call_args.args[0], [CLAUDE, "auth", "status"])
        return said

    def test_logged_in_says_so(self):
        self.assertEqual(self.check(answered(0, LOGGED_IN)), (True, ""))

    def test_logged_out_only_when_it_says_so_or_fails_with_no_json(self):
        out = (False, "Claude Code is not logged in (claude auth login)")
        self.assertEqual(self.check(answered(1, '{"loggedIn": false, "authMethod": "none"}')), out)
        self.assertEqual(self.check(answered(0, '{"loggedIn": false}')), out, "its JSON wins over its exit")
        self.assertEqual(self.check(answered(1, "Not logged in")), out, "no JSON: its exit says")

    def test_an_answer_without_json_that_exits_0_is_logged_in(self):
        self.assertEqual(self.check(answered(0, "Logged in as you")), (True, ""))
        self.assertEqual(self.check(answered(2, LOGGED_IN)), (True, ""), "its JSON wins over its exit")

    def test_a_check_that_does_not_answer_in_time_is_not_logged_out(self):
        logged_in, why = self.check(hangs)
        self.assertIsNone(logged_in)
        self.assertEqual(why, "Claude Code did not answer its login check in 30 s")
        self.assertNotIn("not logged in", why)
        self.assertNotIn("claude auth login", why)

    def test_a_check_that_cannot_run_is_not_logged_out(self):
        def missing(command, **_):
            raise FileNotFoundError(2, "No such file or directory", CLAUDE)
        logged_in, why = self.check(missing)
        self.assertIsNone(logged_in)
        self.assertTrue(why.startswith("Claude Code could not run its login check: "), why)


class Ready(unittest.TestCase):
    """ready() before a background start: a good answer is kept 10 min in background/claude-login.json."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state}
        self.runs = 0

    def ready(self, answer, minutes):
        def counted(command, **options):
            self.runs += 1
            return answer(command, **options)
        with mock.patch.object(claudelogin.subprocess, "run", side_effect=counted):
            return claudelogin.ready(self.config, CLAUDE, NOON + timedelta(minutes=minutes))

    def test_a_good_answer_within_10_min_skips_the_next_check(self):
        self.assertEqual(self.ready(answered(0, LOGGED_IN), 0), (True, ""))
        self.assertEqual(self.ready(hangs, 9.9), (True, ""), "kept: the command is not run")
        self.assertEqual(self.runs, 1)
        self.assertEqual(self.ready(hangs, 10), (None, "Claude Code did not answer its login check in 30 s"),
                         "10 min old: asked again")
        self.assertEqual(self.runs, 2)

    def test_only_a_good_answer_is_kept(self):
        for answer, logged_in in ((answered(1, '{"loggedIn": false}'), False), (hangs, None)):
            self.assertEqual(self.ready(answer, 0)[0], logged_in)
        self.assertEqual(self.ready(answered(0, LOGGED_IN), 1), (True, ""), "asked each time until it is good")
        self.assertEqual(self.runs, 3)

    def test_a_clock_set_back_asks_again(self):
        self.ready(answered(0, LOGGED_IN), 5)
        self.ready(answered(0, LOGGED_IN), 0)
        self.assertEqual(self.runs, 2)


if __name__ == "__main__":
    unittest.main()
