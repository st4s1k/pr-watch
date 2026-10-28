"""A rebase the fix session reported done and has not pushed (bin/handed/rebased.py): the PR's head on GitHub is still
the one it was done on. The maintainer, 2026-10-27, trading #201: the fix session rebased at 16:40 and held the push for
its build (about 80 min); the card kept asking him to fix a conflict already fixed. Plain temporary state, one real
git folder for the sha."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from handed import api as handed  # noqa: E402

OLD, NEW = "a1b2c3d4e5f6", "1a7e4fc90123"
ASK = "PR 201 conflicts with main: rebase on main, fix the conflicts, run the tests, push with a lease."
NOW = datetime(2026, 10, 27, 16, 45, tzinfo=timezone.utc)


class Rebased(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="rebased-")
        self.addCleanup(shutil.rmtree, self.state, True)

    def hand(self, what=ASK, at="2026-10-27T16:40:00Z", head=OLD, sha=NEW, did="rebased, tests running"):
        change = handed.add(self.state, "api", 201, what, "", "Solve", "2026-10-27T16:30:00Z")
        handed.done(self.state, "api", 201, change, did, at, head, folder="/work/api", rebased=sha)
        return change

    def found(self, head=OLD):
        return handed.rebased(self.state, "api", 201, head, NOW)

    def test_a_rebase_done_while_the_pr_still_has_the_old_head_is_not_pushed_yet(self):
        change = self.hand()
        self.assertEqual(self.found(), {"id": change, "sha": NEW, "at": "2026-10-27T16:40:00Z", "by": "Solve", "ends": ""})

    def test_the_push_clears_it(self):
        change = self.hand()
        self.assertIsNone(self.found(head=NEW), "the PR's head moved: pushed")
        handed.pushed(self.state, "api", 201, [change], NEW, "2026-10-27T17:50:00Z")
        self.assertIsNone(self.found(), "marked pushed")

    def test_only_a_rebase_with_a_new_sha_counts(self):
        self.hand(sha="")
        self.hand(sha=OLD)
        self.assertIsNone(self.found())

    def test_the_end_follows_the_last_wait_from_done_to_push(self):
        earlier = self.hand(at="2026-10-26T10:00:00Z")
        handed.pushed(self.state, "api", 201, [earlier], "b2c3d4e5f6a7", "2026-10-26T11:20:00Z")
        self.hand()
        self.assertEqual(self.found(head=OLD)["ends"], "2026-10-27T18:00:00Z", "16:40 + the 80 min of the last wait")

    def test_the_new_sha_is_the_folders_head(self):
        folder = os.path.join(self.state, "work")
        os.makedirs(folder)
        for args in (["init", "-q"], ["-c", "user.name=a", "-c", "user.email=a@b", "commit", "-q", "--allow-empty", "-m", "x"]):
            subprocess.run(["git", "-C", folder, *args], check=True)
        head = subprocess.run(["git", "-C", folder, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
        self.assertEqual(handed.local_sha(ASK, folder, OLD), head)
        self.assertEqual(handed.local_sha("rename the helper", folder, OLD), "", "not a rebase")
        self.assertEqual(handed.local_sha(ASK, folder, head), "", "nothing moved")
        self.assertEqual(handed.local_sha(ASK, "", OLD), "", "no folder")


if __name__ == "__main__":
    unittest.main()
