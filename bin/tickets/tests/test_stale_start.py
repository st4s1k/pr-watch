"""A start record that says "started" while no process of its session runs: the sweep and Resume end it (tickets/settle.py)."""
import os
import sys
import unittest
from datetime import timedelta

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import clock, files  # noqa: E402
from tickets import start, starts  # noqa: E402
from tickets.tests.startfixtures import Setup, row  # noqa: E402


class StaleStart(Setup):

    def record(self, kit, age, session="s1"):
        at = (kit.clock() - age).strftime(clock.STAMP)
        files.write_json(starts.path(self.state), {"ABC-8": {"key": "ABC-8", "repo": "api", "state": "started",
                                                              "session": session, "tmux": "pr-watch-x", "at": at}})

    def test_resume_ends_a_record_over_two_minutes_old_with_no_process_and_starts_again(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")])
        self.record(kit, timedelta(minutes=3))
        self.acts.no_process.add("s1")
        self.assertEqual(self.start(kit, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "starting")
        self.assertIn("ABC-8: PR Watch's session on it ended: no process ran", kit.lines)
        self.assertEqual(self.acts.closed, [("s1", "no process ran")], "its window closes")

    def test_resume_refuses_a_record_30_seconds_old_it_is_still_coming_up(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")])
        self.record(kit, timedelta(seconds=30))
        self.acts.no_process.add("s1")
        self.assertEqual(self.start(kit, "ABC-8"), (409, {"ok": False, "message": "PR Watch's session is on ABC-8 already"}))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "started")

    def test_a_failed_tmux_read_with_a_live_process_ends_nothing(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")])
        self.record(kit, timedelta(minutes=30))             # the fake acts' ended() says "" as a failed read does
        start.sweep(kit, self.state, self.acts)
        self.assertEqual(self.start(kit, "ABC-8")[0], 409)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "started")

    def test_the_sweep_ends_a_record_with_no_process_but_not_a_young_one(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")])
        self.acts.no_process.add("s1")
        self.record(kit, timedelta(seconds=30))
        start.sweep(kit, self.state, self.acts)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "started")
        kit.clock.move(minutes=3)
        start.sweep(kit, self.state, self.acts)
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["state"], kept["error"], kept["crashed"]), ("ended", "no process ran", True))


if __name__ == "__main__":
    unittest.main()
