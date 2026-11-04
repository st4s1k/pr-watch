"""A review whose first message a hook blocked (bin/reviews/blocked.py, through the sessions' turn): a transcript with
the blocked-by-hook line and no assistant turn is stopped at the next turn, said once in Errors with the hook's words and
queued again once; one with an assistant turn is left alone. In one process, tmux and GitHub mocked: seconds."""
import json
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
from reviews import blocked, frozen, keepgoing  # noqa: E402
import stoppedlock  # noqa: E402

AT = "2026-10-19T14:13:00Z"


def at(minutes=0):
    return prwatch.parse_stamp(AT) + timedelta(minutes=minutes)


def spinner(timer):
    return f"✻ Thinking… ({timer} · esc to interrupt)\n> "


HOOK = "UserPromptSubmit operation blocked by hook: SonarQube secret scanning is inactive: not authenticated"


class Blocked(unittest.TestCase):

    def setUp(self):
        folder = tempfile.mkdtemp(prefix="blocked-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.state = os.path.join(folder, "state")
        os.makedirs(self.state)
        self.log = os.path.join(folder, "s.jsonl")
        self.config = {"state_dir": self.state, "check_interval": 60,
                       "repos": [{"name": "orders", "host": "github.com", "repo": "acme/orders", "me": "me"}],
                       "auto_review": {"enabled": True, "background": True}}
        self.addCleanup(mock.patch.stopall)
        mock.patch.object(paneinput, "screen", return_value="> \n").start()
        mock.patch.object(paneinput, "size", return_value=1).start()
        mock.patch.object(blocked.health, "transcript", side_effect=lambda session: self.log).start()
        mock.patch.object(tmux, "server_of", return_value=tmux.SERVER).start()
        mock.patch.object(tmux, "dead", return_value=None).start()
        mock.patch.object(tmux, "kill").start()
        self.killed = mock.patch.object(frozen, "end_process").start()
        self.take_off = mock.patch.object(stoppedlock, "take_off", return_value=("", "")).start()
        mock.patch.object(background.prwatch, "fold_finished", return_value=(None, "")).start()
        mock.patch.object(keepgoing, "nudge", return_value=None).start()
        self.record = {"name": background.session_name("orders", 156), "repo": "orders", "pr": 156,
                       "session": "s-orders-156", "startedAt": AT, "limit": 60, "lines": 40, "queuedAt": AT,
                       "begun": True, **passstop.kept({"at": AT, "since": AT, "placed": 0, "lines": 40})}
        self.sessions = {self.record["name"]: self.record}

    def write(self, *entries):
        with open(self.log, "w") as out:
            out.write("".join(json.dumps(entry) + "\n" for entry in entries))

    def blocked_log(self):
        self.write({"type": "user", "message": {"content": "review"}},
                   {"type": "system", "subtype": "informational", "content": HOOK})

    def look(self, minutes=1):
        return background.settle_one(self.config, self.sessions, self.record["name"], at(minutes))

    def errors(self):
        return open(os.path.join(self.state, "errors.log")).read()

    def test_a_blocked_first_message_ends_the_session_queues_the_pass_and_reports_the_hook_once(self):
        self.blocked_log()
        said = self.look()
        self.assertEqual(self.sessions, {})
        self.killed.assert_called_once_with(self.record["name"])
        self.take_off.assert_called_once()
        self.assertIn("A hook blocked the first message of the review of orders #156", said[0][1])
        [waiting] = background.load(background.home(self.config, "queue.json"), [])
        self.assertEqual((waiting["repo"], waiting["pr"], waiting["retried"]), ("orders", 156, True))
        self.assertEqual(self.errors().count(HOOK), 2)         # message and details of one record
        self.assertEqual(self.errors().count("A hook blocked the first message"), 1)

    def test_a_second_blocked_session_of_the_same_pr_adds_no_second_report(self):
        self.blocked_log()
        self.look()
        self.record["name"] = background.session_name("orders", 157) + "x"
        self.sessions = {self.record["name"]: self.record}
        self.record["retried"] = True
        self.look(2)
        self.assertEqual(len([line for line in self.errors().splitlines() if line.strip()]), 1)

    def test_a_second_block_stays_stopped_and_is_not_queued_again(self):
        self.record["retried"] = True
        self.blocked_log()
        said = self.look()
        self.assertEqual(self.sessions, {})
        self.assertEqual(background.load(background.home(self.config, "queue.json"), []), [])
        self.assertIn("not started again", said[0][0])

    def test_a_session_that_answered_is_left_alone(self):
        self.write({"type": "system", "subtype": "informational", "content": HOOK}, {"type": "assistant"})
        self.look()
        self.assertIn(self.record["name"], self.sessions)
        self.killed.assert_not_called()

    def test_a_session_with_no_block_line_is_left_alone(self):
        self.write({"type": "user", "message": {"content": "review"}})
        self.look()
        self.assertIn(self.record["name"], self.sessions)
        self.killed.assert_not_called()


if __name__ == "__main__":
    unittest.main()
