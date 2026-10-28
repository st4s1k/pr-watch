"""PR Watch's own session on a ticket, on Opus, idle with its steps open, is told to go on (bin/ticketgoon.py): once
per check, at most twice a start, the count kept in the story's start; none while its question waits for your answer,
once its plan is written (it waits for Build it), on Sonnet, or while it works. The maintainer, 2026-10-15: "queue the
rest". No sandbox: a temporary state folder and Claude Code folder, the session list and the window given."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from core import files  # noqa: E402
from kit import door_types  # noqa: E402
import ticketgoon  # noqa: E402
from tickets import starts, work  # noqa: E402

T0 = datetime(2026, 10, 16, 9, 0, tzinfo=timezone.utc)
STARTED = {"key": "ABC-11", "repo": "api", "state": "started", "at": "2026-10-16T08:00:00Z", "session": "s1",
           "tmux": "pr-watch+dev-api-ABC-1", "kind": "planning", "model": "opus", "effort": "high"}


def stamp(at):
    return at.strftime("%Y-%m-%dT%H:%M:%SZ")


class Turn(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state")}
        os.makedirs(self.config["state_dir"])
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.hold(STARTED)
        self.step("plan")
        self.typed = []
        typed = door_types(self.typed)
        typed.start()
        self.addCleanup(typed.stop)
        self.idle_since = T0 - timedelta(minutes=5)

    def hold(self, record):
        files.write_json(starts.path(self.config["state_dir"]), {"ABC-1": record})

    def kept(self):
        return starts.kept(self.config["state_dir"])["ABC-1"]

    def step(self, name):
        work.step(self.config["state_dir"], "ABC-11", name, T0 - timedelta(minutes=30))

    def turn(self, now=T0, busy=False):
        row = {"session": "s1", "pid": 1, "busy": busy, "waiting": "", "since": stamp(self.idle_since), "updated": 1,
               "started": 1}
        with mock.patch.object(ticketgoon.health, "sessions", return_value=[row]):
            ticketgoon.turn(self.config, now)

    def test_an_idle_planning_session_is_told_what_is_open_and_its_count_kept(self):
        self.turn()
        self.assertEqual([(window, text.split("\n")[0]) for window, text in self.typed], [(
            "pr-watch+dev-api-ABC-1", "Your task still has open items: the plan in plan.md, then the step planned. "
            "Continue with them. If one is blocked, say what is blocking it.")])
        self.assertEqual((self.kept()["nudged"], self.kept()["nudgedAt"]), (1, stamp(T0)))
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            lines = [line for line in log if "go on with its open items" in line]
        self.assertEqual(len(lines), 1, "the door's one line for the nudge")
        self.assertIn("(1 of 2)", lines[0])

    def test_at_most_twice_a_start(self):
        for minutes in (0, 10, 20, 30):
            self.idle_since = T0 + timedelta(minutes=minutes - 5)   # it worked between two checks each time
            self.turn(T0 + timedelta(minutes=minutes))
        self.assertEqual((len(self.typed), self.kept()["nudged"]), (2, 2))

    def test_none_while_its_question_waits_for_your_answer(self):
        work.ask(self.config["state_dir"], "ABC-11", "Which endpoint?", T0 - timedelta(minutes=10))
        self.turn()
        self.assertEqual(self.typed, [])
        self.assertNotIn("nudged", self.kept())

    def test_none_once_its_plan_is_written_or_on_its_draft_pr(self):
        for name in ("planned", "pr"):
            self.step(name)
            self.turn()
        self.assertEqual(self.typed, [])

    def test_none_on_sonnet_or_while_it_works(self):
        self.hold(dict(STARTED, kind="building", model="sonnet", effort="medium"))
        self.step("build")
        self.turn()
        self.hold(STARTED)
        self.turn(busy=True)
        self.assertEqual(self.typed, [])

    def test_a_building_session_on_opus_is_told_its_build_steps(self):
        self.hold(dict(STARTED, kind="building"))
        self.step("test")
        self.turn()
        self.assertIn("open items: the tests, then the PR.", self.typed[0][1])

    def test_the_check_point_gives_its_time_as_text(self):
        hooks = {}
        ticketgoon.register(mock.Mock(on=lambda point, hook: hooks.update({point: hook})))
        row = {"session": "s1", "pid": 1, "busy": False, "waiting": "", "since": stamp(self.idle_since), "updated": 1,
               "started": 1}
        with mock.patch.object(ticketgoon.health, "sessions", return_value=[row]), \
                mock.patch.object(ticketgoon.prwatch, "report") as report:
            hooks["check"](self.config, self.config["state_dir"], stamp(T0))
        self.assertEqual(len(self.typed), 1)
        report.assert_not_called()
        self.assertEqual(self.kept()["nudged"], 1)


if __name__ == "__main__":
    unittest.main()
