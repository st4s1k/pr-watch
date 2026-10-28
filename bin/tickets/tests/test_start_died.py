"""A start whose process died: the sweep fails it at once with the last step it reached and its error line; one whose
process still runs is left alone (tickets/startlog.py)."""
import os
import subprocess
import sys
import unittest
from datetime import timedelta

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import clock, files  # noqa: E402
from tickets import start, startlog, starts, work  # noqa: E402
from tickets.tests.startfixtures import Setup, row  # noqa: E402


class DiedStart(Setup):

    def starting(self, kit, pid, log=""):
        at = (kit.clock() - timedelta(minutes=1)).strftime(clock.STAMP)
        files.write_json(starts.path(self.state), {"ABC-8": {"key": "ABC-8", "repo": "api", "state": "starting",
                                                              "at": at}})
        os.makedirs(work.folder(self.state, "ABC-8"), exist_ok=True)
        startlog.kept(self.state, "ABC-8", pid)
        with open(startlog.path(self.state, "ABC-8", startlog.LOG), "w", encoding="utf-8") as handle:
            handle.write(log)

    def dead_pid(self):
        process = subprocess.Popen([sys.executable, "-c", "pass"])
        process.wait()
        return process.pid

    def test_a_start_whose_process_is_gone_fails_at_the_next_sweep_with_the_last_step_it_reached(self):
        kit = self.kit([row("ABC-8")])
        self.starting(kit, self.dead_pid(), "step: worktree\nstep: guard\n")
        start.sweep(kit, self.state, self.acts)
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["state"], kept["error"]), ("failed", "its start stopped after guard"))

    def test_a_start_that_raised_keeps_its_error_line(self):
        kit = self.kit([row("ABC-8")])
        self.starting(kit, self.dead_pid(), "step: worktree\nTraceback (most recent call last):\nKeyError: 'repo'\n")
        start.sweep(kit, self.state, self.acts)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["error"], "its start stopped after worktree: KeyError: 'repo'")

    def test_a_start_whose_process_still_runs_is_left_alone(self):
        kit = self.kit([row("ABC-8")])
        self.starting(kit, os.getpid(), "step: worktree\n")
        start.sweep(kit, self.state, self.acts)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "starting")


if __name__ == "__main__":
    unittest.main()
