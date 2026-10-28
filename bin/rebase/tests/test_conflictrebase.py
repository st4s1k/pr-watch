"""The conflict session's rebase (bin/rebase/conflictrebase.py): a PR of yours that conflicts with main is rebased in a
worktree of pr-watch's own clone and left stopped at the conflict; once the session staged its resolution, PR Watch
continues the rebase and pushes with a lease. A resolution seen once is replayed by git rerere. On the Auto-rebase
test kit (test_auto.py): git in the test's own folders, a local bare remote, the kit's fake GitHub."""
import os
import sys
import unittest

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rebase import api  # noqa: E402
from test_auto import API, Base, git  # noqa: E402


class Conflict(Base):

    def feature(self):
        return {"app.txt": "one\ntwo-pr\nthree\n"}

    def setUp(self):
        super().setUp()
        self.main = self.commit({"app.txt": "one\ntwo-main\nthree\n"}, "Main's two")
        self.clone()

    def start(self):
        return api.conflict_start(self.kit, self.config, API, self.mine()[0], "main", lambda *args: "carried")

    def solved(self):
        return api.conflict_solved(self.kit, self.config, API, self.mine()[0], "main", lambda *args: "carried")

    def worktree(self):
        return os.path.join(self.kit.state_dir, "checkouts", ".conflict", "api-199")

    def resolve(self, text="one\ntwo-both\nthree\n"):
        with open(os.path.join(self.worktree(), "app.txt"), "w") as out:
            out.write(text)
        git(self.worktree(), "add", "app.txt")

    def test_a_conflict_stops_with_its_files_and_pushes_nothing(self):
        files, result = self.start()
        self.assertEqual((files, result), (["app.txt"], None))
        self.assertEqual(self.remote_head(), self.head, "nothing pushed")
        self.assertTrue(os.path.isdir(self.worktree()), "the worktree stays for the session")
        self.assertIn("<<<<<<<", open(os.path.join(self.worktree(), "app.txt")).read())

    def test_conflicts_solved_continues_and_pushes_with_a_lease(self):
        self.start()
        self.resolve()
        files, result = self.solved()
        self.assertEqual((files, result["state"]), ([], "rebased"))
        self.assertEqual(git(self.remote, "rev-parse", "feature^"), self.main, "on main now")
        self.assertEqual(self.remote_head(), result["newHead"])
        self.assertEqual(git(self.remote, "show", "feature:app.txt"), "one\ntwo-both\nthree")
        api.conflict_drop(self.config, "api", 199)
        self.assertFalse(os.path.isdir(self.worktree()))

    def test_a_branch_pushed_meanwhile_is_never_overwritten(self):
        self.start()
        self.resolve()
        git(self.work, "checkout", "-q", "feature")
        other = self.commit({"other.txt": "x\n"}, "Pushed meanwhile")
        files, result = self.solved()
        self.assertEqual((result["state"], result["why"]), ("skipped", "lease"))
        self.assertEqual(self.remote_head(), other)

    def test_an_edit_of_another_file_the_session_did_not_stage_is_kept_not_aborted(self):
        self.commit({"side.txt": "s\n"}, "Side file on main")
        self.start()
        self.resolve()
        with open(os.path.join(self.worktree(), "side.txt"), "w") as out:
            out.write("fixed\n")
        files, result = self.solved()
        self.assertEqual((files, result["state"]), ([], "rebased"))
        self.assertEqual(git(self.remote, "show", "feature:side.txt"), "fixed")

    def test_the_rebase_is_pushed_on_the_main_it_started_on_even_if_main_moved(self):
        self.start()
        self.resolve()
        self.commit({"later.txt": "y\n"}, "Main moved meanwhile (#13)")
        files, result = self.solved()
        self.assertEqual(result["main"], self.main)
        self.assertEqual(git(self.remote, "rev-parse", "feature^"), self.main)

    def test_someone_elses_commit_on_the_branch_is_never_rebased(self):
        self.kit.github.answers[("api", "repos/acme/api/pulls/199/commits?per_page=100")] = [
            {"author": {"login": "mia"}, "commit": {"author": {"email": "m@x"}}}]
        files, result = self.start()
        self.assertEqual((files, result["why"]), ([], "foreign"))
        self.assertFalse(os.path.isdir(self.worktree()))

    def test_a_resolution_seen_once_is_replayed_without_a_session(self):
        self.start()
        self.resolve()
        self.solved()
        api.conflict_drop(self.config, "api", 199)
        git(self.remote, "update-ref", "refs/heads/feature", self.head)       # the branch as it was
        files, result = self.start()
        self.assertEqual(files, [])
        self.assertEqual(result["state"], "rebased", "rerere replayed it")
        self.assertEqual(git(self.remote, "show", "feature:app.txt"), "one\ntwo-both\nthree")

    def test_a_second_commit_that_conflicts_stops_again(self):
        git(self.work, "checkout", "-q", "feature")
        self.head = self.commit({"app.txt": "one\ntwo-pr\nthree-pr\n"}, "my second change")
        git(self.work, "checkout", "-q", "main")
        self.commit({"app.txt": "one\ntwo-main\nthree-main\n"}, "Main's three")
        files, result = self.start()
        self.assertEqual(files, ["app.txt"])
        self.resolve("one\ntwo-both\nthree-main\n")
        files, result = self.solved()
        self.assertEqual((files, result), (["app.txt"], None), "the next commit conflicts too")


if __name__ == "__main__":
    unittest.main()
