"""bin/startfail.py: a start that fails for every PR tells the page whether Re-run setup fixes it (Claude Code not
logged in) or not (tmux: command too long), so the header's link opens Setup or the Errors panel. Seconds."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import startfail  # noqa: E402
from health import login  # noqa: E402

SINCE = "2026-10-09T22:47:00Z"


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


if __name__ == "__main__":
    unittest.main()
