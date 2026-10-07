"""Auto-push (bin/pushfixes.py, bin/fixpush/) and what waits for your call (bin/needsyou.py): once every finding of
your PR's private review is settled, your session is told one command, which commits exactly the change the review read
in one commit and pushes it, never a force push; changes beyond the fixes or a moved branch hold it, and the card says
why; a finding gone to you, or a push only you can clear, is a call: on the card, in the menu bar's count, one
notification each. The maintainer: "I don't want to always manually approve changes with autofix", then "but I need
to see it evidently in UI that something is waiting for my call". No sandbox: temporary folders, git clones of our
own and a bare repo for GitHub, the clock given, GitHub's answer patched."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import autofix  # noqa: E402
import cardread  # noqa: E402
import commentreport  # noqa: E402
import devtell  # noqa: E402
import findingwords  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import pushcarry  # noqa: E402
import pushfixes  # noqa: E402
import pushready  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402
import settlefinding  # noqa: E402
import threadcarry  # noqa: E402
import threadhint  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 7, 9, 30, tzinfo=timezone.utc)
RETRY = "".join(f"retry line {n}\n" for n in range(1, 51))
DB = "".join(f"db line {n}\n" for n in range(1, 21))
PR = {"title": "Retry the upload", "body": "Bounds the retry."}
FINDINGS = [{"file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "with connect() as db:"}]
BRANCH = "feature/abc-12-retry"


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, *args], check=True, capture_output=True, text=True).stdout.strip()


class Base(unittest.TestCase):
    """Your checkout on the PR's branch at the head reviewed, its origin GitHub's address for reads and a bare repo of
    ours for pushes; the private review with f1 and f2; Enable Auto-fix and the PR's own Auto-fix on."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.notes = os.path.join(self.tmp, "notifications.log")
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude"),
                                               "PR_WATCH_NOTIFIER_LOG": self.notes})
        patched.start()
        self.addCleanup(patched.stop)
        rebased = mock.patch.object(pushcarry, "carried", return_value=False)   # it asks GitHub: tests/test_rebase.py
        rebased.start()
        self.addCleanup(rebased.stop)
        self.bare, self.clone = os.path.join(self.tmp, "github.git"), os.path.join(self.tmp, "api")
        git(self.tmp, "init", "-q", "--bare", "-b", "main", self.bare)
        os.makedirs(os.path.join(self.clone, "src"))
        git(self.tmp, "init", "-q", "-b", "main", self.clone)
        for key, value in (("user.name", "t"), ("user.email", "t@t"), ("commit.gpgsign", "false"),
                           (f"url.{self.bare}.pushInsteadOf", "https://github.com/acme/api.git")):
            git(self.clone, "config", key, value)
        git(self.clone, "remote", "add", "origin", "https://github.com/acme/api.git")
        self.write("src/retry.py", RETRY)
        self.write("src/db.py", DB)
        git(self.clone, "add", ".")
        git(self.clone, "commit", "-q", "-m", "base")
        git(self.clone, "checkout", "-q", "-b", BRANCH)
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "while True: retry()\n"))
        git(self.clone, "commit", "-q", "-am", "the PR")
        git(self.clone, "push", "-q", "origin", "main", BRANCH)
        self.head = git(self.clone, "rev-parse", "HEAD")
        self.github = {"state": "open", "head": {"sha": self.head, "repo": {"full_name": "acme/api"}}}   # GitHub's PR
        answer = mock.patch.object(prwatch, "gh", side_effect=lambda host, *args, **kw: self.github)
        answer.start()
        self.addCleanup(answer.stop)
        self.repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me", "folder": self.clone}
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [self.repo], "session_list": True, "title": "PR Watch", "auto_fix": {"on": True},
                       "notifications": True, "working_hours": {"on": False}}
        os.makedirs(selfreview.folder(self.config, "api"))
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": self.head, "text": selfreview.text_hash(PR), "branch": BRANCH,
                            "title": PR["title"]})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": self.head, "summary": "one line", "findings": FINDINGS, "fixed": []})
        code, message = selfreview.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, message)
        autofix.put(self.config, "api", 199, True, "test")
        prwatch.write_json(cardread.path(self.config), {"fetchedAt": None, "repos": {"api": {   # the last check's cards
            "prs": [], "mine": [{"number": 199, "head": self.head, "title": PR["title"]}]}}})

    def write(self, path, text):
        with open(os.path.join(self.clone, path), "w") as out:
            out.write(text)

    def record(self):
        return selfreview.read(self.config, "api", 199)

    def settle_all(self):
        """Your session fixed f1 and staged it, the review read it and marked it, and agreed f2 is not a problem."""
        settle.settle(self.config["state_dir"], "api", 199, "f1", "agreed", ["at most 3 tries"], T0)
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(self.clone, "add", "src")
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        ok, message = selfmark.mark(self.config, "api", 199, "f1", selfreview.LOCALLY, "bounded")
        self.assertTrue(ok, message)
        code, said, _ = settlefinding.record_verdict(self.config, "api", 199, "f2", "not a problem",
                                                     ["the pool closes it"], now=T0)
        self.assertEqual(code, 0, said)

    def on_github(self):
        return git(self.bare, "rev-parse", f"refs/heads/{BRANCH}")

    def notified(self):
        try:
            with open(self.notes) as log:
                return [json.loads(line)["text"] for line in log if line.strip()]
        except OSError:
            return []


class ThePush(Base):

    def test_all_settled_is_one_commit_of_exactly_the_agreed_change_and_one_push(self):
        self.settle_all()
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual(code, 0, said)
        sha = git(self.clone, "rev-parse", "HEAD")
        self.assertEqual(said, f"api #199: pushed {sha[:7]} to {BRANCH} · fixes f1")
        self.assertEqual(self.on_github(), sha, "a plain push to the PR's branch")
        self.assertEqual(git(self.clone, "rev-parse", f"{sha}^"), self.head, "one commit on the head reviewed")
        self.assertEqual(git(self.clone, "diff", "--name-only", self.head, sha), "src/retry.py")
        self.assertEqual(git(self.clone, "log", "-1", "--format=%B", sha),
                         "ABC-12 Review fixes: f1\n\nf1: at most 3 tries")
        self.assertEqual(git(self.clone, "status", "--porcelain"), "", "nothing left behind")
        entry = fixpush.of(self.config["state_dir"], "api", 199)["pushed"]
        self.assertEqual((entry["sha"], entry["ids"], entry["from"]), (sha, ["f1"], self.head))
        record = self.record()
        self.assertEqual((record["head"], record["carried"]["local"]), (sha, True), "reviewed before the push")
        self.assertEqual(next(item for item in record["findings"] if item["id"] == "f1")["mark"], "done")
        card = pushfixes.card(self.config, "api", 199, record, sha)
        self.assertEqual(card["line"], {"text": f"pushed {sha[:7]} · fixes f1", "needs": False})

    def test_one_push_per_round(self):
        self.settle_all()
        self.assertEqual(pushfixes.run(self.config, "api", 199, now=T0)[0], 0)
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual(code, 1)
        self.assertIn("not pushed: the review has not read the local work", said)

    def test_changes_beyond_the_fixes_hold_it_and_need_your_call(self):
        self.settle_all()
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3, a change of mine\n"))
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual(code, 1)
        self.assertIn("not pushed: changes the review did not read are in src/db.py", said)
        self.assertEqual(self.on_github(), self.head, "nothing pushed")
        self.assertEqual(git(self.clone, "rev-parse", "HEAD"), self.head, "nothing committed")
        self.assertIn("db line 3, a change of mine", open(os.path.join(self.clone, "src/db.py")).read())
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        line = card["line"]
        self.assertFalse(card["ready"], "held: the card's first line does not say your session pushes it")
        self.assertTrue(line["needs"])
        self.assertTrue(line["text"].startswith("not pushed: changes the review did not read are in src/db.py"))
        calls = needsyou.of(self.config, "api", 199)
        self.assertEqual([call["text"] for call in calls], [line["text"]])
        self.assertEqual(needsyou.count(self.config), 1, "the menu bar's count")
        pushed = {"number": 199, "head": "8" * 40, "title": "pushed since"}   # another size: the cards are read again
        prwatch.write_json(cardread.path(self.config), {"fetchedAt": None, "repos": {"api": {"prs": [], "mine": [pushed]}}})
        self.assertEqual(needsyou.count(self.config), 0, "a push since: the review is of an older head, as on the card")
        self.assertEqual(len(self.notified()), 1)
        self.assertTrue(self.notified()[0].startswith("api #199 needs your call: not pushed: changes"))

    def test_a_branch_moved_on_github_holds_it_and_the_next_review_reads_it(self):
        self.settle_all()
        self.github["head"]["sha"] = "9" * 40
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual((code, said), (1, f"api #199: not pushed: {pushfixes.MOVED_WHY}"))
        self.assertEqual(git(self.clone, "rev-parse", "HEAD"), self.head)
        self.assertFalse(pushfixes.card(self.config, "api", 199, self.record(), self.head)["line"]["needs"])
        self.assertEqual(needsyou.of(self.config, "api", 199), [], "it waits: nothing for you to decide")
        self.assertEqual(self.notified(), [])

    def test_a_merged_pr_or_a_fork_s_branch_is_never_pushed_to(self):
        self.settle_all()
        self.github["state"] = "closed"
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual((code, said),
                         (1, "api #199: not pushed: the PR is closed on GitHub: there is nothing to push to"))
        self.github.update(state="open", head={"sha": self.head, "repo": {"full_name": "someone/api"}})
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual((code, said), (1, "api #199: not pushed: the PR's branch is in a fork: the push is yours"))
        self.assertEqual((self.on_github(), git(self.clone, "rev-parse", "HEAD")), (self.head, self.head))

    def test_a_push_git_refuses_leaves_the_checkout_as_it_was(self):
        """GitHub's answer was old: the push is refused (never forced), the commit undone, the fix staged again."""
        self.settle_all()
        other = os.path.join(self.tmp, "other")
        git(self.tmp, "clone", "-q", "-b", BRANCH, self.bare, other)
        with open(os.path.join(other, "NOTES"), "w") as out:
            out.write("someone else\n")
        git(other, "add", "NOTES")
        git(other, "-c", "user.name=o", "-c", "user.email=o@o", "-c", "commit.gpgsign=false", "commit", "-q", "-m",
            "theirs")
        git(other, "push", "-q", "origin", BRANCH)
        moved = self.on_github()
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual((code, said), (1, f"api #199: not pushed: {pushfixes.MOVED_WHY}"))
        self.assertEqual(self.on_github(), moved, "their commit stays")
        self.assertEqual(git(self.clone, "rev-parse", "HEAD"), self.head, "the commit undone")
        self.assertEqual(git(self.clone, "diff", "--cached", "--name-only"), "src/retry.py", "the fix staged again")

    def test_a_finding_gone_to_you_blocks_the_push_and_is_your_call(self):
        settle.settle(self.config["state_dir"], "api", 199, "f1", "agreed", ["at most 3 tries"], T0)
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(self.clone, "add", "src")
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", selfreview.LOCALLY)
        code, said, _ = settlefinding.record_verdict(self.config, "api", 199, "f2", "repeated",
                                                     ["Close it here", "The pool closes it"], now=T0)
        self.assertEqual(code, 0, said)
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual((code, said), (1, "api #199: not pushed: f2 waits for your call on the My PRs card"))
        self.assertEqual(self.on_github(), self.head)
        self.assertEqual([call["id"] for call in needsyou.of(self.config, "api", 199)], ["f2"])
        self.assertEqual(self.notified(), ["api #199 needs your call: f2: a position repeated"])
        needsyou.announce(self.config, "api", 199)
        self.assertEqual(len(self.notified()), 1, "one notification per call, never again")

    def test_auto_push_off_leaves_the_fixes_staged_for_you(self):
        logged = []
        self.assertTrue(fixpush.put(self.config["state_dir"], "api", 199, False, "test", logged.append))
        self.assertEqual(logged, ["config changed: auto_push of api #199: true → false (test)"])
        self.settle_all()
        self.assertFalse(pushfixes.offer(self.config, "api", 199, T0))
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual(code, 1)
        self.assertIn("its Auto-fix or its Auto-push is off", said)
        self.assertEqual(git(self.clone, "diff", "--cached", "--name-only"), "src/retry.py")
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        self.assertEqual((card["on"], card["ready"]), (False, False))

    def test_enable_auto_push_off_keeps_the_fixes_staged_and_push_fixes_refuses(self):
        """Item: "Push by itself is Auto-push, with Enable Auto-push next to the My PRs title." Off, with the PR's own
        Auto-push on: your session is not told, push-fixes refuses and says where to turn it on, the fixes stay
        staged ("all agreed · ready to push") and the card shows no Auto-push."""
        self.settle_all()
        self.config["auto_push"] = {"on": False}
        self.assertFalse(pushfixes.offer(self.config, "api", 199, T0))
        self.assertEqual([one for one in thread.of(self.config["state_dir"], "api", 199).get("log") or []
                          if one["kind"] == thread.PUSH], [], "your session is not told to push")
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual((code, said), (1, "api #199: not pushed: Enable Auto-push is off, next to the My PRs title, "
                                           "so the push is your user's"))
        self.assertEqual(git(self.clone, "diff", "--cached", "--name-only"), "src/retry.py", "still staged")
        self.assertEqual(self.on_github(), self.head, "nothing pushed")
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        self.assertEqual((card["on"], card["ready"]), (None, False), "no switch on the card")
        debates = settle.card(self.record()["findings"], settle.of(self.config["state_dir"], "api", 199))
        self.assertEqual(pushfixes.top(debates, card)["top"], "all agreed · ready to push")
        self.assertFalse(pushfixes.active(self.config, "api", 199), "the hook and the threads say your push")

    def test_a_push_refused_while_enable_auto_push_was_off_is_told_again_once_it_is_on(self):
        self.settle_all()
        self.assertTrue(pushfixes.offer(self.config, "api", 199, T0))
        self.config["auto_push"] = {"on": False}
        self.assertEqual(pushfixes.run(self.config, "api", 199, now=T0)[0], 1)
        self.config["auto_push"] = {"on": True}
        self.assertTrue(pushfixes.offer(self.config, "api", 199, T0), "your session is told the command again")
        self.assertFalse(pushfixes.offer(self.config, "api", 199, T0), "once")
        self.assertIs(fixpush.on(self.config["state_dir"], "api", 199), True, "its own Auto-push as it was")

    def test_enable_auto_push_on_again_brings_back_each_pr_s_own(self):
        """Off leaves fixpush.json as it was; on again, a PR whose own Auto-push you turned off shows it off, and one
        left alone shows it on."""
        fixpush.put(self.config["state_dir"], "api", 199, False, "test", lambda line: None)
        kept = fixpush.read(self.config["state_dir"])
        self.config["auto_push"] = {"on": False}
        self.assertIsNone(pushfixes.card(self.config, "api", 199, self.record(), self.head)["on"])
        self.assertEqual(fixpush.read(self.config["state_dir"]), kept, "fixpush.json untouched")
        self.config["auto_push"] = {"on": True}
        self.assertIs(pushfixes.card(self.config, "api", 199, self.record(), self.head)["on"], False, "as you left it")
        fixpush.put(self.config["state_dir"], "api", 199, True, "test", lambda line: None)
        self.config.pop("auto_push")
        self.assertIs(pushfixes.card(self.config, "api", 199, self.record(), self.head)["on"], True, "on by default")

    def test_the_review_s_window_may_not_push(self):
        with mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": "1"}), \
                mock.patch.object(sys, "argv", ["pushfixes.py", "api", "199"]):
            with self.assertRaises(SystemExit) as stopped:
                pushfixes.main()
        self.assertIn("not the review's", str(stopped.exception))


class Comments(Base):
    """Item: "A teammate's comment goes through the same flow as a finding: fixed, your call, Auto-push, a reply to
    post." The maintainer, on a PR whose session fixed two of four comments and asked about two: "why isn't this
    auto-fixing". lena's open comment c5 on src/db.py:9, read by the check."""

    def setUp(self):
        super().setUp()
        folder = os.path.join(self.config["state_dir"], teamcomments.FOLDER)
        os.makedirs(folder, exist_ok=True)
        url = "https://github.com/acme/api/pull/199#discussion_r5"
        with open(os.path.join(folder, "read.json"), "w") as out:
            json.dump({"api#199": {"updatedAt": "2026-10-07T09:00:00Z", "readAt": "2026-10-07T09:00:00Z",
                                   "changesRequested": [], "threads": [{
                                       "id": "T5", "path": "src/db.py", "line": 9, "outdated": False, "url": url,
                                       "by": "lena", "answered": False, "comments": [{
                                           "id": 5, "by": "lena", "at": "2026-10-07T09:00:00Z", "url": url,
                                           "text": "The connection leaks here too.", "mine": False}]}]}}, out)

    def test_auto_push_waits_for_the_comment_then_pushes_its_fix_with_the_findings(self):
        self.settle_all()
        self.assertEqual(pushfixes.run(self.config, "api", 199, now=T0),
                         (1, "api #199: not pushed: c5 waits for your session's word"))
        self.write("src/db.py", DB.replace("db line 9\n", "with connect() as db:\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)   # after the review's read in settle_all()
        code, said = commentreport.report(self.config, "api", 199, "c5", "fixed", "closes the connection",
                                          reply="Closed it with a with block.", now=later)
        self.assertEqual((code, said), (0, "c5: fixed, staged · on its My PRs card; the review reads your local work "
                                           "again; your reply waits there for your user's Post"))
        [told] = [one for one in thread.of(self.config["state_dir"], "api", 199)["log"] if one["to"] == thread.REVIEW]
        self.assertTrue(told["text"].startswith("fixed locally c5, lena's comment on GitHub at src/db.py:9"), told)
        self.assertEqual(pushfixes.run(self.config, "api", 199, now=T0),
                         (1, "api #199: not pushed: c5 waits for the review to read the fix"))
        with mock.patch.object(prwatch, "clock", return_value=later + timedelta(minutes=1)):
            code, text = localreview.read(self.config, "api", 199)   # the review reads the local work again
        self.assertEqual(code, 0, text)
        code, said = pushfixes.run(self.config, "api", 199, now=T0)
        self.assertEqual(code, 0, said)
        sha = git(self.clone, "rev-parse", "HEAD")
        self.assertEqual(said, f"api #199: pushed {sha[:7]} to {BRANCH} · fixes f1, c5")
        self.assertEqual(git(self.clone, "diff", "--name-only", self.head, sha), "src/db.py\nsrc/retry.py")
        self.assertEqual(git(self.clone, "log", "-1", "--format=%B", sha),
                         "ABC-12 Review fixes: f1, c5\n\nf1: at most 3 tries\nc5: lena at src/db.py:9: closes the "
                         "connection")
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertEqual((shown["said"]["state"], shown["said"]["pushed"], shown["answered"]), ("fixed", sha, False),
                         "pushed; its reply still waits for your Post")

    def test_a_comment_left_to_you_is_a_call_and_holds_the_push(self):
        self.settle_all()
        code, said = commentreport.report(self.config, "api", 199, "c5", "your call", "it asks for a new pool")
        self.assertEqual((code, said), (0, "c5: your user's call · on its My PRs card, as needs your call"))
        self.assertEqual(pushfixes.run(self.config, "api", 199, now=T0),
                         (1, "api #199: not pushed: c5 waits for your call on the My PRs card"))
        self.assertEqual([call["id"] for call in needsyou.of(self.config, "api", 199)], ["c5"])
        self.assertEqual([call["id"] for call in needsyou.of(self.config, "api", 199, current=False)], ["c5"],
                         "a comment's call counts also while the private review is of an older head")
        self.assertEqual(self.notified(), ["api #199 needs your call: c5 from lena: it asks for a new pool"])
        self.assertEqual(needsyou.count(self.config), 1, "the menu bar's count")
        self.assertEqual([one for one in thread.of(self.config["state_dir"], "api", 199).get("log") or []
                          if one["to"] == thread.REVIEW], [], "nothing for the review to read")

    def test_the_command_refuses_what_it_does_not_know(self):
        for args, why in ((("c9", "fixed", "x"), "api #199: no open teammate's comment c9; its open ones: c5"),
                          (("c5", "done", "x"), "say 'fixed', 'your call', 'not changed', not 'done'"),
                          (("c5", "fixed", "  "), "say why, in one line")):
            self.assertEqual(commentreport.report(self.config, "api", 199, *args), (1, why))
        self.assertEqual(teamcomments.words(self.config["state_dir"]), {})

    def test_the_reviews_window_may_not_say_it_and_a_reply_needs_its_text(self):
        script = os.path.join(REPO, "bin", "commentreport.py")
        run = lambda *args, **env: subprocess.run([sys.executable, "-B", script, *args], capture_output=True,  # noqa: E731
                                                  text=True, env=dict(os.environ, **env))
        done = run("api", "199", "c5", "fixed", "why", "--reply")
        self.assertEqual(done.returncode, 1)
        self.assertIn("commentreport.py <repo> <pr> <c-id>", done.stderr, "--reply with no text: the usage")
        done = run("api", "199", "c5", "fixed", "why", PR_WATCH_BACKGROUND="1")
        self.assertEqual((done.returncode, done.stderr.strip()), (1, "pr-watch: the word on a teammate's comment is the "
                                                                     "session's on the PR's branch, not the review's"))


class TheOffer(Base):

    def test_all_settled_your_session_is_told_the_one_command_once(self):
        self.settle_all()
        self.assertTrue(pushfixes.offer(self.config, "api", 199, T0))
        self.assertFalse(pushfixes.offer(self.config, "api", 199, T0), "once per work read")
        told = [one for one in thread.of(self.config["state_dir"], "api", 199)["log"] if one["kind"] == thread.PUSH]
        self.assertEqual(len(told), 1)
        self.assertEqual((told[0]["to"], told[0]["ids"]), (thread.YOU, ["f1"]))
        self.assertIn("push-fixes api 199", told[0]["text"])
        self.assertIn("never a force push", told[0]["text"])
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        self.assertEqual((card["on"], card["ready"]), (True, True))
        debates = settle.card(self.record()["findings"], settle.of(self.config["state_dir"], "api", 199))
        self.assertEqual(debates["top"], "all agreed · ready to push")
        self.assertEqual(pushfixes.top(debates, card)["top"], "all agreed · your session pushes it")
        self.assertEqual(pushfixes.top(debates, dict(card, ready=False))["top"], "all agreed · ready to push",
                         "off, or held: the push is yours")

    def test_the_threads_turn_offers_it(self):
        self.settle_all()
        threadcarry.due(self.config, T0, start=lambda *args: None, found=[])
        self.assertEqual([one["kind"] for one in thread.of(self.config["state_dir"], "api", 199)["log"]
                          if one["kind"] == thread.PUSH], [thread.PUSH])

    def test_a_hold_in_your_checkout_cleared_tells_your_session_again(self):
        self.settle_all()
        self.assertTrue(pushfixes.offer(self.config, "api", 199, T0))
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3, a change of mine\n"))
        self.assertEqual(pushfixes.run(self.config, "api", 199, now=T0)[0], 1)
        self.assertFalse(pushfixes.offer(self.config, "api", 199, T0), "still in the way: nothing again")
        self.write("src/db.py", DB)                       # you put your change away
        self.assertTrue(pushfixes.offer(self.config, "api", 199, T0), "clear: your session is told again")
        self.assertIsNone(pushfixes.held_now(self.config, "api", 199, self.record()))
        self.assertEqual(needsyou.of(self.config, "api", 199), [], "nothing waits for your call any more")

    def test_auto_push_turned_on_again_tells_your_session_again(self):
        self.settle_all()
        self.assertTrue(pushfixes.offer(self.config, "api", 199, T0))
        fixpush.put(self.config["state_dir"], "api", 199, False, "test", lambda line: None)
        fixpush.put(self.config["state_dir"], "api", 199, True, "test", lambda line: None)
        self.assertTrue(pushfixes.offer(self.config, "api", 199, T0))

    def test_a_session_without_messaging_hears_the_push_from_the_hook_once(self):
        self.settle_all()
        presence = mock.patch("presence.messaging", return_value=False)   # not this Mac's sessions
        presence.start()
        self.addCleanup(presence.stop)
        heard = threadhint.line(self.config, "s9", self.clone, now=T0)
        self.assertIn("push-fixes api 199", heard)
        self.assertTrue(heard.endswith(threadhint.FROM))
        self.assertEqual(threadhint.line(self.config, "s9", self.clone, now=T0), "", "once per work read")

    def test_the_hook_s_findings_say_who_pushes(self):
        with mock.patch("presence.messaging", return_value=False):
            heard = threadhint.line(self.config, "s9", self.clone, now=T0)
        self.assertIn("f1 · src/retry.py:42", heard)
        self.assertIn("pr-watch tells you the one command", heard)
        self.assertNotIn("never commit, never push", heard)

    def test_nothing_is_offered_while_something_is_open(self):
        settle.settle(self.config["state_dir"], "api", 199, "f1", "agreed", ["at most 3 tries"], T0)
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(self.clone, "add", "src")
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", selfreview.LOCALLY)
        self.assertFalse(pushfixes.offer(self.config, "api", 199, T0), "f2 is still open")
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()), ([], "f2 still open"))


class Words(unittest.TestCase):

    def test_your_session_hears_who_pushes(self):
        self.assertTrue(findingwords.ask(True).endswith("never commit, never push."))
        self.assertIn("pr-watch tells you the one command", findingwords.ask(True, push=True))
        self.assertNotIn("never commit, never push", findingwords.ask(True, push=True))
        self.assertEqual(findingwords.ask(False, push=True), findingwords.ASK[False], "Auto-fix off: nothing is fixed")
        text = devtell.first("api", 199, {"head": "1" * 40, "findings": [{"id": "f1", "problem": "x", "mark": ""}]},
                             BRANCH, True, push=True)
        self.assertIn("pr-watch tells you the one command", text)

    def test_the_commit_message_names_the_ticket_and_each_fix(self):
        self.assertEqual(fixpush.message("ABC-12", [("f1", "at most 3 tries"), ("f3", "x" * 100)]),
                         "ABC-12 Review fixes: f1, f3\n\nf1: at most 3 tries\nf3: " + "x" * 71 + "…")
        self.assertEqual(fixpush.message("", [("f1", "a\nb")]), "Review fixes: f1\n\nf1: a")

    def test_the_switch_is_on_by_default_and_explained(self):
        import switchhelp
        self.assertIn("pr_auto_push", switchhelp.words())
        self.assertTrue(switchhelp.words()["pr_auto_push"]["text"].endswith("On by default."))
        self.assertEqual(switchhelp.words()["pr_auto_push"]["name"], "Auto-push for this PR")

    def test_enable_auto_push_is_on_by_default_explained_and_flipped_like_the_others(self):
        import setup
        import switches
        import switchhelp
        self.assertEqual([fixpush.enabled(config) for config in ({}, {"auto_push": {}}, {"auto_push": {"on": True}},
                                                                 {"auto_push": {"on": False}})],
                         [True, True, True, False], "on unless turned off")
        self.assertEqual(prwatch.DEFAULTS["auto_push"], {"on": True})
        help_words = switchhelp.words()["auto_push"]
        self.assertEqual(help_words["name"], "Enable Auto-push")
        self.assertTrue(help_words["text"].endswith("On by default."))
        raw = {}
        self.assertEqual(switches.flip(raw, "set-auto-push", False), "Enable Auto-push off")
        self.assertEqual(raw, {"auto_push": {"on": False}})
        self.assertTrue(switches.flip(raw, "set-auto-push", True).startswith("Enable Auto-push on: "))
        with self.assertRaises(SystemExit):
            switches.flip(raw, "set-auto-push", False, "api")                # no switch per repo
        base = {"me": "octo", "repos": []}
        self.assertEqual([setup.validate(dict(base, **more), remote=False)[1]["auto_push"]
                          for more in ({}, {"auto_push": {"on": False}}, {"auto_push": {"on": True}})],
                         [{"on": True}, {"on": False}, {"on": True}], "Settings' Save keeps it, on by default")

    def test_no_push_by_itself_left_in_the_page_the_help_or_the_tour(self):
        import switchhelp
        sources = ["dashboard/index.html", "dashboard/ui/autofix/autofix.js", "bin/switchhelp.py",
                   "docs/using/my-prs/README.md", "README.md"]
        for path in sources:
            with open(os.path.join(REPO, path), encoding="utf-8") as source, self.subTest(path=path):
                self.assertNotIn("push by itself", source.read().lower())
        self.assertNotIn("push by itself", json.dumps(switchhelp.words()).lower())


if __name__ == "__main__":
    unittest.main()
