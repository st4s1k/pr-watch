"""bin/rebase/rangediff.py against real git in a temp folder: a rebase's range-diff and the commits it skips."""
import os
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import git  # noqa: E402
from rebase import rangediff  # noqa: E402

ENV = {**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@x", "GIT_COMMITTER_NAME": "t",
       "GIT_COMMITTER_EMAIL": "t@x", "GIT_CONFIG_GLOBAL": "/dev/null"}


class BaseMerged(unittest.TestCase):
    """A PR stacked on another PR's commit; that one merges into main (squashed: a new sha, the same patch)."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def git(self, *args):
        return subprocess.run(["git", *args], cwd=self.dir.name, env=ENV, check=True, capture_output=True,
                              text=True).stdout.strip()

    def commit(self, name, text=None):
        with open(os.path.join(self.dir.name, name), "w") as out:
            out.write(text or name)
        self.git("add", "-A")
        self.git("commit", "-q", "-m", name)
        return self.git("rev-parse", "HEAD")

    def stacked(self):
        """(old_base, old_head, new_base, new_head): main = A; stack = A, B, P; B squashed into main; P rebased."""
        self.git("init", "-q", "-b", "main")
        a = self.commit("a")
        self.git("checkout", "-q", "-b", "stack")
        self.commit("b")
        old = self.commit("p")
        self.git("checkout", "-q", "main")
        self.git("-c", "user.name=squash", "cherry-pick", "stack~1")     # another committer: another sha
        new_base = self.git("rev-parse", "HEAD")
        self.git("checkout", "-q", "-b", "new", "stack")
        self.git("rebase", "-q", "--onto", new_base, "stack~1")
        return a, old, new_base, self.git("rev-parse", "HEAD")

    def test_a_commit_of_the_old_base_now_in_main_is_not_a_change(self):
        old_base, old, new_base, new = self.stacked()
        same, files = rangediff.compare(git.run, self.dir.name, old_base, old, new_base, new)
        self.assertTrue(same)
        self.assertEqual(files, [])

    def test_a_commit_of_the_pr_itself_dropped_is_a_change(self):
        old_base, old, new_base, _ = self.stacked()
        same, _ = rangediff.compare(git.run, self.dir.name, old_base, old, new_base, new_base)
        self.assertFalse(same)


if __name__ == "__main__":
    unittest.main()
