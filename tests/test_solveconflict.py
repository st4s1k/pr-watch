"""Solve on a conflict's row of a My PRs card (bin/solveconflict.py): the conflict gets its own session
(bin/conflictsession/), once per (main, PR head), with the switch "Solve conflicts by itself" on or on your press;
nothing is handed to a fix or story session. No sandbox: a temporary state folder; the conflict record, the clone and
the start's process are swapped at their modules. The maintainer, 2026-10-27: "A conflict session replaces both"."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(REPO, "bin"))
import devtell  # noqa: E402
import minesteps  # noqa: E402
import solveconflict  # noqa: E402
from conflictsession import record  # noqa: E402
from handed import api as handed  # noqa: E402

T0 = datetime(2026, 10, 28, 9, 0, tzinfo=timezone.utc)
PR = {"number": 230, "head": "a1b2c3d4e5", "behindMain": {"branch": "main", "main": "9f8e7d6c5b", "conflicts": True}}
CONFLICT = {"branch": "main", "main": "9f8e7d6", "files": ["src/a.py", "src/b.py"], "after": ["#228"]}
KEY = "9f8e7d6@a1b2c3d4e5"


class Solve(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="solve-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [{"name": "api"}]}
        self.spawned = []
        for target, name, value in ((solveconflict.rebase, "conflict_card", CONFLICT),
                                    (solveconflict.conflictsession.start.devhands, "spawn", None)):
            patcher = mock.patch.object(target, name, return_value=value,
                                        side_effect=(lambda *args: self.spawned.append(args)) if name == "spawn" else None)
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_a_conflict_starts_a_conflict_session_and_hands_nothing(self):
        solveconflict.by_itself(self.config, "api", PR, T0)
        solveconflict.by_itself(self.config, "api", PR, T0)
        self.assertEqual(len(self.spawned), 1, "once per main and head")
        self.assertEqual(record.of(self.state, "api", 230), {"key": KEY, "state": "starting", "at": "2026-10-28T09:00:00Z"})
        self.assertEqual(handed.of(self.state, "api", 230), {}, "no change handed")
        told = devtell.of(self.config, "api", 230)
        self.assertFalse(told.get("told") or told.get("solve"), "no session told")
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("api #230: Solve by itself: api #230: its conflict goes to a conflict session", log.read())

    def test_a_second_press_while_it_is_on_it_starts_nothing(self):
        ok, said = solveconflict.solve(self.config, "api", PR, T0)
        self.assertTrue(ok, said)
        ok, again = solveconflict.solve(self.config, "api", PR, T0)
        self.assertTrue(ok)
        self.assertIn("is on it already", again)
        self.assertEqual(len(self.spawned), 1)
        self.assertEqual(solveconflict.card(self.config, "api", PR)["at"], "2026-10-28T09:00:00Z")

    def test_switch_off_by_itself_starts_nothing_and_solve_starts_one(self):
        config = dict(self.config, solve_conflicts={"on": False})
        self.assertIsNone(solveconflict.by_itself(config, "api", PR, T0))
        self.assertEqual(self.spawned, [], "off: a conflict waits for your Solve")
        ok, said = solveconflict.solve(config, "api", PR, T0)
        self.assertTrue(ok, said)
        self.assertEqual(len(self.spawned), 1)
        self.assertEqual(minesteps.steps(config)[3], False)

    def test_a_new_main_never_replaces_a_session_on_it_but_starts_another_once_it_is_done(self):
        solveconflict.by_itself(self.config, "api", PR, T0)
        moved = dict(PR, behindMain=dict(PR["behindMain"], main="1234567890"))
        with mock.patch.object(solveconflict.rebase, "conflict_card", return_value=dict(CONFLICT, main="1234567")):
            solveconflict.by_itself(self.config, "api", moved, T0)
            self.assertEqual(len(self.spawned), 1, "the session finishes the conflict it was started for")
            record.change(self.state, "api", 230, {"state": "solved"})
            solveconflict.by_itself(self.config, "api", moved, T0)
        self.assertEqual(len(self.spawned), 2)
        stacked = dict(PR, number=231, behindMain={"branch": "feature/x", "main": None, "conflicts": True})
        with mock.patch.object(solveconflict.rebase, "conflict_card", return_value=dict(CONFLICT, main="")):
            solveconflict.by_itself(self.config, "api", stacked, T0)
        self.assertEqual(len(self.spawned), 2, "a PR built on another is the stack's, not Solve's")

    def test_a_branch_held_by_fixes_waits_and_by_itself_tries_again(self):
        solveconflict.by_itself(self.config, "api", PR, T0)
        record.change(self.state, "api", 230, {"state": "waits", "why": "waits: the fixes job holds the branch"})
        self.assertIsNone(solveconflict.card(self.config, "api", PR), "no session yet")
        solveconflict.by_itself(self.config, "api", PR, T0)
        self.assertEqual(len(self.spawned), 2)
        self.assertEqual(record.of(self.state, "api", 230)["state"], "starting")

    def test_a_session_whose_window_is_gone_is_not_on_it(self):
        solveconflict.by_itself(self.config, "api", PR, T0)
        record.change(self.state, "api", 230, {"state": "started", "name": "conflict-API-12-api-230"})
        with mock.patch.object(solveconflict.conflictsession.tmux, "alive", return_value=True):
            solveconflict.by_itself(self.config, "api", PR, T0)
            self.assertEqual(len(self.spawned), 1)
        with mock.patch.object(solveconflict.conflictsession.tmux, "alive", return_value=False):
            self.assertIsNone(solveconflict.card(self.config, "api", PR))
            solveconflict.by_itself(self.config, "api", PR, T0)
        self.assertEqual(len(self.spawned), 2, "Claude Code ended: another is started")

    def test_a_start_that_never_finished_is_over_after_twenty_minutes(self):
        solveconflict.by_itself(self.config, "api", PR, T0)
        solveconflict.by_itself(self.config, "api", PR, T0 + timedelta(minutes=19))
        self.assertEqual(len(self.spawned), 1)
        solveconflict.by_itself(self.config, "api", PR, T0 + timedelta(minutes=21))
        self.assertEqual(len(self.spawned), 2, "its process died")

    def test_no_conflict_no_solve(self):
        with mock.patch.object(solveconflict.rebase, "conflict_card", return_value=None):
            ok, said = solveconflict.solve(self.config, "api", dict(PR, behindMain=None), T0)
        self.assertFalse(ok)
        self.assertEqual(self.spawned, [])

    def test_the_watchers_step_solves_each_conflicting_pr_of_the_fresh_cards_only(self):
        minesteps.solve_repo(self.config, {"name": "api"}, {"mine": [PR], "stale": True})
        self.assertEqual(self.spawned, [], "cards kept from an earlier check: nothing")
        minesteps.solve_repo(self.config, {"name": "api"}, {"mine": [PR]})
        minesteps.solve_repo(self.config, {"name": "api"}, {"mine": [PR]})
        self.assertEqual(len(self.spawned), 1)


if __name__ == "__main__":
    unittest.main()
