"""Auto-fix's worktree for a PR when another worktree of PR Watch's clone still has the PR's branch checked out
(bin/devsession/branchholder.py, called by devhands.Hands.worktree). Real git in temporary folders, no network: a clean worktree
of a session under checkouts/.dev/ is stepped off the branch; your own checkout or a dirty worktree is left as it is
and the refusal names who must step off."""
import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import devhands  # noqa: E402

BRANCH = "feature/ABC-1"


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, *args], capture_output=True, text=True, check=True).stdout.strip()


class Holder(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = os.path.realpath(self.tmp.name)
        self.state = os.path.join(root, "state")
        self.clone = os.path.join(root, "clone")
        origin = os.path.join(root, "origin.git")
        os.makedirs(self.state)
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", origin], check=True)
        subprocess.run(["git", "clone", "-q", origin, self.clone], check=True, capture_output=True)
        git(self.clone, "config", "user.email", "t@example.com")
        git(self.clone, "config", "user.name", "T")
        git(self.clone, "commit", "-q", "--allow-empty", "-m", "first")
        git(self.clone, "push", "-q", "origin", "HEAD:main")
        git(self.clone, "branch", BRANCH)
        git(self.clone, "push", "-q", "origin", BRANCH)
        git(self.clone, "fetch", "-q")
        self.config = {"state_dir": self.state}
        self.session = os.path.join(self.state, "checkouts", ".dev", "repo-ABC-1")
        self.hands = devhands.Hands()
        patches = (mock.patch.object(devhands.Hands, "clone", return_value=self.clone),
                   mock.patch.object(devhands, "auth", return_value={}),
                   mock.patch("background.trust"))
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)

    def hold_in_session(self):
        git(self.clone, "worktree", "add", "-q", self.session, BRANCH)

    def start(self):
        return self.hands.worktree(self.config, {"name": "repo"}, 120, BRANCH)

    def log(self):
        with open(os.path.join(self.state, "actions.log")) as lines:
            return lines.read()

    def test_a_clean_worktree_of_a_session_is_stepped_off_the_branch_and_the_fix_session_gets_it(self):
        self.hold_in_session()
        where = self.start()
        self.assertEqual(git(where, "rev-parse", "--abbrev-ref", "HEAD"), BRANCH)
        self.assertEqual(git(self.session, "rev-parse", "--abbrev-ref", "HEAD"), "HEAD", "detached, not removed")
        self.assertIn(f"stepped {self.session} off {BRANCH} so #120's fix session can take it", self.log())

    def test_a_dirty_worktree_of_a_session_is_left_as_it_is_and_the_refusal_says_whose_it_is(self):
        self.hold_in_session()
        open(os.path.join(self.session, "work.txt"), "w").close()
        with self.assertRaises(devhands.Refused) as why:
            self.start()
        self.assertEqual(git(self.session, "rev-parse", "--abbrev-ref", "HEAD"), BRANCH)
        self.assertTrue(os.path.exists(os.path.join(self.session, "work.txt")))
        self.assertIn(f"the session's worktree at {self.session}, with uncommitted changes", str(why.exception))
        self.assertIn("must step off it", str(why.exception))

    def test_your_own_checkout_is_never_touched_and_the_refusal_says_it_is_yours(self):
        git(self.clone, "checkout", "-q", BRANCH)
        with self.assertRaises(devhands.Refused) as why:
            self.start()
        self.assertEqual(git(self.clone, "rev-parse", "--abbrev-ref", "HEAD"), BRANCH)
        self.assertIn("checked out in your checkout", str(why.exception))

    def test_a_branch_nobody_holds_needs_no_stepping_off(self):
        where = self.start()
        self.assertEqual(git(where, "rev-parse", "--abbrev-ref", "HEAD"), BRANCH)
        self.assertFalse(os.path.exists(os.path.join(self.state, "actions.log")))


if __name__ == "__main__":
    unittest.main()
