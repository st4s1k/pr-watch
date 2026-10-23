"""The conflict check on the test kit (bin/rebase/conflicts.py): each open PR trial-merged into main in pr-watch's own
clone, in code; its first look at a repo only notes what conflicts, a conflict after that is its pass's decision
(Pass: conflictpass.py's Decided), and one gone takes its pass off the queue. And the pass's last step
(conflictsteps.py): one comment through the host's GitHub, the earlier one deleted; your own PR's kept for its card.
git in folders of the test's own, the kit's fake GitHub: no install, no gh, no Claude. Seconds. The whole pass, with
the fake claude: tests/test_conflicts.py."""
import contextlib
import io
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
from rebase import api, conflictrecord, conflicts, conflictsteps  # noqa: E402

ALONE = {"GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_NOSYSTEM": "1",   # git without this Mac's own settings
         "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}
LINK = "https://github.com/acme/api/pull/230#issuecomment-6"
SUGGESTED = "## a.py\nPR: x\nmain: y\nSuggested resolution:\n```\nboth\n```"


def git(where, *args):
    return subprocess.run(["git", "-C", where, *args], check=True, capture_output=True, text=True).stdout.strip()


class Told:
    """The conflict pass's decision (conflictpass.py: Decided), stood in for: what it was asked to decide and to take
    off the queue."""

    def __init__(self, wanted=True):
        self.on, self.decided, self.dropped = wanted, [], []

    def wanted(self, pr):
        return self.on

    def decide(self, pr, conflict):
        self.decided.append((pr["number"], pr["lines"], conflict))
        return "conflict pass"

    def drop(self, pr):
        self.dropped.append(pr["number"])


class Look(unittest.TestCase):
    """api #230 by mia changes line two of app.txt on "feat"; main moves under it."""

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
        with open(os.path.join(self.work, "app.txt"), "w") as out:
            out.write("one\ntwo\nthree\n")
        git(self.work, "add", "-A")
        git(self.work, "commit", "-q", "-m", "base")
        git(self.work, "push", "-q", "origin", "main")
        git(self.work, "checkout", "-q", "-b", "feat")
        self.head = self.commit("one\ntwo-pr\nthree\n", "Change two", "feat")
        git(self.work, "checkout", "-q", "main")
        self.kit = Kit(config={"repos": [API]}, answers={("api", "repos/acme/api"): "main"}).plug(api)
        self.addCleanup(self.kit.close)
        self.config = self.kit.config()
        git(self.folder, "clone", "-q", self.remote, os.path.join(self.kit.state_dir, "checkouts", "api"))
        self.events = []

    def commit(self, text, message, branch):
        with open(os.path.join(self.work, "app.txt"), "w") as out:
            out.write(text)
        git(self.work, "commit", "-q", "-a", "-m", message)
        git(self.work, "push", "-q", "origin", branch)
        return git(self.work, "rev-parse", "HEAD")

    def main(self, text, message):
        return self.commit(text, message, "main")

    def look(self, told):
        prs = [{"number": 230, "head": self.head, "base": "main", "lines": 2, "author": "mia", "mine": False,
                "draft": False}]
        return conflicts.look(self.kit, self.config, API, prs, True, told, log=self.events.append)

    def test_a_first_look_notes_then_a_conflict_is_decided_by_its_pass_and_one_gone_leaves_the_queue(self):
        told = Told()
        main = self.main("one\ntwo-main\nthree\n", "Two on main (#12)")
        self.assertEqual((self.look(told), told.decided), ([], []), "the first look at a repo only notes")
        card = api.conflict_card(self.kit, self.config, "api", 230, self.head)
        self.assertEqual((card["files"], card["after"], card["main"], card["suggestions"]), (["app.txt"], ["#12"],
                                                                                           main[:7], None))
        again = self.main("one\ntwo-main-again\nthree\n", "Two again (#13)")
        self.assertEqual(self.look(told),
                         ["api PR 230: conflicts with main after #12, #13 merged: app.txt: conflict pass"])
        self.assertEqual(told.decided, [(230, 2, {"head": self.head, "main": again, "files": ["app.txt"],
                                                  "after": ["#12", "#13"]})], "its size: the conflicting files' diff")
        self.assertEqual(self.events, ["api PR 230 (2 lines): conflicts with main after #12, #13 merged: app.txt · "
                                       "review: conflict pass"])
        self.assertEqual((self.look(told), len(told.decided)), ([], 1), "nothing moved: nothing new, no fetch")
        self.main("one\ntwo-pr\nthree\n", "The PR's two on main")
        self.assertEqual(self.look(told), [], "no comment of its own to delete: nothing to say")
        self.assertEqual((told.dropped, conflictrecord.of(self.kit, self.config, "api", 230)["files"]), ([230], []),
                         "the conflict is gone: its pass leaves the queue")
        self.assertIsNone(api.conflict_card(self.kit, self.config, "api", 230, self.head))

    def test_off_for_every_pr_and_nothing_said_before_reads_nothing(self):
        self.main("one\ntwo-main\nthree\n", "Two on main")
        self.assertEqual(self.look(Told(wanted=False)), [])
        self.assertEqual(self.kit.github.calls, [], "no default branch asked, no clone, no fetch")


class End(unittest.TestCase):
    """conflict-end on team PR api #230 whose earlier suggestion comment 5 is there."""

    def end(self, delete, private=False):
        kit = Kit(config={"repos": [API]}, answers={
            ("api", "repos/acme/api/issues/230/comments?per_page=100"): [
                {"id": 5, "body": conflictrecord.MARKER + "\nearlier", "user": {"login": "lena"}},
                {"id": 4, "body": conflictrecord.MARKER + "\nnot yours", "user": {"login": "mia"}}],
            ("api", "-X", "POST"): {"id": 6, "html_url": LINK}, ("api", "-X", "DELETE"): delete})
        self.addCleanup(kit.close)
        own = os.path.join(kit.folder, "own")
        os.makedirs(own)
        with open(os.path.join(own, conflictsteps.FILE_NAME), "w") as out:
            out.write(SUGGESTED)
        conflictrecord.update(kit, kit.config(), "api", 230, files=["a.py"], head="h1", main="m1")
        with mock.patch.object(github, "login_problem", return_value=None):
            return kit, conflictsteps.end(kit, kit.config(), API, 230, own, private)

    def test_the_answer_names_the_comments_link_and_a_delete_only_when_it_worked(self):
        posted = f"suggestions posted as one PR comment: {LINK}, the whole file"
        kit, said = self.end({})
        self.assertEqual(said, (0, posted + ", the earlier one deleted"))
        deleted = [words[3] for _, words, _ in kit.github.calls if words[:3] == ("api", "-X", "DELETE")]
        self.assertEqual(deleted, ["repos/acme/api/issues/comments/5"], "yours only")
        self.assertEqual(kit.lines, ["api PR 230: conflict suggestions posted (replacing the earlier comment)"])
        self.assertEqual(conflictrecord.of(kit, kit.config(), "api", 230)["comment"]["id"], 6)
        kit, said = self.end(RuntimeError("HTTP 404: Not Found"))
        self.assertEqual(said, (0, posted), "a delete that failed is not said")
        self.assertIn("api PR 230: older suggestion comment not deleted: HTTP 404: Not Found", kit.lines)

    def test_your_own_prs_are_kept_for_its_card_and_nothing_goes_to_github(self):
        kit, said = self.end({}, private=True)
        self.assertEqual(said, (0, "suggestions kept on the My PRs card, the whole file; nothing went to GitHub"))
        self.assertEqual(kit.github.calls, [])
        self.assertEqual(api.conflict_card(kit, kit.config(), "api", 230, "h1")["suggestions"], SUGGESTED)

    def test_conflict_start_stops_a_pass_when_nothing_conflicts_now(self):
        kit = Kit(config={"repos": [API]})
        self.addCleanup(kit.close)
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            self.assertEqual(conflictsteps.start_info(kit, kit.config(), API, 230, kit.folder), 3)
        self.assertIn("stop with conflict-end --none", printed.getvalue())


if __name__ == "__main__":
    unittest.main()
