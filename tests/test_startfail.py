"""bin/startfail.py: a start that fails for every PR tells the page whether Re-run setup fixes it (Claude Code not
logged in) or not (tmux: command too long), so the header's link opens Setup or the Errors panel; the Fix of a start
that failed names its cause, and the PR when its start command is too long for tmux. Seconds."""
import os
import sys
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import startfail  # noqa: E402
from health import login  # noqa: E402

SINCE = "2026-10-09T22:47:00Z"
NOW = datetime(2026, 10, 9, 22, 47, tzinfo=timezone.utc)
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
CONFIG = {"state_dir": "unused"}                       # read only for a repo's own folder, clone or fetch
TOO_LONG = "tmux: command too long"


class NoneStarts(unittest.TestCase):

    def test_not_logged_in_is_setup_s_to_fix(self):
        found = startfail.none_starts({"": {"why": login.LOGGED_OUT, "since": SINCE}})
        self.assertEqual(found, {"why": login.LOGGED_OUT, "since": SINCE, "setupFixes": True})

    def test_tmux_command_too_long_is_not_setup_s(self):
        """The maintainer, 2026-10-10: "that's a weird easteregg, clicking on background reviews not starting opens
        the setup": Setup has nothing for it."""
        found = startfail.none_starts({"": {"why": "tmux: command too long", "since": SINCE}})
        self.assertEqual(found, {"why": "tmux: command too long", "since": SINCE, "setupFixes": False})

    def test_a_slow_login_check_is_not_setup_s(self):
        slow = login.SLOW.format(name="Claude Code", seconds=30)
        self.assertFalse(startfail.none_starts({"": {"why": slow, "since": SINCE}})["setupFixes"])

    def test_none_while_only_a_pr_s_own_start_fails(self):
        self.assertIsNone(startfail.none_starts({"api#220": {"why": "tmux: command too long", "since": SINCE}}))
        self.assertIsNone(startfail.none_starts({}))


class StartHint(unittest.TestCase):
    """The Fix names the cause. The maintainer, 2026-10-10, on the Health row: "Fix: Check that tmux starts a session"
    for a PR's start command too long for tmux, while tmux worked."""

    def test_a_command_too_long_names_its_pr_and_not_tmux_new_session(self):
        self.assertEqual(startfail.start_hint(CONFIG, API, TOO_LONG, "api#196"),
                         "The review of api #196 cannot start because its start command is too long for tmux. This is "
                         "a fault in PR Watch, so you have nothing to fix. This PR waits and is tried again at each "
                         "check; the others start.")

    def test_every_pr_s_command_too_long_names_the_pr_it_failed_on(self):
        hint = startfail.start_hint(CONFIG, None, TOO_LONG, "", pr="api #196")
        self.assertTrue(hint.startswith("The review of api #196 cannot start because"), hint)
        self.assertTrue(hint.endswith("The PRs wait and are tried again at each check."), hint)
        self.assertNotIn("tmux new-session", hint)

    def test_a_command_too_long_with_no_pr_known_says_a_review(self):
        """failing.json kept from before its "pr"."""
        self.assertTrue(startfail.start_hint(CONFIG, None, TOO_LONG, "").startswith(
            "A review cannot start because its start command is too long for tmux."))

    def test_another_tmux_error_keeps_the_tmux_hint(self):
        self.assertEqual(startfail.start_hint(CONFIG, None, "tmux: no server running", ""),
                         "Check that tmux starts a session: tmux new-session in a terminal says why. The PRs wait and "
                         "are tried again at each check.")

    def test_not_logged_in_keeps_the_login_hint(self):
        self.assertTrue(startfail.start_hint(CONFIG, None, login.LOGGED_OUT, "").startswith("Log Claude Code in: "))

    def test_another_cause_says_only_what_waits(self):
        self.assertEqual(startfail.start_hint(CONFIG, API, "no such file", "api#196"),
                         "This PR waits and is tried again at each check; the others start.")


class HealthRow(unittest.TestCase):

    def test_none_started_for_a_command_too_long_names_the_pr(self):
        found = {"failing": {"why": TOO_LONG, "since": SINCE, "pr": "api #196"}, "held": {}}
        level, _, fix = startfail.health_row(CONFIG, found)
        self.assertEqual(level, "red")
        self.assertTrue(fix.startswith("The review of api #196 cannot start"), fix)
        self.assertNotIn("tmux new-session", fix)

    def test_a_pr_held_by_its_command_too_long_is_named(self):
        found = {"failing": None, "held": {"api#196": {"why": TOO_LONG, "since": SINCE}}}
        level, _, fix = startfail.health_row(CONFIG, found)
        self.assertEqual(level, "amber")
        self.assertTrue(fix.startswith("The review of api #196 cannot start"), fix)


class NotStarted(unittest.TestCase):
    """The Errors panel's Fix names the PR whose start failed; failing.json keeps it for the Health row."""

    def not_started(self, failing, key):
        with mock.patch.object(startfail.prwatch, "report") as report:
            startfail.not_started(CONFIG, failing, API, {"pr": 196}, RuntimeError(TOO_LONG), NOW, key=key)
        return report.call_args.kwargs["fix_hint"]

    def test_every_pr_s_start_keeps_the_pr_it_failed_on(self):
        failing = {}
        fix = self.not_started(failing, "")
        self.assertEqual(failing, {"": {"why": TOO_LONG, "since": SINCE, "pr": "api #196"}})
        self.assertTrue(fix.startswith("The review of api #196 cannot start"), fix)

    def test_the_same_reason_again_names_the_pr_it_fails_on_now(self):
        """A record from before its "pr", or of a PR that left the line: its time stays."""
        failing = {"": {"why": TOO_LONG, "since": "2026-10-09T20:00:00Z", "pr": "api #195"}}
        self.not_started(failing, "")
        self.assertEqual(failing, {"": {"why": TOO_LONG, "since": "2026-10-09T20:00:00Z", "pr": "api #196"}})

    def test_a_pr_s_own_start_keeps_it_in_its_key_alone(self):
        failing = {}
        fix = self.not_started(failing, "api#196")
        self.assertEqual(failing, {"api#196": {"why": TOO_LONG, "since": SINCE}})
        self.assertTrue(fix.startswith("The review of api #196 cannot start"), fix)


if __name__ == "__main__":
    unittest.main()
