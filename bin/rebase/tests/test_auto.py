"""Auto-rebase on the test kit (bin/rebase/auto.py, steps.py): a PR of yours behind main is rebased in pr-watch's own
clone and pushed with lease to a local bare remote; its comment goes through the host's GitHub, its skip to the
host's errors point, its line to the host's log; what becomes of its private review is the top's, given as review()
(bin/myprs/selfcarry.py's review_after_rebase()). Rebase now's dialog asks the top's sessions() which PRs a review runs
on. git in folders of the test's own, the kit's fake GitHub: no install, no gh, no Chrome. Seconds."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import github  # noqa: E402
from kit import Kit  # noqa: E402
from rebase import api  # noqa: E402

ALONE = {"GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",   # git without this Mac's own settings
         "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}


def git(where, *args):
    return subprocess.run(["git", "-C", where, *args], check=True, capture_output=True, text=True).stdout.strip()


class Base(unittest.TestCase):
    """acme/api in a local bare remote: main, and your PR #199 on "feature"; pr-watch's clone of it in the kit's state
    folder (made by gh the first time: here, by the test)."""

    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder, True)
        patched = mock.patch.dict(os.environ, ALONE)
        patched.start()
        self.addCleanup(patched.stop)
        self.remote, self.work = os.path.join(self.folder, "api.git"), os.path.join(self.folder, "work")
        git(self.folder, "init", "-q", "--bare", "-b", "main", self.remote)
        git(self.folder, "init", "-q", "-b", "main", self.work)
        git(self.work, "remote", "add", "origin", self.remote)
        self.commit({"app.txt": "one\ntwo\nthree\n"}, "base")
        git(self.work, "checkout", "-q", "-b", "feature")
        self.head = self.commit(self.feature(), "my change")
        git(self.work, "checkout", "-q", "main")
        self.kit = Kit(config={"repos": [API]}, answers={
            ("api", "repos/acme/api"): "main",                                     # its default branch
            ("api", "repos/acme/api/pulls/199/commits?per_page=100"): [],           # nobody else's commits
            ("api", "-X", "POST"): {"id": 1}}).plug(api)                           # the PR comment
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()

    def feature(self):
        return {"feature.txt": "my change\n"}

    def commit(self, files, message, branch=None):
        for path, text in files.items():
            with open(os.path.join(self.work, path), "w") as out:
                out.write(text)
        git(self.work, "add", "-A")
        git(self.work, "commit", "-q", "-m", message)
        git(self.work, "push", "-q", "origin", branch or git(self.work, "rev-parse", "--abbrev-ref", "HEAD"))
        return git(self.work, "rev-parse", "HEAD")

    def clone(self):
        git(self.folder, "clone", "-q", self.remote, os.path.join(self.kit.state_dir, "checkouts", "api"))

    def mine(self):
        return [{"number": 199, "head": self.head, "base": "main", "branch": "feature", "cross": False}]

    def remote_head(self):
        return git(self.remote, "rev-parse", "feature")


class Rebased(Base):

    def test_a_pr_behind_main_is_rebased_pushed_commented_and_its_review_told(self):
        main = self.commit({"app.txt": "zero\none\ntwo\nthree\n"}, "Add zero (#12)")
        self.clone()
        told = []

        def review(config, repo, number, result, moved):
            told.append((number, result["head"], result["newHead"], result["patches"], moved("app.txt", 2)))
            return "carried"
        said = api.run_repo(self.kit, self.config, API, self.mine(), review)
        new = self.remote_head()
        self.assertEqual(git(self.remote, "rev-parse", "feature^"), main, "on main now")
        self.assertEqual(told, [(199, self.head, new, True, 3)], "the review told, a line moved by main's change")
        self.assertEqual(said, [f"api PR 199: rebased on main {main[:7]}, patches unchanged, no check, pushed "
                                f"{self.head[:7]} -> {new[:7]}"])
        self.assertEqual(self.kit.lines, said, "its actions.log line, through the host")
        posted = [words for _, words, _ in self.kit.github.calls if words[:3] == ("api", "-X", "POST")]
        self.assertEqual([words[3] for words in posted], ["repos/acme/api/issues/199/comments"])
        self.assertEqual(posted[0][5], f"body=Rebased on main {main[:7]} after #12 merged: new head {new[:7]} (was "
                                       f"{self.head[:7]}).\nThe changes are the same; only the base moved.")
        kept = api.results(self.kit, self.config, "api")[199]
        self.assertEqual((kept["state"], kept["review"], kept["pushes"]), ("rebased", "carried",
                                                                         [[self.head, new, "main"]]))
        self.assertEqual(self.kit.reported, [], "nothing went wrong")
        self.assertEqual(api.run_repo(self.kit, self.config, API, [dict(self.mine()[0], head=new)], review), [],
                         "on main already: nothing")
        self.assertEqual(len(told), 1)

    def test_a_review_that_fails_leaves_the_push_and_says_so(self):
        self.commit({"other.txt": "x\n"}, "Other")
        self.clone()

        def review(config, repo, number, result, moved):
            raise RuntimeError("its record does not read")
        api.run_repo(self.kit, self.config, API, self.mine(), review)
        kept = api.results(self.kit, self.config, "api")[199]
        self.assertEqual((kept["state"], kept["detail"]), ("rebased", "the private review was not carried over: "
                                                                      "its record does not read"))
        self.assertNotEqual(self.remote_head(), self.head, "pushed")

    def test_its_clone_made_before_never_tidies_itself(self):
        """git's own tidy-up goes off in pr-watch's clone at its next use (core/git.py's auto_gc_off()): no fetch starts it
        under a pass's history search (errors record d3d93ad04ec8)."""
        self.commit({"other.txt": "x\n"}, "Other")
        self.clone()
        api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: None)
        clone = os.path.join(self.kit.state_dir, "checkouts", "api")
        self.assertEqual((git(clone, "config", "gc.auto"), git(clone, "config", "maintenance.auto")), ("0", "false"))

    def test_a_pr_whose_review_runs_waits_for_a_later_check(self):
        self.commit({"other.txt": "x\n"}, "Other")
        self.clone()
        self.assertEqual(api.busy({"api#199": {"phase": "reviewing"}, "api#7": {"phase": "open"},
                                   "web#8": {"phase": "reviewing"}}, "api"), {199})
        api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: None, busy={199})
        self.assertEqual((self.remote_head(), api.results(self.kit, self.config, "api")), (self.head, {}))

    def test_a_push_fires_the_hosts_rebase_done_with_its_result(self):
        """The top tells the PR's ticket's session (bin/rebasetell.py)."""
        main = self.commit({"other.txt": "x\n"}, "Other")
        self.clone()
        done = []
        self.kit.on("rebase.done", lambda *args: done.append(args))
        api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: None)
        [(config, repo, number, result)] = done
        self.assertEqual((config, repo, number), (self.config, API, 199))
        self.assertEqual((result["state"], result["main"], result["head"], result["newHead"], result["patches"]),
                         ("rebased", main, self.head, self.remote_head(), True))

    def test_a_base_set_alone_fires_the_hosts_rebase_done(self):
        """A PR on main already whose base PR merged gets only its base (basemerged.py): the top hears that too."""
        from rebase import basemerged
        self.clone()
        self.kit.github.answers[("pr", "edit")] = ""
        done = []
        self.kit.on("rebase.done", lambda *args: done.append(args))
        line = basemerged.move(self.kit, self.config, API, os.path.join(self.kit.state_dir, "checkouts", "api"),
                               dict(self.mine()[0], base="feature/below"), {"number": 196, "head": self.head}, "main",
                               git(self.remote, "rev-parse", "main"), lambda *args: None)
        self.assertEqual(line, "api PR 199: base set to main after #196 merged, on it already")
        [(_, _, number, result)] = done
        self.assertEqual((number, result["state"], result["base"], result["parent"]),
                         (199, "current", "main", {"kind": "merged", "number": 196}))


class Skipped(Base):

    def feature(self):
        return {"app.txt": "one\ntwo-pr\nthree\n"}

    def test_a_conflict_is_skipped_reported_to_the_host_and_tried_once_per_pair(self):
        self.commit({"app.txt": "one\ntwo-main\nthree\n"}, "Main's two")
        self.clone()
        told = []
        api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: told.append(args))
        self.assertEqual((self.remote_head(), told), (self.head, []), "nothing pushed, no review told")
        [(kind, args, fields)] = self.kit.reported
        self.assertEqual((kind, args), ("report", ("auto-rebase", "warning",
                                                   "api #199: not rebased: conflicts with main in app.txt")))
        self.assertEqual((fields["link"], fields["repo"]), ("https://github.com/acme/api/pull/199", "api"))
        self.assertEqual(api.results(self.kit, self.config, "api")[199]["files"], ["app.txt"])
        api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: told.append(args))
        self.assertEqual(len(self.kit.reported), 1, "the same pair: not tried again")

    def test_a_skip_fires_the_hosts_rebase_done_once_per_pair(self):
        self.commit({"app.txt": "one\ntwo-main\nthree\n"}, "Main's two")
        self.clone()
        done = []
        self.kit.on("rebase.done", lambda *args: done.append(args))
        for _ in range(2):
            api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: None)
        [(_, _, number, result)] = done
        self.assertEqual((number, result["state"], result["why"], result["text"]),
                         (199, "skipped", "conflicts", "not rebased: conflicts with main in app.txt"))


class HeldByItsFixSession(Base):
    """The PR's fix session (bin/devhands.py's worktree) holds a commit GitHub lacks."""

    def feature(self):
        return {"app.txt": "one\ntwo-pr\nthree\n"}

    def worktree(self, base, text):
        """A fix session's worktree of #199 on `base` with one unpushed commit that settles the conflict."""
        self.clone()
        clone = os.path.join(self.kit.state_dir, "checkouts", "api")
        place = os.path.join(self.kit.state_dir, "checkouts", ".dev", "api-199")
        git(clone, "fetch", "-q", "origin")
        git(clone, "worktree", "add", "-q", "--detach", place, base)
        with open(os.path.join(place, "app.txt"), "w") as out:
            out.write(text)
        git(place, "commit", "-q", "-am", "my change")

    def test_a_pr_whose_move_waits_unpushed_in_its_worktree_is_not_rebased_handed_or_told(self):
        main = self.commit({"app.txt": "one\ntwo-main\nthree\n"}, "Main's two")
        self.worktree(main, "one\ntwo-main\ntwo-pr\nthree\n")
        done = []
        self.kit.on("rebase.done", lambda *args: done.append(args))
        said = api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: None)
        kept = api.results(self.kit, self.config, "api")[199]
        self.assertEqual((said, done, self.kit.reported, self.remote_head()), ([], [], [], self.head))
        self.assertEqual((kept["state"], kept["why"], kept["text"]), ("skipped", "waits", "waits for its push"))

    def test_a_worktree_fix_on_the_old_base_does_not_hold_the_conflict(self):
        self.commit({"app.txt": "one\ntwo-main\nthree\n"}, "Main's two")
        self.worktree(git(self.work, "rev-parse", "main^"), "one\ntwo-pr\nthree\nfour\n")
        api.run_repo(self.kit, self.config, API, self.mine(), lambda *args: None)
        kept = api.results(self.kit, self.config, "api")[199]
        self.assertEqual((kept["state"], kept["why"]), ("skipped", "conflicts"))


class RebaseNow(Base):
    """Rebase now's dialog: what it would do, read from GitHub now; never a PR whose private review runs."""

    def test_it_asks_the_tops_sessions_which_pr_a_review_runs_on(self):
        main = "m" * 40
        self.kit.github.answers.update({
            ("pr", "view"): {"state": "OPEN", "author": {"login": "lena"}, "headRefOid": self.head,
                             "headRefName": "feature", "baseRefName": "main", "isCrossRepository": False,
                             "latestReviews": [{"author": {"login": "mia"}, "state": "APPROVED"}]},
            ("api", "repos/acme/api/branches/main"): {"sha": main},
            ("api", f"repos/acme/api/compare/{main}...{self.head}?per_page=1"): {"behind": 2},
            ("pr", "list"): []})
        request = {"prs": ["api#199"], "ask": True}
        with mock.patch.object(github, "login_problem", return_value=None):
            asked = api.press(self.kit, self.config, request, lambda: {})
            busy = api.press(self.kit, self.config, request, lambda: {"api#199": {"phase": "reviewing"}})
        self.assertEqual(asked["prs"], [{"key": "api#199", "repo": "api", "number": 199, "branch": "feature",
                                         "head": self.head[:7], "base": "main", "main": main[:7], "behind": 2,
                                         "builtOn": None, "approvals": ["mia"], "check": "", "follow": []}])
        self.assertEqual(busy["refused"], ["api #199: its private review runs now: rebase it once that is done"])
        self.assertEqual(api.now_state(self.kit, self.config), {"running": [], "summary": None},
                         "asking starts nothing")


if __name__ == "__main__":
    unittest.main()
