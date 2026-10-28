"""The PR table's moves a check really sees (prstates.py): Fixing to Pushing, Pushing back to Staged, Fixing to In
review, a merge or close from any state (read at a check only, never drawn as an arrow), and the moves still refused.
No files; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import statemachine  # noqa: E402
from tickets import prstates  # noqa: E402

PR = prstates.PR


class Moves(unittest.TestCase):

    def test_a_check_sees_the_quick_moves(self):
        for frm, to in [("Fixing", "Pushing"), ("Pushing", "Staged"), ("Fixing", "In review")]:
            self.assertIsNotNone(statemachine.allowed(PR, frm, to, "check"), f"{frm} to {to}")

    def test_a_check_sends_an_in_review_pr_with_fixes_staged_on_to_pushing(self):
        self.assertIsNotNone(statemachine.allowed(PR, "In review", "Pushing", "check"))
        self.assertIn(("In review", "Pushing"), {(frm, to) for frm, to, _ in statemachine.moves(PR)})

    def test_a_check_sends_a_fix_with_nothing_open_back_to_waits_for_github(self):
        self.assertIsNotNone(statemachine.allowed(PR, "Fixing", "Waits for GitHub", "check"))
        self.assertIn(("Fixing", "Waits for GitHub"), {(frm, to) for frm, to, _ in statemachine.moves(PR)})

    def test_a_check_sees_a_new_head_send_an_open_state_back_to_in_review(self):
        for frm in ("Waits for GitHub", "Staged", "Your call"):
            self.assertIsNotNone(statemachine.allowed(PR, frm, "In review", "check"), f"{frm} to In review")

    def test_the_quick_moves_are_drawn(self):
        drawn = {(frm, to) for frm, to, _ in statemachine.moves(PR)}
        self.assertLessEqual({("Fixing", "Pushing"), ("Pushing", "Staged"), ("Fixing", "In review")}, drawn)

    def test_a_check_sees_a_merge_or_close_from_every_other_state(self):
        for state in [name for name in statemachine.states(PR) if name not in ("Merged", "Closed")]:
            for to in ("Merged", "Closed"):
                self.assertIsNotNone(statemachine.allowed(PR, state, to, "check"), f"{state} to {to}")

    def test_only_a_check_sends_a_merge_or_close_from_any_state(self):
        for by in ("session", "app", "you"):
            self.assertIsNone(statemachine.allowed(PR, "Fixing", "Closed", by))
            self.assertIsNone(statemachine.allowed(PR, "Fixing", "Merged", by))

    def test_a_merge_or_close_is_no_arrow_and_no_way(self):
        drawn = {(frm, to) for frm, to, _ in statemachine.moves(PR)}
        self.assertNotIn(("Fixing", "Merged"), drawn)
        self.assertFalse([pair for pair in drawn if pair[1] == "Closed"])
        self.assertEqual(statemachine.way(PR, "Fixing", "Merged", prstates.SIDE)[-3:], ["Waits for GitHub", "Merging",
                                                                                         "Merged"])

    def test_a_check_sees_the_moves_the_log_showed_missing(self):
        pairs = [("Pushing", "Waits for GitHub"), ("Pushing", "Fixing"), ("Held", "Behind main"),
                 ("Held", "Conflicts with main"), ("Held", "Check failing"), ("Behind main", "Held"),
                 ("Conflicts with main", "Held"), ("Check failing", "Held")]
        drawn = {(frm, to) for frm, to, _ in statemachine.moves(PR)}
        for frm, to in pairs:
            self.assertIsNotNone(statemachine.allowed(PR, frm, to, "check"), f"{frm} to {to}")
            self.assertIn((frm, to), drawn)

    def test_other_moves_by_a_check_are_still_refused(self):
        self.assertIsNone(statemachine.allowed(PR, "Fixing", "Merging", "check"))


if __name__ == "__main__":
    unittest.main()
