"""A ticket's checkout (bin/ticketcheckouts.py): goes once all its PRs are merged or closed, nothing runs in it and
nothing in it is uncommitted, its branch kept; else it stays. Real worktrees of a local clone, fake GitHub and session
list."""
import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import ticketcheckouts  # noqa: E402

REPO = {"name": "storage", "repo": "acme/storage", "host": "github.com"}
CARDS = [{"name": "storage", "mine": [], "prs": []}]


def run(*args):
    subprocess.run(["git", *args], check=True, capture_output=True,
                   env=dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t",
                            GIT_COMMITTER_EMAIL="t@t"))


class TicketCheckouts(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.config = {"state_dir": self.tmp.name, "repos": [REPO]}
        clone = os.path.join(self.tmp.name, "checkouts", "storage")
        os.makedirs(clone)
        run("-C", clone, "init", "-q", "-b", "main")
        run("-C", clone, "commit", "-q", "--allow-empty", "-m", "first")
        self.where = os.path.join(self.tmp.name, "checkouts", ".dev", "storage-API-8033")
        run("-C", clone, "worktree", "add", "-q", "-b", "api-8033-gifts", self.where)
        self.clone = clone
        ticketcheckouts.told.clear()

    def drop(self, prs, sessions=(), cards=CARDS):
        ask = mock.Mock(return_value=prs)
        with mock.patch.object(ticketcheckouts.health, "sessions", return_value=list(sessions)):
            return ticketcheckouts.drop_done(self.config, cards, ask)

    def branches(self):
        return subprocess.run(["git", "-C", self.clone, "branch"], capture_output=True, text=True).stdout

    def test_a_ticket_with_all_prs_merged_and_no_session_loses_its_folder_and_keeps_its_branch(self):
        said = self.drop([{"number": 201, "state": "MERGED", "headRefName": "api-8033-gifts"}])
        self.assertFalse(os.path.exists(self.where))
        self.assertIn("api-8033-gifts", self.branches())
        self.assertEqual(1, len(said))
        self.assertIn("storage-API-8033", said[0])

    def test_an_open_pr_keeps_the_folder(self):
        self.drop([{"number": 201, "state": "MERGED", "headRefName": "api-8033-a"},
                   {"number": 202, "state": "OPEN", "headRefName": "api-8033-b"}])
        self.assertTrue(os.path.isdir(self.where))

    def test_an_open_card_keeps_the_folder_without_asking_github(self):
        cards = [{"name": "storage", "mine": [{"number": 7, "branch": "api-8033-gifts", "title": "x"}], "prs": []}]
        ask = mock.Mock()
        with mock.patch.object(ticketcheckouts.health, "sessions", return_value=[]):
            ticketcheckouts.drop_done(self.config, cards, ask)
        self.assertTrue(os.path.isdir(self.where))
        ask.assert_not_called()

    def test_a_ticket_with_no_pr_yet_keeps_the_folder(self):
        self.assertEqual([], self.drop([]))
        self.assertTrue(os.path.isdir(self.where))

    def test_a_live_session_keeps_the_folder_and_says_so_once(self):
        merged = [{"number": 201, "state": "MERGED", "headRefName": "api-8033-gifts"}]
        session = {"cwd": os.path.join(self.where, "src")}
        self.assertEqual(1, len(self.drop(merged, [session])))
        self.assertEqual([], self.drop(merged, [session]))
        self.assertTrue(os.path.isdir(self.where))

    def test_uncommitted_work_keeps_the_folder_and_says_so_once(self):
        with open(os.path.join(self.where, "wip.txt"), "w") as out:
            out.write("x")
        merged = [{"number": 201, "state": "CLOSED", "headRefName": "api-8033-gifts"}]
        self.assertEqual(1, len(self.drop(merged)))
        self.assertEqual([], self.drop(merged))
        self.assertTrue(os.path.isdir(self.where))

    def test_a_prs_own_folder_is_not_a_ticket_checkout(self):
        self.assertEqual((None, None), ticketcheckouts.ticket_of(self.config, "storage-201"))


if __name__ == "__main__":
    unittest.main()
