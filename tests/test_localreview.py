"""Review before the push (bin/localreview.py): the review that answers your session reads the fixes in your
checkout, read only, marks them fixed locally, and a push of exactly that change needs no new pass. The maintainer:
"fix locally until the reviewer is satisfied". It reads only the fix your session's reply names (bin/fixplace.py): the
maintainer, 2026-10-12, "the real cause and a real fix". No sandbox: temporary folders, git clones of our own, the clock
given."""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import api as myprs  # noqa: E402
from myprs import ready  # noqa: E402
import background  # noqa: E402
import devhands  # noqa: E402
from myprs import difflines  # noqa: E402
import localreview  # noqa: E402
import mergefacts  # noqa: E402
import mineevent  # noqa: E402
import prwatch  # noqa: E402
import pushready  # noqa: E402
from reviews import api as reviews  # noqa: E402
from myprs.api import selfcarry  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
import reviewstop  # noqa: E402
from reviews import sessionend  # noqa: E402
import settlefinding  # noqa: E402
from settle import api as settle  # noqa: E402
import threadhint  # noqa: E402
import threadreply  # noqa: E402
import threadreview  # noqa: E402
from thread import api as thread  # noqa: E402
from tickets import prkeep  # noqa: E402

T0 = datetime(2026, 10, 4, 9, 30, tzinfo=timezone.utc)
REVIEWED = datetime(2026, 10, 9, 22, 3, tzinfo=timezone.utc)
RETRY = "".join(f"retry line {n}\n" for n in range(1, 51))
DB = "".join(f"db line {n}\n" for n in range(1, 21))
PR = {"title": "Retry the upload", "body": "Bounds the retry."}
FINDINGS = [{"file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "with connect() as db:"}]


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
                           *args], check=True, capture_output=True, text=True).stdout.strip()


class Base(unittest.TestCase):
    handed_at_once = True                                # a reply to the review reaches it as it is said

    def setUp(self):
        say = thread.say

        def say_and_hand_over(state_dir, repo_name, number, sender, to, *rest, **named):
            said = say(state_dir, repo_name, number, sender, to, *rest, **named)
            if self.handed_at_once and to == thread.REVIEW:
                thread.given(state_dir, repo_name, number, thread.REVIEW, len(thread.of(state_dir, repo_name, number)["log"]))
            return said
        handing = mock.patch.object(thread, "say", say_and_hand_over)
        handing.start()
        self.addCleanup(handing.stop)
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        rebased = mock.patch.object(selfcarry, "carried", return_value=False)   # it asks GitHub: tests/test_rebase.py
        rebased.start()
        self.addCleanup(rebased.stop)
        self.clone = os.path.join(self.tmp, "api")
        os.makedirs(os.path.join(self.clone, "src"))
        git(self.tmp, "init", "-q", "-b", "main", self.clone)
        git(self.clone, "remote", "add", "origin", "https://github.com/acme/api.git")
        self.write("src/retry.py", RETRY)
        self.write("src/db.py", DB)
        git(self.clone, "add", ".")
        git(self.clone, "commit", "-q", "-m", "base")
        git(self.clone, "checkout", "-q", "-b", "feature/retry")
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "while True: retry()\n"))
        git(self.clone, "commit", "-q", "-am", "the PR")
        self.head = git(self.clone, "rev-parse", "HEAD")
        self.repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me", "folder": self.clone}
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [self.repo], "session_list": True, "title": "PR Watch"}
        os.makedirs(selfreview.folder(self.config, "api"))
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": self.head, "text": selfreview.text_hash(PR), "branch": "feature/retry",
                            "title": PR["title"]})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": self.head, "summary": "one line", "findings": FINDINGS, "fixed": []})
        code, message = selfreview.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, message)
        self.said = message

    def write(self, path, text):
        with open(os.path.join(self.clone, path), "w") as out:
            out.write(text)

    def record(self):
        return selfreview.read(self.config, "api", 199)

    def finding(self, key):
        return next(item for item in self.record()["findings"] if item["id"] == key)

    def fix_locally(self):
        """The session that fixes: f1 fixed in the retry, two lines added above f2's line in db.py, staged."""
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3\nimport contextlib\nimport db\n"))
        git(self.clone, "add", "src")

    def name_the_fix(self, here=None, text="fixed locally, staged", **where):
        """Your session's reply on f1 that says where its fix is, as the reply command keeps it: the folder it runs in
        (here: your clone unless said), or where's folder= (--folder) or diff= (--diff)."""
        code, said = threadreply.reply(self.config, "api", 199, "f1", text, thread.YOU, here=here or self.clone,
                                       **where)
        self.assertEqual(code, 0, said)

    def state_of_the_folder(self):
        """What a read must leave as it was: the index's bytes, the status, the head."""
        with open(os.path.join(self.clone, ".git", "index"), "rb") as source:
            index = hashlib.sha1(source.read()).hexdigest()
        return index, git(self.clone, "status", "--porcelain"), git(self.clone, "rev-parse", "HEAD")


class ReadsTheLocalWork(Base):
    def test_self_end_names_the_ids_of_the_findings_it_recorded(self):
        ids = ", ".join(item["id"] for item in self.record()["findings"])
        self.assertIn(f"recorded {len(self.record()['findings'])} findings ({ids}) for", self.said)


    def test_fixed_locally_is_read_read_only_in_your_folder_and_then_marked(self):
        ok, said = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "the loop has a bound")
        self.assertFalse(ok, "not before the review read the local work")
        self.assertIn("localreview.py read api 199", said)
        self.fix_locally()
        self.name_the_fix()
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["log"][-1]["folder"],
                         os.path.realpath(self.clone), "the folder the reply ran in, kept with it")
        before = self.state_of_the_folder()
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertEqual(self.state_of_the_folder(), before, "a read writes nothing in your folder, not even the index")
        self.assertIn(f"the local work in {os.path.realpath(self.clone)} (branch feature/retry) against "
                      f"{self.head[:7]}", text)
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertIn("lines changed: src/db.py 4-5; src/retry.py 42", text)
        local = self.record()["local"]
        self.assertEqual((local["head"], local["lines"]), (self.head, {"src/db.py": [[4, 5]], "src/retry.py": [[42, 42]]}))
        self.assertTrue(local["patch"])
        ok, said = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "the loop has a bound")
        self.assertTrue(ok, said)
        self.assertEqual((self.finding("f1")["mark"], self.finding("f1")["why"]), ("fixed locally", "the loop has a bound"))

    def test_the_review_session_may_run_the_read_and_no_git_in_another_folder(self):
        tools = selftools.thread_tools(lambda path: [path])
        here = os.path.join(REPO, "bin", "localreview.py")
        self.assertIn(f"Bash({here} *)", tools)
        self.assertFalse([rule for rule in tools if "git -C" in rule], "the folder is read by pr-watch's command only")
        self.assertIn("localreview.py", reviews.OWN_STEPS, "its description needs no why")

    def test_the_read_runs_as_the_session_runs_it_a_command_not_python3(self):
        self.fix_locally()                     # without its run bit it does not start (a session gets exit 126)
        self.name_the_fix()
        path = os.path.join(self.config["state_dir"], "config.json")   # the state folder is the config's own
        prwatch.write_json(path, self.config)
        done = subprocess.run([os.path.join(REPO, "bin", "localreview.py"), "read", "api", "199"], capture_output=True,
                              text=True, env=dict(os.environ, PR_WATCH_CONFIG=path))
        self.assertEqual(done.returncode, 0, done.stderr or done.stdout)
        self.assertIn("lines changed: src/db.py 4-5; src/retry.py 42", done.stdout)
        self.assertEqual(self.record()["local"]["head"], self.head)

    def test_a_reply_that_says_fixed_from_a_folder_on_another_branch_is_refused_and_nothing_goes(self):
        git(self.clone, "checkout", "-q", "main")
        code, said = threadreply.reply(self.config, "api", 199, "f1", "fixed locally, staged", thread.YOU,
                                       here=self.clone)
        self.assertEqual((code, said), (1, f"api #199: nothing sent: {os.path.realpath(self.clone)} is on main, not on "
                                           f"the PR's feature/retry; its feature/retry is at {self.head[:7]}, the head "
                                           "reviewed. Say where the fix is: --folder <your worktree> or --diff <file>"))
        code, said = threadreply.reply(self.config, "api", 199, "f1", "fixed", thread.YOU, folder=self.tmp)
        self.assertEqual((code, said), (1, f"api #199: nothing sent: {self.tmp} is not a clone of api. Say where the "
                                           "fix is: --folder <your worktree> or --diff <file>"))
        self.assertNotIn("log", thread.of(self.config["state_dir"], "api", 199), "nothing reaches the review")
        for text in ("why is this a problem?", "Can f1 be fixed in a follow-up PR?", "f1 isn't fixed: your call",
                     "cannot be fixed here, not yet fixed upstream"):
            with self.subTest(text=text):
                self.assertEqual(threadreply.reply(self.config, "api", 199, "f1", text, thread.YOU, here=self.clone)[0],
                                 0, "a reply that names no fix needs no folder")
                self.assertNotIn("folder", thread.of(self.config["state_dir"], "api", 199)["log"][-1])
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual((code, text), (1, "api #199: the local work was not read: no reply of your session since the "
                                           f"review names where its fix is. {localreview.ASK}"))
        self.assertNotIn("local", self.record())

    def test_a_worktree_named_with_folder_is_read_with_its_staged_change_and_its_patch_id(self):
        tree = os.path.join(self.tmp, "api-199")
        git(self.clone, "checkout", "-q", "main")
        git(self.clone, "worktree", "add", "-q", tree, "feature/retry")
        with open(os.path.join(tree, "src", "retry.py"), "w") as out:
            out.write(RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(tree, "add", "src")
        self.name_the_fix(here=self.tmp, folder=tree)   # run from elsewhere: --folder names it
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn(f"the local work in {os.path.realpath(tree)} (branch feature/retry)", text)
        local = self.record()["local"]
        staged = localreview.git(tree, *localreview.DIFF, self.head, "--")[1]
        self.assertEqual((local["folder"], local["patch"], local["lines"]),
                         (os.path.realpath(tree), localreview.patch_id(tree, staged), {"src/retry.py": [[42, 42]]}))
        self.assertTrue(local["patch"])

    def test_a_review_that_names_no_branch_takes_only_a_diff(self):
        record = self.record()
        record.pop("branch", None)
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        code, said = threadreply.reply(self.config, "api", 199, "f1", "fixed", thread.YOU, here=self.clone)
        self.assertEqual((code, said), (1, f"api #199: nothing sent: the review of api names no branch to read in "
                                           f"{os.path.realpath(self.clone)}: only a diff can carry the fix. Say where "
                                           "the fix is: --folder <your worktree> or --diff <file>"))

    def test_the_read_never_looks_at_a_folder_no_reply_named(self):
        tree = os.path.join(self.tmp, "api-retry")
        git(self.clone, "checkout", "-q", "main")
        git(self.clone, "worktree", "add", "-q", tree, "feature/retry")
        self.config["auto_fix"] = {"on": True}            # the hook speaks only with Auto-fix on, and the PR's own
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        self.assertTrue(threadhint.line(self.config, "s-1", tree, T0))
        self.assertNotIn("folders", thread.of(self.config["state_dir"], "api", 199), "no folder kept to guess from")
        with open(os.path.join(tree, "src", "retry.py"), "w") as out:
            out.write(RETRY)                              # a change in the folder pr-watch told: no reply names it
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 1, text)
        self.assertIn("no reply of your session since the review names where its fix is", text)
        self.name_the_fix(here=os.path.join(tree, "src"))   # a subfolder of the worktree names it
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn(f"the local work in {os.path.realpath(tree)} (branch feature/retry)", text)
        self.assertEqual(self.record()["local"]["folder"], os.path.realpath(tree))

    def test_a_new_finding_goes_only_on_a_line_the_local_work_changed(self):
        self.fix_locally()
        self.name_the_fix(text="the work is in this folder", folder=self.clone)   # asks nothing: no wait on f1
        self.assertIn("read the local work first", localreview.add(self.config, "api", 199, "src/db.py", 5, "Unused.")[1])
        localreview.read(self.config, "api", 199)
        ok, said = localreview.add(self.config, "api", 199, "src/db.py", 12, "Unused import.")
        self.assertFalse(ok)
        self.assertIn("src/db.py:12 is not a line the local work changed (4-5)", said)
        state = self.config["state_dir"]                  # an earlier f3, fixed since: told, and a reply on it
        thread.told(state, "api", 199, ["f3"], T0)
        thread.say(state, "api", 199, thread.YOU, thread.REVIEW, ["f3"], "Fixed: f3, please read it", T0)
        with mock.patch.object(localreview.prwatch, "clock", return_value=T0.replace(hour=10)):
            ok, said = localreview.add(self.config, "api", 199, "src/db.py", 5, "Unused import.", "drop it")
        self.assertTrue(ok, said)
        added = self.finding("f3")
        self.assertEqual((added["line"], added["since"], added["mark"], added["local"]), (5, "new", "", True))
        entry = thread.of(state, "api", 199)
        self.assertEqual((thread.waiting(entry), "f3" in entry["told"], entry["raised"]),
                         ({}, False, {"f3": "2026-10-04T10:30:00Z"}), "the new f3 owes nothing of the earlier one's")

    def test_nothing_left_but_fixed_locally_says_ready_to_push(self):
        self.fix_locally()
        self.name_the_fix()
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        self.assertEqual(sessionend.nothing_open(reviewstop, self.record()), "", "f2 is still open")
        selfmark.mark(self.config, "api", 199, "f2", "fixed locally", "closed with a with")
        self.assertEqual(sessionend.nothing_open(reviewstop, self.record()),
                         f"ready to push: f1, f2 fixed locally against {self.head[:7]}, nothing left open; a push of "
                         "exactly that change needs no new review")


class ReadsTheBranchNotCheckedOut(Base):
    """Seen 2026-10-08: your session amended its fix on the PR's branch in your clone, then checked out another branch;
    the read dropped that clone and read PR Watch's own checkout, still at the head reviewed: "no change". Now the
    reply names the clone, and its copy of the PR's branch is read."""

    def setUp(self):
        super().setUp()
        self.dev = os.path.join(self.tmp, "dev-api-199")  # a clean checkout at the head reviewed, as pr-watch's own
        git(self.tmp, "clone", "-q", "-b", "feature/retry", self.clone, self.dev)
        git(self.dev, "remote", "set-url", "origin", "https://github.com/acme/api.git")

    def test_the_amended_branch_in_a_clone_on_another_branch_is_read_when_the_reply_names_it(self):
        self.fix_locally()
        git(self.clone, "commit", "-q", "--amend", "--no-edit")
        amended = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "checkout", "-q", "-b", "feature/other", "main")
        self.name_the_fix(here=self.dev, text="fixed locally, amended", folder=self.clone)   # --folder wins
        before = self.state_of_the_folder()
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertEqual(self.state_of_the_folder(), before, "a read writes nothing in your folder")
        self.assertIn(f"the local work in {os.path.realpath(self.clone)} (branch feature/retry) against "
                      f"{self.head[:7]}", text)
        self.assertIn("feature/retry is not checked out there: only its commits are read", text)
        self.assertIn(f"diff (git diff {self.head[:7]} refs/heads/feature/retry):", text)
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertIn("lines changed: src/db.py 4-5; src/retry.py 42", text)
        local = self.record()["local"]
        pushed = localreview.git(self.clone, *localreview.DIFF, self.head, amended)[1]
        self.assertEqual((local["folder"], local["patch"]),
                         (os.path.realpath(self.clone), localreview.patch_id(self.clone, pushed)),
                         "the patch id of the amended commit: its push needs no new review")
        self.assertTrue(local["patch"])

    def test_a_named_clean_checkout_at_the_head_says_no_change_and_where_its_branch_sits(self):
        self.fix_locally()                                # in your clone, which no reply names
        self.name_the_fix(here=self.dev)
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn(f"no change against the head reviewed: nothing to mark fixed locally. Looked at: "
                      f"{os.path.realpath(self.dev)} is on feature/retry at {self.head[:7]}, the head reviewed", text)
        self.assertEqual(self.record()["local"]["folder"], os.path.realpath(self.dev))

    def test_a_folder_on_another_branch_whose_copy_sits_at_the_head_is_refused(self):
        git(self.clone, "checkout", "-q", "main")
        code, said = threadreply.reply(self.config, "api", 199, "f1", "see there", thread.YOU, folder=self.clone)
        self.assertEqual(code, 1)
        self.assertIn(f"its feature/retry is at {self.head[:7]}, the head reviewed. Say where the fix is", said)

    def test_a_prs_branch_behind_the_head_reviewed_is_refused(self):
        git(self.clone, "checkout", "-q", "main")
        git(self.clone, "branch", "-q", "-f", "feature/retry", "main")   # an old copy of the branch, never pulled
        base = git(self.clone, "rev-parse", "main")
        for checked in ("main", "feature/retry"):        # not checked out, then checked out: neither holds the fix
            with self.subTest(checked=checked):
                git(self.clone, "checkout", "-q", checked)
                code, said = threadreply.reply(self.config, "api", 199, "f1", "fixed", thread.YOU, here=self.clone)
                self.assertEqual(code, 1, said)
                self.assertIn(f"at {base[:7]}, behind the head reviewed (a git pull there brings it). Say where the "
                              "fix is", said)
        self.assertNotIn("log", thread.of(self.config["state_dir"], "api", 199))


class ReadsTheDiffSentWithTheReply(Base):
    """Seen 2026-10-09: your session fixed the PR in a clone of its own scratchpad, pr-watch knows no such folder, and
    sent the fix with `reply … --diff`; the read looked only in folders, found nothing, and could mark nothing fixed
    locally. Now the diff a reply sends is what is read, and the newest reply's place wins. Here GitHub is a bare repo
    of ours, the clock is given: the review ends at REVIEWED."""

    def setUp(self):
        self.at(REVIEWED)
        super().setUp()
        git(self.clone, "checkout", "-q", "main")         # your clone on another branch, its PR's branch at the head
        self.github = os.path.join(self.tmp, "github.git")
        git(self.tmp, "clone", "-q", "--bare", self.clone, self.github)
        self.own = os.path.join(self.config["state_dir"], "checkouts", "api")   # pr-watch's clone, from before
        git(self.tmp, "clone", "-q", self.github, self.own)
        self.copy = os.path.join(self.tmp, "scratchpad", "api")
        git(self.tmp, "clone", "-q", "-b", "feature/retry", self.github, self.copy)

    def at(self, moment):
        patched = mock.patch.dict(os.environ, {"PR_WATCH_NOW": moment.strftime(prwatch.STAMP)})
        patched.start()
        self.addCleanup(patched.stop)

    def send_the_fix(self, at=REVIEWED + timedelta(minutes=1)):
        """The fix made and staged in the copy, its `git diff --staged` sent with the reply (as threadreply.py keeps
        it)."""
        with open(os.path.join(self.copy, "src", "retry.py"), "w") as out:
            out.write(RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        with open(os.path.join(self.copy, "src", "db.py"), "w") as out:
            out.write(DB.replace("db line 3\n", "db line 3\nimport contextlib\nimport db\n"))
        git(self.copy, "add", "src")
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f1"], "Fixed locally, staged",
                   at, who="API-12", diff=git(self.copy, "diff", "--staged") + "\n")
        self.at(max(at, REVIEWED))                         # the review reads after the reply was sent

    def read_and_answer(self):
        """The review reads the work and answers both findings after that read."""
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        selfmark.mark(self.config, "api", 199, "f2", "", "the connection still leaks")
        return text

    def push(self):
        """Your session commits in its copy and pushes to GitHub: no folder pr-watch knows has the push."""
        git(self.copy, "commit", "-q", "-m", "the fixes")
        git(self.copy, "push", "-q", "origin", "feature/retry")
        self.at(REVIEWED + timedelta(minutes=2))
        return git(self.copy, "rev-parse", "HEAD")

    def test_the_diff_a_reply_sent_is_read_as_sent(self):
        self.send_the_fix()
        text = self.read_and_answer()
        self.assertIn("api #199: the local work is the diff sent with the reply by API-12 at 2026-10-09T22:04:00Z for f1 "
                      f"(branch feature/retry), against {self.head[:7]}, the head reviewed. Read only.", text)
        self.assertNotIn(os.path.realpath(self.clone), text, "no folder looked at")
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertIn("lines changed: src/db.py 4-5; src/retry.py 42", text)
        local = self.record()["local"]
        self.assertEqual((local["head"], local["folder"], local["lines"]),
                         (self.head, localreview.SENT, {"src/db.py": [[4, 5]], "src/retry.py": [[42, 42]]}))
        self.assertEqual(self.finding("f1")["mark"], "fixed locally")

    def test_a_fix_sent_after_the_read_makes_the_read_stale_until_the_review_reads_again(self):
        """Seen 2026-10-22: f1 read and offered; f2 sent with a new diff; "fixed locally f2" was taken on f1's read."""
        self.send_the_fix()
        self.read_and_answer()
        with open(os.path.join(self.copy, "src", "db.py"), "a") as out:
            out.write("import second_fix\n")
        git(self.copy, "add", "src")
        later = REVIEWED + timedelta(minutes=3)
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f2"], "Fixed locally, staged",
                   later, who="API-12", diff=git(self.copy, "diff", "--staged") + "\n")
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "again")
        self.assertFalse(ok, message)
        self.assertIn("read again", message)
        self.at(later + timedelta(minutes=1))
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "again")
        self.assertTrue(ok, message)

    def test_each_fix_sent_since_the_review_is_read_one_diff_per_comment(self):
        """Seen 2026-10-21: two replies sent a diff each (f1, then f2); the read showed only the newest."""
        state = self.config["state_dir"]
        with open(os.path.join(self.copy, "src", "retry.py"), "w") as out:
            out.write(RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(self.copy, "add", "src")
        first = git(self.copy, "diff", "--staged") + "\n"
        thread.say(state, "api", 199, thread.YOU, thread.REVIEW, ["f1"], "Fixed f1", REVIEWED + timedelta(minutes=1),
                   who="API-12", diff=first)
        git(self.copy, "reset", "-q")
        git(self.copy, "checkout", "--", "src")
        with open(os.path.join(self.copy, "src", "db.py"), "w") as out:
            out.write(DB.replace("db line 3\n", "db line 3\nimport contextlib\nimport db\n"))
        git(self.copy, "add", "src")
        thread.say(state, "api", 199, thread.YOU, thread.REVIEW, ["f2"], "Fixed f2", REVIEWED + timedelta(minutes=2),
                   who="API-12", diff=git(self.copy, "diff", "--staged") + "\n")
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertIn("+import contextlib", text)
        self.assertIn("lines changed: src/retry.py 42; src/db.py 4-5", text)
        self.assertIn("at 2026-10-09T22:04:00Z", text)
        self.assertIn("at 2026-10-09T22:05:00Z for f2", text)
        code, text = localreview.read(self.config, "api", 199, "f1")
        self.assertEqual(code, 0, text)
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertNotIn("+import contextlib", text)

    def test_a_reply_the_review_was_not_given_yet_is_not_read(self):
        """Seen 2026-10-21: the read showed the fix of a reply still waiting to reach the review."""
        self.handed_at_once = False
        state = self.config["state_dir"]
        diffs = []
        for name, text in (("retry", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n")),
                           ("db", DB.replace("db line 3\n", "db line 3\nimport contextlib\nimport db\n"))):
            with open(os.path.join(self.copy, "src", name + ".py"), "w") as out:
                out.write(text)
            git(self.copy, "add", "src")
            diffs.append(git(self.copy, "diff", "--staged") + "\n")
            git(self.copy, "reset", "-q")
            git(self.copy, "checkout", "--", "src")
        thread.say(state, "api", 199, thread.YOU, thread.REVIEW, ["f1"], "Fixed f1", REVIEWED + timedelta(minutes=1),
                   who="API-12", diff=diffs[0])
        thread.given(state, "api", 199, thread.REVIEW, 1)
        thread.say(state, "api", 199, thread.YOU, thread.REVIEW, ["f2"], "Fixed f2", REVIEWED + timedelta(minutes=2),
                   who="API-12", diff=diffs[1])
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertNotIn("+import contextlib", text)
        thread.given(state, "api", 199, thread.REVIEW, 2)
        code, text = localreview.read(self.config, "api", 199)
        self.assertIn("+import contextlib", text)

    def test_a_later_word_reads_the_sessions_worktree_not_the_older_diff(self):
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f1"], "Description fixed",
                   REVIEWED + timedelta(minutes=1), who="API-12", diff="--- a/pr-body.md\n+++ b/pr-body.md\n+x\n")
        tree = devhands.worktree_path(self.config, "api", 199)
        git(self.clone, "worktree", "add", "-q", tree, "feature/retry")
        with open(os.path.join(tree, "src", "retry.py"), "w") as out:
            out.write(RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(tree, "add", "src")
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f1"], "Staged, read again",
                   REVIEWED + timedelta(minutes=2), who="API-12")
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertNotIn("pr-body.md", text)

    def test_a_fix_of_the_description_alone_is_a_change_and_its_finding_can_be_marked(self):
        body = ("--- a/pr-body.md\n+++ b/pr-body.md\n@@ -1 +1 @@\n-old text\n+new text\n")   # no `diff --git` header
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f1"], "Description fixed",
                   REVIEWED + timedelta(minutes=1), who="API-12", diff=body)
        self.at(REVIEWED + timedelta(minutes=1))
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertNotIn("no change against the head reviewed", text)
        self.assertIn("+new text", text)
        self.assertIn("kept: patch", text)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "the description now says it")
        self.assertEqual(self.finding("f1")["mark"], "fixed locally")

    def test_its_push_from_that_copy_needs_no_new_review(self):
        self.send_the_fix()
        self.read_and_answer()
        read = self.record()["local"]["patch"]
        new = self.push()
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        record = self.record()
        self.assertEqual((record["head"], record["carried"]["from"]), (new, self.head), "read in pr-watch's clone")
        self.assertEqual(self.finding("f1")["mark"], "done", "done comes with the push")
        pushed = localreview.git(self.own, *localreview.DIFF, self.head, new)[1]
        self.assertEqual(read, localreview.patch_id(self.own, pushed),
                         "the patch id of the diff sent is the push's, whitespace and the last newline too")
        self.assertEqual(git(self.clone, "rev-parse", "feature/retry"), self.head, "your clone is left as it was")

    def test_the_pages_read_never_fetches_and_keeps_the_read_for_the_watcher(self):
        self.send_the_fix()
        self.read_and_answer()
        new = self.push()
        with mock.patch.object(localreview.rebase, "clone_holding", side_effect=AssertionError("the page fetched")):
            record = localreview.record_at(self.config, self.repo, 199, new, self.record())
        self.assertEqual((record["head"], record["local"]["folder"]), (self.head, localreview.SENT))
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new), "the watcher's look moves it")
        self.assertEqual(self.record()["head"], new)

    def test_a_crlf_file_reads_as_its_push_does(self):
        """git()'s text reads a push's \\r\\n as \\n: the diff sent is read so too, or the patch ids never match."""
        with open(os.path.join(self.copy, "src", "db.py"), "w", newline="") as out:
            out.write(DB.replace("db line 3\n", "db line 3\r\n"))
        git(self.copy, "add", "src")
        diff = subprocess.run(["git", "-C", self.copy, "diff", "--staged"], capture_output=True).stdout.decode()
        self.assertIn("db line 3\r\n", diff)
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f2"], "Fixed locally, staged",
                   REVIEWED + timedelta(minutes=1), who="API-12", diff=diff)
        self.at(REVIEWED + timedelta(minutes=1))
        self.read_and_answer()
        read = self.record()["local"]["patch"]
        new = self.push()
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        pushed = localreview.git(self.own, *localreview.DIFF, self.head, new)[1]
        self.assertEqual(read, localreview.patch_id(self.own, pushed))
        self.assertEqual(self.record()["head"], new)

    def test_a_diff_pushed_and_carried_is_not_read_again(self):
        self.send_the_fix()
        self.read_and_answer()
        new = self.push()
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 1, text)
        self.assertIn("api #199: the local work was not read: ", text)

    def test_a_push_pr_watch_cannot_fetch_is_reviewed_again(self):
        self.send_the_fix()
        self.read_and_answer()
        git(self.copy, "commit", "-q", "-m", "the fixes")   # never reaches GitHub: no clone can fetch it
        new = git(self.copy, "rev-parse", "HEAD")
        self.assertFalse(localreview.landed(self.config, self.repo, 199, new))
        self.assertEqual(self.record()["head"], self.head)
        self.assertNotIn("local", self.record(), "a read counts for one push")

    def test_the_newest_reply_names_the_place_the_record_keeps_a_folder_or_a_diff(self):
        git(self.clone, "checkout", "-q", "feature/retry")
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(5): retry()\n"))
        self.name_the_fix()                               # your clone, with its change
        self.send_the_fix()                               # then the diff, newer
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn("the local work is the diff sent with the reply", text)
        self.assertIn("range(5)", text, "the folder an older reply named is read too")
        self.assertEqual(self.record()["local"]["folder"], localreview.SENT)
        self.at(REVIEWED + timedelta(minutes=2))
        self.name_the_fix(folder=self.clone)              # the newest reply names the folder again
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn(f"the local work in {os.path.realpath(self.clone)} (branch feature/retry)", text)
        self.assertIn("+for _ in range(5): retry()", text)
        self.assertEqual(self.record()["local"]["folder"], os.path.realpath(self.clone))

    def test_a_diff_sent_before_the_review_is_not_the_work(self):
        self.send_the_fix(at=T0)                          # an earlier round's fix, reviewed since
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 1, text)
        self.assertIn("api #199: the local work was not read: ", text)
        self.assertNotIn("local", self.record())

    def test_a_diff_sent_while_the_pass_ran_is_the_work(self):
        """The pass began at REVIEWED - 5 min, the fix was sent 2 min later, the pass ended at REVIEWED: the review
        read the head, not the fix, so the fix is read."""
        began = REVIEWED - timedelta(minutes=5)
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": self.head, "text": selfreview.text_hash(PR), "branch": "feature/retry",
                            "title": PR["title"], "startedAt": began.strftime(prwatch.STAMP)})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": self.head, "summary": "one line", "findings": FINDINGS, "fixed": []})
        code, message = selfreview.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, message)
        self.send_the_fix(at=began + timedelta(minutes=2))
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn("+for _ in range(3): retry()", text)

    def test_a_named_folder_removed_since_is_named_gone_not_not_a_clone(self):
        gone = os.path.join(self.tmp, "api-193")
        git(self.clone, "worktree", "add", "-q", gone, "feature/retry")
        self.name_the_fix(here=gone)
        git(self.clone, "worktree", "remove", gone)
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 1, text)
        self.assertIn(f"the local work was not read: {os.path.realpath(gone)} is gone. {localreview.ASK}", text)
        self.assertNotIn("not a clone", text)

    def test_the_reviews_rules_name_the_fix_the_reply_names(self):
        self.assertIn("each fix its replies name, the folder it said or the diff it sent",
                      threadreview.RULES)
        self.assertIn("ask it in your reply where its fix is", threadreview.RULES)


class ThePush(Base):

    def setUp(self):
        super().setUp()
        self.fix_locally()
        self.name_the_fix()
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        selfmark.mark(self.config, "api", 199, "f2", "", "the connection still leaks")   # open, said after the read

    def test_a_push_of_the_diff_the_review_read_queues_no_pass_and_the_review_moves(self):
        git(self.clone, "commit", "-q", "-m", "the fixes")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        record = self.record()
        self.assertEqual((record["head"], record["carried"]["from"], record["carried"]["local"]), (new, self.head, True))
        self.assertNotIn("local", record, "a read counts for one push")
        self.assertEqual(self.finding("f1")["mark"], "done", "done comes with the push")
        self.assertEqual((self.finding("f2")["mark"], self.finding("f2")["line"]), ("", 11), "moved with the push")
        self.assertEqual(self.finding("f2")["link"], f"https://github.com/acme/api/blob/{new}/src/db.py#L11")
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            self.assertIn(f"api PR 199: pushed {new[:7]}, the change its review read before the push: the private "
                          f"review moved from {self.head[:7]}, no new review; f1 done", log.read())
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new), "and nothing at the next look")

    def test_a_push_carrying_the_fix_closes_its_finding_asked_again(self):
        settle.asked(self.config["state_dir"], "api", 199, ["f1"])
        git(self.clone, "commit", "-q", "-m", "the fixes")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, git(self.clone, "rev-parse", "HEAD")))
        with open(os.path.join(self.config["state_dir"], "state-machine.log")) as source:
            self.assertIn("finding api#199/f1: asked → agreed by session", source.read())

    def test_the_tickets_criteria_move_with_the_push_as_the_findings_do(self):
        """A criterion's row has no id: its line moves by its place (bin/myprs/criteria.py), as a finding's does."""
        record = self.record()
        record["acs"] = [{"ac": "1", "says": "Closes the connection", "verdict": "met", "file": "src/db.py", "line": 9,
                          "link": f"https://github.com/acme/api/blob/{self.head}/src/db.py#L9"},
                         {"ac": "2", "says": "The admin page", "verdict": "out of scope"}]
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        git(self.clone, "commit", "-q", "-m", "the fixes")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        rows = self.record()["acs"]
        self.assertEqual((rows[0]["line"], rows[0]["link"]), (11, f"https://github.com/acme/api/blob/{new}/src/db.py#L11"))
        self.assertEqual(rows[1], {"ac": "2", "says": "The admin page", "verdict": "out of scope"}, "no place: as it was")

    def test_a_push_with_more_in_it_is_a_recheck(self):
        self.write("src/db.py", DB.replace("db line 1\n", "db line one\n"))
        git(self.clone, "commit", "-q", "-am", "the fixes and more")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertEqual(localreview.news(self.config, self.repo, 199, new), "pushed")
        record = self.record()
        self.assertEqual(record["head"], self.head)
        self.assertNotIn("local", record)
        self.assertEqual(self.finding("f1")["mark"], "fixed locally", "the recheck says what still holds")

    def test_with_automatic_review_off_the_card_and_review_now_see_it_moved(self):
        git(self.clone, "commit", "-q", "-m", "the fixes")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertEqual(background.reviewed_at(self.config, self.repo, 199, dict(PR, headRefOid=new)), new,
                         "the start step's check: already reviewed at that head")
        self.assertEqual(localreview.record_at(self.config, self.repo, 199, new, self.record())["head"], new)

    def test_a_push_that_differs_only_in_whitespace_is_a_recheck(self):
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3):  retry()\n"))
        git(self.clone, "commit", "-q", "-am", "the fixes, spaced otherwise")
        self.assertEqual(localreview.news(self.config, self.repo, 199, git(self.clone, "rev-parse", "HEAD")), "pushed")

    def test_auto_rebase_keeps_the_read_and_the_fixed_locally_marks(self):
        self.assertTrue(selfcarry.carry(selfreview.MINE_TOP, self.config, self.repo, 199, self.head, "d" * 40,
                                        "e" * 40, "main", lambda path, line: line))
        record = self.record()
        self.assertEqual((self.finding("f1")["mark"], record["head"], record["local"]["head"]),
                         (selfreview.LOCALLY, "d" * 40, "d" * 40), "the staged fixes are still read")
        self.assertTrue(localreview.current(record))
        self.assertIn("f2", pushready.settled(self.config, "api", 199, record)[1], "f2 is the one still open")

    def test_a_record_without_its_read_opens_the_marks_at_the_carry(self):
        record = self.record()
        record.pop("local")
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        self.assertTrue(selfcarry.carry(selfreview.MINE_TOP, self.config, self.repo, 199, self.head, "d" * 40,
                                        "e" * 40, "main", lambda path, line: line))
        self.assertEqual((self.finding("f1")["mark"], self.record()["head"]), ("", "d" * 40), "to be read again")
        self.assertNotIn("local", self.record())

    def test_after_the_carry_the_card_says_pushing_not_fixing(self):
        record = self.record()
        record["findings"] = [item for item in record["findings"] if item["id"] == "f1"]
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        new = "d" * 40
        self.assertTrue(selfcarry.carry(selfreview.MINE_TOP, self.config, self.repo, 199, self.head, new,
                                        "e" * 40, "main", lambda path, line: line))
        facts = dict(mergefacts.of({"head": new, "number": 199}, self.record(), [], {}, False, None),
                     current=True, callIds=[], questions={})
        self.assertEqual((facts["local"], facts["findings"]), (1, 0))
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record())[0], ["f1"])
        found = ready.of(facts, self.record(), "main", [], {"fixer": "you", "checks": {}, "conflict": "you",
                                                           "rebase": "you"}, [], None)
        card = {"merge": {}, "ready": found, "fixPush": {"ready": True}}
        self.assertEqual(prkeep.state_of(card)[0], "Pushing")

    def test_auto_rebase_keeps_a_sent_description_fix_the_review_read(self):
        record = self.record()
        record["findings"] = [{"id": "f2", "problem": "The description is wrong.", "fix": "Say what it does.",
                               "mark": selfreview.LOCALLY, "why": "the new body"}]
        record["local"] = {"folder": localreview.SENT, "head": self.head, "patch": "abc", "at": "2026-10-22T09:50:00Z"}
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        self.assertTrue(selfcarry.carry(selfreview.MINE_TOP, self.config, self.repo, 199, self.head, "d" * 40,
                                        "e" * 40, "main", lambda path, line: line))
        self.assertEqual(self.finding("f2")["mark"], selfreview.LOCALLY)
        self.assertEqual(self.record()["local"]["head"], "d" * 40)
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record())[0], ["f2"])

    def test_auto_rebase_does_not_keep_a_sent_diff_for_a_finding_on_a_file(self):
        record = self.record()
        record["local"] = {"folder": localreview.SENT, "head": self.head, "patch": "abc", "at": "2026-10-22T09:50:00Z"}
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        self.assertTrue(selfcarry.carry(selfreview.MINE_TOP, self.config, self.repo, 199, self.head, "d" * 40,
                                        "e" * 40, "main", lambda path, line: line))
        self.assertEqual(self.finding("f1")["mark"], "", "the diff may not apply on the new head: read again")
        self.assertNotIn("local", self.record())

    def test_the_watcher_asks_through_the_read(self):
        with mock.patch.object(background, "active", return_value=(True, "")), \
                mock.patch.object(localreview, "news", return_value=None) as news:
            self.assertEqual(mineevent.seen(self.config, self.repo, 199, "b" * 40, 10), [])
        news.assert_called_once_with(self.config, self.repo, 199, "b" * 40, None)

    def test_a_recheck_that_still_finds_one_fixed_locally_opens_it_again(self):
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": "c" * 40, "text": "t", "branch": "feature/retry", "title": PR["title"]})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": "c" * 40, "summary": "one line", "fixed": [],
                            "findings": [dict(FINDINGS[0], earlier="f1"), dict(FINDINGS[1], earlier="f2")]})
        self.assertEqual(selfreview.end(self.config, self.repo, 199)[0], 0)
        self.assertEqual(self.finding("f1")["mark"], "", "still there at the new head: open again")
        self.assertNotIn("why", self.finding("f1"))


class Recheck(Base):

    def test_a_pass_that_no_longer_finds_an_asked_finding_closes_it(self):
        settle.asked(self.config["state_dir"], "api", 199, ["f1", "f2"])
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": self.head, "text": selfreview.text_hash(PR), "branch": "feature/retry",
                            "title": PR["title"]})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": self.head, "summary": "one line", "fixed": ["f1"],
                            "findings": [dict(FINDINGS[1], earlier="f2")]})
        self.assertEqual(selfreview.end(self.config, self.repo, 199)[0], 0)
        with open(os.path.join(self.config["state_dir"], "state-machine.log")) as source:
            lines = [line for line in source.read().splitlines() if " finding " in line]
        self.assertTrue([line for line in lines if "api#199/f1: asked → agreed by session" in line], lines)
        self.assertFalse([line for line in lines if "api#199/f2: asked →" in line], lines)


class TheCriterionAgain(Base):
    """A finding about a criterion fixed locally takes the criterion's verdict again, from the code the review read
    (the maintainer, 2026-10-22, on #120: "AC 9 partly · you" stayed after its only finding was fixed and pushed)."""

    def setUp(self):
        super().setUp()
        record = self.record()
        record["findings"][0]["ac"] = "9"
        record["acs"] = [{"ac": "9", "says": "The retry stops", "verdict": "partly"}]
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        self.fix_locally()
        self.name_the_fix()
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        selfmark.mark(self.config, "api", 199, "f2", "", "the connection still leaks")

    def test_fixed_locally_on_a_criterions_finding_needs_its_verdict(self):
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        self.assertFalse(ok)
        self.assertIn("--ac", message)
        self.assertEqual(self.finding("f1")["mark"], "")
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded", ac="met")
        self.assertTrue(ok, message)
        self.assertEqual((self.finding("f1")["mark"], self.record()["acs"][0]["verdict"]), ("fixed locally", "met"))
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", ac="done")
        self.assertFalse(ok)
        self.assertIn("not a verdict", message)

    def test_the_verdict_moves_with_the_push_and_the_gap_is_gone(self):
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded", ac="met")
        git(self.clone, "commit", "-q", "-m", "the fixes")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        record = self.record()
        self.assertEqual((record["head"], record["acs"][0]["verdict"], self.finding("f1")["mark"]),
                         (new, "met", "done"))
        who = {"fixer": "you", "checks": {}, "conflict": "you", "rebase": "you"}
        found = ready.of({"current": True}, record, "main", [], who)["missing"]
        self.assertNotIn(3, [one["point"] for one in found])

    def test_the_card_marks_without_a_verdict(self):
        ok, message = selfmark.mark(self.config, "api", 199, "f1", "done", by_hand=True)
        self.assertTrue(ok, message)
        self.assertEqual(self.record()["acs"][0]["verdict"], "partly")

    def test_the_answering_reviews_prompt_asks_for_the_verdict(self):
        self.assertIn("--ac met|partly|missed", threadreview.RULES)


class AnsweredAfterTheRead(Base):
    """A push of the work read is carried over only when the review answered each open finding after that read. Seen
    2026-10-07: the review read the fix for f1 but never marked it; the push of that work moved the review with no pass
    and kept f1 open at its old line, though the fix sat lines below."""

    def setUp(self):
        super().setUp()
        self.fix_locally()
        self.name_the_fix()

    def push(self):
        git(self.clone, "commit", "-q", "-m", "the fixes")
        return git(self.clone, "rev-parse", "HEAD")

    def log(self):
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            return log.read()

    def unanswered(self):
        return localreview.unanswered(self.config, "api", 199, self.record())

    def answer_both(self):
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        selfmark.mark(self.config, "api", 199, "f2", "", "the connection still leaks")

    def test_a_push_of_the_work_read_with_a_finding_never_marked_gets_a_pass(self):
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        self.assertEqual(self.unanswered(), ["f2"])
        new = self.push()
        self.assertEqual(localreview.news(self.config, self.repo, 199, new), "pushed", "f2 is checked on the new code")
        record = self.record()
        self.assertEqual(record["head"], self.head, "not carried over")
        self.assertNotIn("carried", record)
        self.assertNotIn("local", record, "a read counts for one push")
        self.assertEqual(self.finding("f1")["mark"], "fixed locally", "the recheck says what still holds")
        self.assertIn(f"api PR 199: pushed {new[:7]}, the change its review read before the push, but the review never "
                      "answered f2 after that read: reviewed again", self.log())

    def test_a_read_with_no_mark_at_all_gets_a_pass_on_the_card_too(self):
        localreview.read(self.config, "api", 199)
        new = self.push()
        self.assertEqual(localreview.record_at(self.config, self.repo, 199, new, self.record())["head"], self.head)
        self.assertNotIn("local", self.record())
        self.assertEqual(localreview.news(self.config, self.repo, 199, new), "pushed")

    def test_each_finding_answered_after_the_read_is_carried_over(self):
        self.answer_both()
        self.assertEqual(self.unanswered(), [])
        new = self.push()
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        self.assertEqual((self.record()["head"], self.finding("f1")["mark"], self.finding("f2")["mark"]),
                         (new, "done", ""))

    def test_an_open_said_before_the_read_is_no_answer_from_it(self):
        selfmark.mark(self.config, "api", 199, "f2", "", "the connection still leaks")
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        self.assertEqual(self.unanswered(), ["f2"])
        self.assertEqual(localreview.news(self.config, self.repo, 199, self.push()), "pushed")

    def test_other_work_read_again_asks_for_the_answers_again_the_same_work_keeps_them(self):
        self.answer_both()
        localreview.read(self.config, "api", 199)
        self.assertEqual(self.unanswered(), [], "the same work read again: its answers hold")
        self.write("src/db.py", DB.replace("db line 9\n", "with connect() as db:\n"))
        git(self.clone, "add", "src")
        localreview.read(self.config, "api", 199)
        self.assertEqual(self.unanswered(), ["f2"], "other work: f2 may be fixed in it now")
        self.assertEqual(localreview.news(self.config, self.repo, 199, self.push()), "pushed")

    def test_the_persons_reopening_on_the_card_takes_the_reviews_answer_back(self):
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        selfmark.mark(self.config, "api", 199, "f2", "not relevant", "pooled")
        selfmark.mark(self.config, "api", 199, "f2", "", by_hand=True)
        self.assertEqual(self.unanswered(), ["f2"])
        self.assertEqual(localreview.news(self.config, self.repo, 199, self.push()), "pushed")

    def test_a_reopening_while_the_push_is_compared_is_seen_under_the_lock(self):
        """f2 was marked before the read, so the person's reopening changes no answer: only the look again under the
        record's lock sees it open."""
        selfmark.mark(self.config, "api", 199, "f2", "not relevant", "pooled")
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        compare = localreview.patch_id

        def reopened(folder, diff):
            selfmark.mark(self.config, "api", 199, "f2", "", by_hand=True)
            return compare(folder, diff)
        new = self.push()
        with mock.patch.object(localreview, "patch_id", side_effect=reopened):
            self.assertEqual(localreview.news(self.config, self.repo, 199, new), "pushed")
        self.assertEqual(self.record()["head"], self.head, "not carried over with f2 open")

    def test_a_verdict_on_your_sessions_answer_after_the_read_is_an_answer(self):
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        code, said, _ = settlefinding.record_verdict(self.config, "api", 199, "f2", "round", [
            "The pool does not close it", "The pool closes it"], now=T0)
        self.assertEqual(code, 0, said)
        self.assertEqual(self.unanswered(), [], "a round is the review's word on f2 after the read")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, self.push()))

    def test_an_agreed_fix_is_no_answer_until_the_review_marks_it(self):
        """The agreed fix is your session's to build and the review's to read and mark: agreed alone, as on the PR
        where the review stopped before its mark, is a push reviewed again; agreed after "not a problem" too."""
        localreview.read(self.config, "api", 199)
        settlefinding.record_verdict(self.config, "api", 199, "f2", "not a problem", ["The pool closes it"], now=T0)
        self.assertEqual(self.unanswered(), ["f1"], "f2 answered, f1 not marked yet")
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        code, said, _ = settlefinding.record_verdict(self.config, "api", 199, "f2", "agreed", ["close it in a with"],
                                                     now=T0)
        self.assertEqual(code, 0, said)
        self.assertEqual((self.finding("f2")["mark"], self.unanswered()), ("", ["f2"]))
        self.assertEqual(localreview.news(self.config, self.repo, 199, self.push()), "pushed")

    def test_a_finding_gone_to_the_person_needs_no_answer_from_the_review(self):
        code, said, _ = settlefinding.record_verdict(self.config, "api", 199, "f2", "repeated", [
            "The pool does not close it", "The pool closes it"], now=T0)
        self.assertEqual(code, 0, said)
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        self.assertEqual(self.unanswered(), [], "your call: the review answers it no more")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, self.push()))

    def test_a_finding_raised_in_the_work_or_about_the_description_needs_no_more(self):
        self.answer_both()
        self.assertTrue(localreview.add(self.config, "api", 199, "src/db.py", 5, "Unused import.", "drop it")[0])
        record = self.record()
        record["findings"].append({"id": "f4", "where": "description", "problem": "It names the old flag.", "mark": ""})
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        self.assertEqual(self.unanswered(), [], "f3 is the review's word on that work; the work never changes the "
                         "description")
        new = self.push()
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        self.assertEqual(self.record()["head"], new)

    def test_a_finding_raised_in_other_work_read_before_needs_an_answer_again(self):
        self.answer_both()
        self.assertTrue(localreview.add(self.config, "api", 199, "src/db.py", 5, "Unused import.", "drop it")[0])
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3\nimport contextlib\n"))
        git(self.clone, "add", "src")
        localreview.read(self.config, "api", 199)
        self.assertEqual(self.unanswered(), ["f2", "f3"])

    def test_the_read_and_the_reviews_rules_ask_for_an_answer_to_each_open_finding(self):
        _, text = localreview.read(self.config, "api", 199)
        self.assertIn("needs no new review once each open finding has your answer from this read", text)
        self.assertIn("each one still open open --why", text)
        self.assertIn("each one still open open --why", threadreview.RULES)

    def test_a_carried_summary_says_the_head_it_was_written_at(self):
        """The summary said "No test run on this head (last green run d1adc04, same patch)": written at the head read,
        it was carried to a push whose patch the work had changed. It says the head it is of, once; a pass's own
        "same patch" only on git range-diff's "=" for that head."""
        said = "No test run on this head (last green run d1adc04, same patch)"
        record = self.record()
        record["summary"] = said
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        self.answer_both()
        self.assertIsNone(localreview.news(self.config, self.repo, 199, self.push()))
        labelled = f"At {self.head[:7]}, before the push: {said}"
        self.assertEqual(self.record()["summary"], labelled)
        self.assertEqual(localreview.before_the_push(labelled, "b" * 40), labelled, "the head it was written at")
        self.assertIn('of the "same patch" only when git range-diff of that head and this one marks every commit '
                      '"="', selfreview.FINDINGS_FILE)


class ChangedLines(unittest.TestCase):

    def test_added_changed_and_deleted_lines_per_file(self):
        diff = ("diff --git a/a.py b/a.py\n--- a/a.py\n+++ b/a.py\n@@ -3,3 +3,4 @@ def x():\n ctx\n-old\n+new\n+more\n"
                " ctx\n@@ -20,2 +21,1 @@\n ctx\n-gone\ndiff --git a/b.py b/b.py\ndeleted file mode 100644\n--- a/b.py\n"
                "+++ /dev/null\n@@ -1 +0,0 @@\n-all\n")
        self.assertEqual(difflines.changed(diff), {"a.py": [[4, 5], [22, 22]], "b.py": [[1, 1]]})

    def test_a_deleted_file_keeps_its_old_name_on_line_one(self):
        diff = ("diff --git a/x/B.java b/x/B.java\ndeleted file mode 100644\n--- a/x/B.java\n+++ /dev/null\n"
                "@@ -1,2 +0,0 @@\n-one\n-two\n")
        self.assertEqual(difflines.changed(diff), {"x/B.java": [[1, 1]]})


if __name__ == "__main__":
    unittest.main()
