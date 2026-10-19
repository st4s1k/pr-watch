"""A review whose Claude Code froze (bin/reviews/frozen.py, through the sessions' turn): a window whose screen shows the
spinner and has not changed for 10 min, its transcript not growing, is stopped, said once in Errors and queued
again once; a second freeze stays stopped; a moving spinner changes nothing; a frozen window gets no nudge. In one
process, tmux and GitHub mocked: seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import paneinput, tmux  # noqa: E402
import background  # noqa: E402
import limitsaid  # noqa: E402
import passstop  # noqa: E402
import prwatch  # noqa: E402
from reviews import frozen, keepgoing  # noqa: E402
import stoppedlock  # noqa: E402

AT = "2026-10-19T14:13:00Z"


def at(minutes=0):
    return prwatch.parse_stamp(AT) + timedelta(minutes=minutes)


def spinner(timer):
    return f"✻ Thinking… ({timer} · esc to interrupt)\n> "


class Frozen(unittest.TestCase):

    def setUp(self):
        folder = tempfile.mkdtemp(prefix="frozen-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.state = os.path.join(folder, "state")
        os.makedirs(self.state)
        self.config = {"state_dir": self.state, "check_interval": 60,
                       "repos": [{"name": "orders", "host": "github.com", "repo": "acme/orders", "me": "me"}],
                       "auto_review": {"enabled": True, "background": True}}
        self.screen = spinner("7m 7s")
        self.log_size = 100
        self.addCleanup(mock.patch.stopall)
        mock.patch.object(paneinput, "screen", side_effect=lambda name: self.screen).start()
        mock.patch.object(paneinput, "size", side_effect=lambda path: self.log_size).start()
        mock.patch.object(limitsaid.health, "transcript", return_value="/log.jsonl").start()
        mock.patch.object(tmux, "server_of", return_value=tmux.SERVER).start()
        mock.patch.object(tmux, "dead", return_value=None).start()
        mock.patch.object(tmux, "kill").start()
        self.killed = mock.patch.object(frozen, "end_process").start()
        self.take_off = mock.patch.object(stoppedlock, "take_off", return_value=("", "")).start()
        mock.patch.object(background.prwatch, "fold_finished", return_value=(None, "")).start()
        self.nudge = mock.patch.object(keepgoing, "nudge", return_value=None).start()
        self.record = {"name": background.session_name("orders", 156), "repo": "orders", "pr": 156,
                       "session": "s-orders-156", "startedAt": AT, "limit": 60, "lines": 40, "queuedAt": AT,
                       "begun": True, **passstop.kept({"at": AT, "since": AT, "placed": 0, "lines": 40})}
        self.sessions = {self.record["name"]: self.record}

    def look(self, minutes):
        return background.settle_one(self.config, self.sessions, self.record["name"], at(minutes))

    def queued(self):
        return background.load(background.home(self.config, "queue.json"), [])

    def test_a_screen_that_stays_the_same_for_10_min_is_stopped_said_once_and_queued_again(self):
        self.assertEqual(self.look(0), [])
        self.assertEqual(self.look(9), [])
        self.assertIn(self.record["name"], self.sessions)
        said = self.look(10)
        self.assertEqual(self.sessions, {})
        self.killed.assert_called_once_with(self.record["name"])
        self.take_off.assert_called_once()
        self.assertIn("Claude Code froze in the review of orders #156; started again", said[0][1] or said[0][0])
        [waiting] = self.queued()
        self.assertEqual((waiting["repo"], waiting["pr"], waiting["retried"]), ("orders", 156, True))
        errors = open(os.path.join(self.state, "errors.log")).read()
        self.assertEqual(errors.count("Claude Code froze in the review of orders #156; started again"), 1)

    def test_a_spinner_that_moves_is_not_frozen(self):
        for minute in range(0, 25, 5):
            self.screen = spinner(f"{minute}m 7s")
            self.assertEqual(self.look(minute), [])
        self.assertIn(self.record["name"], self.sessions)
        self.killed.assert_not_called()

    def test_a_transcript_that_grows_is_not_frozen(self):
        for minute in range(0, 25, 5):
            self.log_size += 50
            self.assertEqual(self.look(minute), [])
        self.killed.assert_not_called()

    def test_a_screen_with_no_spinner_is_not_frozen(self):
        self.screen = "> \n"
        for minute in (0, 11, 22):
            self.assertEqual(self.look(minute), [])
        self.killed.assert_not_called()

    def test_a_second_freeze_stays_stopped_and_is_said(self):
        self.record["retried"] = True
        self.look(0)
        said = self.look(10)
        self.assertEqual(self.sessions, {})
        self.assertEqual(self.queued(), [])
        self.assertIn("not started again", said[0][0])
        errors = open(os.path.join(self.state, "errors.log")).read()
        self.assertIn("Claude Code froze in the review of orders #156", errors)

    def test_a_window_that_stays_the_same_gets_no_nudge(self):
        self.record["begun"] = True
        self.look(0)
        self.nudge.reset_mock()
        self.look(5)
        self.nudge.assert_not_called()
        self.assertTrue(frozen.still(self.record))


if __name__ == "__main__":
    unittest.main()
