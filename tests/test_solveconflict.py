"""Solve on a conflict's row of a My PRs card (bin/solveconflict.py): the conflict goes to the PR's ticket's session
as a change to make, once per (main, PR head), with the files and the conflict pass's notes; with no session of yours
on the ticket, PR Watch's own session takes it (the PR's Auto-fix on, the claim's wait skipped). The maintainer,
2026-10-13: "I think your picks are reasonable". No sandbox: a temporary state folder; the conflict record, the
ticket's sessions and the hand-over are swapped at their modules."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(REPO, "bin"))
import minesteps  # noqa: E402
import solveconflict  # noqa: E402
import takeover  # noqa: E402
from handed import api as handed  # noqa: E402

T0 = datetime(2026, 10, 17, 9, 0, tzinfo=timezone.utc)
PR = {"number": 230, "head": "a1b2c3d4e5", "behindMain": {"branch": "main", "main": "9f8e7d6c5b", "conflicts": True}}
CONFLICT = {"branch": "main", "main": "9f8e7d6", "files": ["src/a.py", "src/b.py"], "after": ["#228"],
            "suggestions": "src/a.py: keep both imports"}
OURS = {"session": "id-api-12", "name": "API-12", "messaging": True}


class Solve(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="solve-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [{"name": "api"}]}
        self.hands = []

        def hand(config, repo_name, number, what, why, by, now=None):
            self.hands.append(what)
            return 0, f"{handed.add(self.state, repo_name, number, what, why, by, '2026-10-17T09:00:00Z')}: handed"
        for target, value in ((solveconflict.rebase, "conflict_card"), (solveconflict.selfreview, "read")):
            patcher = mock.patch.object(target, value, return_value=CONFLICT if value == "conflict_card" else {})
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = mock.patch.object(solveconflict.solverebase, "command", return_value="")
        self.command = patcher.start()
        self.addCleanup(patcher.stop)
        for name, value in (("hand", hand),):
            patcher = mock.patch.object(solveconflict.handchange, name, side_effect=value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def chosen(self, sessions):
        return mock.patch.object(solveconflict.ticketsession, "chosen",
                                 return_value={"ticket": "API-12", "sessions": sessions, "ended": None})

    def test_tells_the_tickets_session_once_with_the_files(self):
        with self.chosen([OURS]), mock.patch.object(solveconflict.myprs, "put_auto_fix") as put:
            ok, said = solveconflict.solve(self.config, "api", PR, T0, sessions=[OURS])
            self.assertTrue(ok, said)
            self.assertIn("API-12", said)
            ok, again = solveconflict.solve(self.config, "api", PR, T0, sessions=[OURS])
        self.assertTrue(ok)
        self.assertIn("on it already", again)
        self.assertEqual(len(self.hands), 1)
        self.assertEqual(self.hands[0], "PR 230 conflicts with main after #228 merged: rebase on main, fix the "
                         "conflicts, run the tests, push with a lease. It conflicts in src/a.py, src/b.py. The conflict "
                         "pass's notes per file: src/a.py: keep both imports")
        put.assert_not_called()
        self.assertEqual(solveconflict.card(self.config, "api", PR)["at"], "2026-10-17T09:00:00Z")

    def test_the_hand_names_the_exact_rebase(self):
        self.command.return_value = "git rebase --onto 9f8e7d6c5b4a bc25d68a1b2c"
        with self.chosen([OURS]):
            ok, said = solveconflict.solve(self.config, "api", PR, T0, sessions=[OURS])
        self.assertTrue(ok, said)
        self.command.assert_called_once_with(self.config, "api", PR, "main")
        self.assertTrue(self.hands[0].endswith(" Run exactly: git rebase --onto 9f8e7d6c5b4a bc25d68a1b2c"))

    def test_with_none_pr_watchs_own_session_starts(self):
        with self.chosen([]), \
                mock.patch.object(solveconflict.myprs, "auto_fix_enabled", return_value=True), \
                mock.patch.object(solveconflict.myprs, "auto_fix_on", return_value=False), \
                mock.patch.object(solveconflict.myprs, "put_auto_fix") as put, \
                mock.patch.object(solveconflict.ticketsession, "of_pr", return_value={"key": "API-12"}), \
                mock.patch.object(solveconflict.claimwait, "skip") as skip:
            ok, said = solveconflict.solve(self.config, "api", PR, T0, sessions=[])
        self.assertTrue(ok, said)
        self.assertIn("PR Watch's own session takes it", said)
        put.assert_called_once()
        skip.assert_called_once_with(self.config, "API-12", T0)
        self.assertEqual(takeover.changes(self.config, "api", 230), ["h1"])   # the start's work: devstart.run
        self.assertEqual(solveconflict.card(self.config, "api", PR)["who"], solveconflict.OWN)

    def test_a_second_press_while_it_is_on_it_does_nothing(self):
        with self.chosen([]), mock.patch.object(solveconflict, "own_session", return_value="; started") as own:
            solveconflict.solve(self.config, "api", PR, T0, sessions=[])
            ok, said = solveconflict.solve(self.config, "api", PR, T0, sessions=[])
        self.assertTrue(ok)
        self.assertIn("on it already", said)
        self.assertEqual(len(self.hands), 1)
        own.assert_called_once()

    def test_no_conflict_no_solve(self):
        with mock.patch.object(solveconflict.rebase, "conflict_card", return_value=None):
            ok, said = solveconflict.solve(self.config, "api", dict(PR, behindMain=None), T0, sessions=[])
        self.assertFalse(ok)
        self.assertEqual(self.hands, [])

    def test_a_new_main_solves_again(self):
        with self.chosen([OURS]):
            solveconflict.solve(self.config, "api", PR, T0, sessions=[OURS])
            moved = dict(PR, behindMain=dict(PR["behindMain"], main="1234567890"))
            with mock.patch.object(solveconflict.rebase, "conflict_card", return_value=dict(CONFLICT, main="1234567")):
                solveconflict.solve(self.config, "api", moved, T0, sessions=[OURS])
        self.assertEqual(len(self.hands), 2)

    def test_by_itself_solves_once_with_the_switch_on_not_off(self):
        config = dict(self.config, solve_conflicts={"on": False})
        with self.chosen([OURS]):
            self.assertEqual(solveconflict.by_itself(config, "api", PR, T0, sessions=[OURS]), None)
            self.assertEqual(self.hands, [], "off: a conflict waits for your Solve")
            config = dict(self.config)                                   # on by default
            solveconflict.by_itself(config, "api", PR, T0, sessions=[OURS])
            self.assertEqual(len(self.hands), 1)
            change = solveconflict.devtell.of(config, "api", 230)[solveconflict.SAID]["id"]
            handed.mark(self.state, "api", 230, change, did="rebased")
            solveconflict.by_itself(config, "api", PR, T0, sessions=[OURS])
            self.assertEqual(len(self.hands), 1, "once per main and head, also after its change is done")
            moved = dict(PR, behindMain=dict(PR["behindMain"], main="1234567890"))
            with mock.patch.object(solveconflict.rebase, "conflict_card", return_value=dict(CONFLICT, main="1234567")):
                solveconflict.by_itself(config, "api", moved, T0, sessions=[OURS])
        self.assertEqual(len(self.hands), 2, "a new main hands again")
        stacked = dict(PR, number=231, behindMain={"branch": "feature/x", "main": None, "conflicts": True})
        with mock.patch.object(solveconflict.rebase, "conflict_card", return_value=dict(CONFLICT, main="")):
            solveconflict.by_itself(config, "api", stacked, T0, sessions=[OURS])
        self.assertEqual(len(self.hands), 2, "a PR built on another is the stack's, not Solve's")
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("api #230: Solve by itself: api #230: its conflict to", log.read())

    def test_the_watchers_step_solves_each_conflicting_pr_of_the_fresh_cards_only(self):
        with self.chosen([OURS]):
            minesteps.solve_repo(self.config, {"name": "api"}, {"mine": [PR], "stale": True})
            self.assertEqual(self.hands, [], "cards kept from an earlier check: nothing")
            minesteps.solve_repo(self.config, {"name": "api"}, {"mine": [PR]})
            minesteps.solve_repo(self.config, {"name": "api"}, {"mine": [PR]})
        self.assertEqual(len(self.hands), 1)
        self.assertEqual(minesteps.steps(dict(self.config, solve_conflicts={"on": False}))[3], False)


if __name__ == "__main__":
    unittest.main()
