"""The exact rebase Solve hands (bin/solverebase.py): "git rebase --onto <main's sha> <the sha the PR's own commits sit
on>", read in pr-watch's clone after main is fetched there, so handgrants lends it to the fix session. A real git repo
stands for the clone; only the fetch is swapped."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import handgrants  # noqa: E402
import solverebase  # noqa: E402


class Command(unittest.TestCase):
    def setUp(self):
        self.where = tempfile.mkdtemp(prefix="solverebase-")
        self.addCleanup(shutil.rmtree, self.where, True)
        self.state = tempfile.mkdtemp(prefix="solverebase-state-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"repos": [{"name": "api", "repo": "o/api", "host": "h"}], "state_dir": self.state}

    def git(self, *args):
        env = dict(os.environ, GIT_AUTHOR_NAME="a", GIT_AUTHOR_EMAIL="a@a", GIT_COMMITTER_NAME="a",
                   GIT_COMMITTER_EMAIL="a@a")
        return subprocess.run(["git", "-C", self.where, *args], check=True, capture_output=True, text=True,
                              env=env).stdout.strip()

    def history(self):
        """#107's commit under #108's one, #107 merged as a squash: main moved on."""
        self.git("init", "-q", "-b", "main")
        self.git("commit", "-q", "--allow-empty", "-m", "start")
        self.git("commit", "-q", "--allow-empty", "-m", "107")
        old = self.git("rev-parse", "HEAD")
        self.git("commit", "-q", "--allow-empty", "-m", "108")
        head = self.git("rev-parse", "--short", "HEAD")
        self.git("checkout", "-q", "-B", "side", "HEAD~2")
        self.git("commit", "-q", "--allow-empty", "-m", "squash of 107")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        return old, head, self.git("rev-parse", "HEAD")

    def command(self, pr, where=None, merged=()):
        """merged: the heads of the merged PRs of yours that GitHub lists."""
        listed = [{"number": 100 + n, "headRefOid": sha} for n, sha in enumerate(merged)]
        with mock.patch.object(solverebase.rebase, "clone_holding", return_value=self.where if where is None else where), \
                mock.patch.object(solverebase.prwatch.HOST.github, "gh", return_value=listed):
            return solverebase.command(self.config, "api", pr, "main")

    def stack(self):
        """#107 (a), #108 (b) and #109's own commit (c) in a row, #107 and #108 squash-merged into main since."""
        self.git("init", "-q", "-b", "main")
        self.git("commit", "-q", "--allow-empty", "-m", "start")
        shas = []
        for name in ("107", "108", "109"):
            self.git("commit", "-q", "--allow-empty", "-m", name)
            shas.append(self.git("rev-parse", "HEAD"))
        self.git("checkout", "-q", "-B", "side", "HEAD~3")
        self.git("commit", "-q", "--allow-empty", "-m", "squash of 107 and 108")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        return shas + [self.git("rev-parse", "HEAD")]

    def test_names_main_and_the_commit_under_the_prs_own(self):
        old, head, main = self.history()
        said = self.command({"number": 108, "head": head, "commits": 1})
        self.assertEqual(said, f"git rebase --onto {main} {old}")
        self.assertIn(["git", "rebase", "--onto", main, old], handgrants.wanted(said))   # lent, with --continue/--abort

    def test_a_stack_starts_from_the_merged_base_prs_old_head(self):
        a, b, c, main = self.stack()
        said = self.command({"number": 109, "head": c, "commits": 3}, merged=[a, b])
        self.assertEqual(said, f"git rebase --onto {main} {b}")

    def test_a_merged_pr_the_head_does_not_sit_on_is_no_clue(self):
        a, b, c, main = self.stack()
        said = self.command({"number": 109, "head": c, "commits": 3}, merged=["f" * 40])
        self.assertEqual(said, f"git rebase --onto {main} {self.git('rev-parse', c + '~3')}")

    def test_nothing_when_the_clone_lacks_the_head(self):
        self.history()
        self.assertEqual(self.command({"number": 108, "head": "deadbeef", "commits": 1}), "")
        self.assertEqual(self.command({"number": 108, "head": "deadbeef", "commits": 1}, where=""), "")

    def test_a_second_hand_is_built_from_the_branch_after_the_first_hand(self):
        """h1 rebased the PR's commit onto main's first head in the fix session's worktree, unpushed; main moved again."""
        self.git("init", "-q", "-b", "main")
        self.git("commit", "-q", "--allow-empty", "-m", "start")
        self.git("commit", "-q", "--allow-empty", "-m", "pr")
        head = self.git("rev-parse", "HEAD")                       # GitHub's head: sits on "start"
        self.git("checkout", "-q", "-B", "side", "HEAD~1")
        self.git("commit", "-q", "--allow-empty", "-m", "main 1")
        first = self.git("rev-parse", "HEAD")
        place = os.path.join(self.state, "checkouts", ".dev", "api-111")
        self.git("worktree", "add", "-q", "-b", "fix", place, head)
        self.git("-C", place, "rebase", "-q", "--onto", first, "HEAD~1")
        self.git("checkout", "-q", "-B", "side", first)
        self.git("commit", "-q", "--allow-empty", "-m", "main 2")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        main = self.git("rev-parse", "HEAD")
        said = self.command({"number": 111, "head": head, "commits": 1})
        self.assertEqual(said, f"git rebase --onto {main} {first}")
