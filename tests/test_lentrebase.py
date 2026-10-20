"""A rebase PR Watch lent (`git rebase --onto A B`) is also allowed with the PR's own branch at its end, and with a
full or a short commit id (bin/guard/lent.py). Seen 2026-10-19 on #109: the hand's text named the branch, the guard
wanted the exact words. A temporary git folder; nothing else is touched. Seconds."""
import os
import subprocess
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from guard import lent  # noqa: E402

FULL_A, FULL_B = "02cab29" + "d" * 33, "6097c0b" + "e" * 33


class Rebase(unittest.TestCase):

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = os.path.realpath(folder.name)
        subprocess.run(["git", "init", "-q", "-b", "feature/API-4816", self.folder], check=True)
        self.limits = {lent.LENT: [{"folder": self.folder,
                                    "words": ["git", "rebase", "--onto", "02cab29", "6097c0b"]}]}

    def allows(self, command):
        return lent.allows(command, self.folder, self.limits)

    def test_the_hand_s_command_with_the_pr_s_branch_at_its_end_is_allowed(self):
        self.assertTrue(self.allows("git rebase --onto 02cab29 6097c0b"))
        self.assertTrue(self.allows("git rebase --onto 02cab29 6097c0b feature/API-4816"))

    def test_another_branch_name_is_refused(self):
        self.assertFalse(self.allows("git rebase --onto 02cab29 6097c0b main"))
        self.assertFalse(self.allows("git rebase --onto 02cab29 6097c0b feature/API-4816 extra"))

    def test_the_full_id_of_a_lent_short_one_is_allowed(self):
        self.assertTrue(self.allows(f"git rebase --onto {FULL_A} {FULL_B}"))
        self.assertTrue(self.allows(f"git rebase --onto {FULL_A} {FULL_B} feature/API-4816"))

    def test_another_id_or_one_too_short_is_refused(self):
        self.assertFalse(self.allows(f"git rebase --onto {FULL_B} {FULL_A}"))
        self.assertFalse(self.allows("git rebase --onto 02cab 6097c0"))

    def test_a_lent_cherry_pick_takes_no_branch(self):
        self.limits[lent.LENT] = [{"folder": self.folder, "words": ["git", "cherry-pick", "02cab29"]}]
        self.assertFalse(self.allows("git cherry-pick 02cab29 feature/API-4816"))


if __name__ == "__main__":
    unittest.main()
