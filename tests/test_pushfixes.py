"""Auto-push (bin/pushfixes.py, bin/pushseen.py, bin/postreplies.py, bin/fixpush/) and what waits for your call
(bin/needsyou.py): once every finding of your PR's private review is settled, your session is told to push the fixes
folded into the PR's one commit, force-pushed with a lease; pr-watch never commits or pushes. A push whose change
over the head reviewed is the change the review read counts as reviewed, a folded commit force-pushed too; any other
is a recheck. After that push your session posts its replies to the comments it fixed and settles their threads by
its own rules. Changes beyond the fixes hold the word to your session, and the card says why; a finding gone to
you, or a hold only you can clear, is a call: on the card, in the menu bar's count, one notification each. The
maintainer: "auto-push follows dev session convention on pushing", then, on the Post button: "why doesn't it auto
reply? do we need another toggle?". No sandbox: temporary folders, git clones of our own and a bare repo for GitHub,
the clock given, GitHub's answer faked."""
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from datetime import datetime, timedelta, timezone
from types import SimpleNamespace
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
from myprs import api as myprs  # noqa: E402
import cardread  # noqa: E402
import commentreport  # noqa: E402
import devhands  # noqa: E402
import devtell  # noqa: E402
from myprs import findingwords  # noqa: E402
import fixplace  # noqa: E402
import handchange  # noqa: E402
import threadreview  # noqa: E402
import localreview  # noqa: E402
import mergefacts  # noqa: E402
import needsyou  # noqa: E402
import postreplies  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import pushready  # noqa: E402
import pushseen  # noqa: E402
from myprs.api import selfcarry  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402
import settlefinding  # noqa: E402
import threadcarry  # noqa: E402
import threadhint  # noqa: E402
import threadreply  # noqa: E402
from core.host import Host  # noqa: E402
from apppush import api as apppush  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from guard import api as guard  # noqa: E402
from handed import api as handed  # noqa: E402
from rebase import steps  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from teamcomments import fresh  # noqa: E402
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
    ours for pushes; the private review with f1 and f2; Enable Auto-fix and the PR's own Auto-fix on; each reply to the
    review handed to it at once."""

    def setUp(self):
        say = thread.say

        def say_and_hand_over(state_dir, repo_name, number, sender, to, *rest, **named):
            said = say(state_dir, repo_name, number, sender, to, *rest, **named)
            if to == thread.REVIEW:   # a reply to the review reaches it as it is said (bin/localreview.py's sent())
                thread.given(state_dir, repo_name, number, thread.REVIEW, len(thread.of(state_dir, repo_name, number)["log"]))
            return said
        handing = mock.patch.object(thread, "say", say_and_hand_over)
        handing.start()
        self.addCleanup(handing.stop)
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.notes = os.path.join(self.tmp, "notifications.log")
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude"),
                                               "PR_WATCH_NOTIFIER_LOG": self.notes})
        patched.start()
        self.addCleanup(patched.stop)
        rebased = mock.patch.object(selfcarry, "carried", return_value=False)   # it asks GitHub: tests/test_rebase.py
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
        git(self.clone, "commit", "-q", "-am", "ABC-12 Retry the upload")
        git(self.clone, "push", "-q", "origin", "main", BRANCH)
        self.head = git(self.clone, "rev-parse", "HEAD")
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
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        prwatch.write_json(cardread.path(self.config), {"fetchedAt": None, "repos": {"api": {   # the last check's cards
            "prs": [], "mine": [{"number": 199, "head": self.head, "title": PR["title"]}]}}})

    def write(self, path, text):
        with open(os.path.join(self.clone, path), "w") as out:
            out.write(text)

    def record(self):
        return selfreview.read(self.config, "api", 199)

    def name_the_fix(self):
        """Your session's reply on f1 run in your checkout: the folder of its fix, the only one the review reads."""
        code, said = threadreply.reply(self.config, "api", 199, "f1", "fixed locally, staged", thread.YOU,
                                       here=self.clone)
        self.assertEqual(code, 0, said)

    def settle_all(self):
        """Your session fixed f1 and staged it, the review read it and marked it, and agreed f2 is not a problem."""
        settle.settle(self.config["state_dir"], "api", 199, "f1", "agreed", ["at most 3 tries"], T0)
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(self.clone, "add", "src")
        self.name_the_fix()
        self.before_the_read()
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        ok, message = selfmark.mark(self.config, "api", 199, "f1", selfreview.LOCALLY, "bounded")
        self.assertTrue(ok, message)
        code, said, _ = settlefinding.record_verdict(self.config, "api", 199, "f2", "not a problem",
                                                     ["the pool closes it"], now=T0)
        self.assertEqual(code, 0, said)

    def before_the_read(self):
        """What a test does between its session's reply and the review's read of it."""

    def said_staged(self):
        """Your session's `fixes-staged` as it is kept (bin/apppush/staged.py), for a test of what comes after it."""
        fixpush.change(self.config["state_dir"], "api", 199, {"staged": {
            "folder": self.clone, "diff": "", "note": "", "at": fixpush.stamp(T0), "session": ""}})

    def pushed_by_pr_watch(self):
        """PR Watch's push of the work the review read, as far as the push seen is concerned (bin/apppush/push.py marks it
        so): the test then pushes the same change itself."""
        fixpush.change(self.config["state_dir"], "api", 199, {"offered": self.record()["local"]["patch"]})

    def folded(self):
        """Your session's own way: the fixes folded into the PR's one commit, force-pushed with a lease. Its sha."""
        git(self.clone, "commit", "-q", "--amend", "--no-edit")
        git(self.clone, "push", "-q", f"--force-with-lease={BRANCH}:{self.head}", "origin", BRANCH)
        return git(self.clone, "rev-parse", "HEAD")

    def on_top(self):
        """Another session's way: a new commit on top, a plain push. Its sha."""
        git(self.clone, "commit", "-q", "-m", "ABC-12 Bound the retry")
        git(self.clone, "push", "-q", "origin", BRANCH)
        return git(self.clone, "rev-parse", "HEAD")

    def seen(self, sha):
        """The watcher, or the card's read, sees the PR at `sha`."""
        return localreview.landed(self.config, self.repo, 199, sha)

    def on_github(self):
        return git(self.bare, "rev-parse", f"refs/heads/{BRANCH}")

    def told(self):
        """What Auto-push told your session: the push, then the replies."""
        return [one for one in thread.of(self.config["state_dir"], "api", 199).get("log") or []
                if one["kind"] == thread.PUSH and one["to"] == thread.YOU]

    def notified(self):
        try:
            with open(self.notes) as log:
                return [json.loads(line)["text"] for line in log if line.strip()]
        except OSError:
            return []


class ThePush(Base):

    def test_a_folded_commit_force_pushed_is_reviewed_before_the_push(self):
        self.settle_all()
        self.pushed_by_pr_watch()
        sha = self.folded()
        self.assertEqual(git(self.clone, "rev-parse", f"{sha}^"), git(self.clone, "rev-parse", f"{self.head}^"),
                         "the PR's one commit, amended")
        self.assertTrue(self.seen(sha))
        record = self.record()
        self.assertEqual((record["head"], record["carried"]["local"]), (sha, True), "reviewed before the push")
        self.assertEqual(next(item for item in record["findings"] if item["id"] == "f1")["mark"], "done")
        entry = fixpush.of(self.config["state_dir"], "api", 199)["pushed"]
        self.assertEqual((entry["sha"], entry["ids"], entry["from"]), (sha, ["f1"], self.head))
        card = pushfixes.card(self.config, "api", 199, record, sha)
        self.assertEqual(card["line"], {"text": f"pushed {sha[:7]}", "needs": False, "sha": sha, "ids": ["f1"],
                                         "others": []},
                         "the page names what it fixed in words (dashboard/ui/itemwords/), never the ids")

    def test_the_same_force_push_with_one_more_changed_line_is_a_recheck(self):
        self.settle_all()
        self.pushed_by_pr_watch()
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3, one more change\n"))
        git(self.clone, "add", "src")
        sha = self.folded()
        self.assertFalse(self.seen(sha))
        record = self.record()
        self.assertEqual(record["head"], self.head, "the review stays where it was: the new head is reviewed again")
        self.assertNotIn("local", record, "the read counts for one push")
        self.assertEqual(next(item for item in record["findings"] if item["id"] == "f1")["mark"], selfreview.LOCALLY)
        self.assertNotIn("pushed", fixpush.of(self.config["state_dir"], "api", 199))

    def test_a_new_commit_on_top_is_still_reviewed_before_the_push(self):
        self.settle_all()
        self.pushed_by_pr_watch()
        sha = self.on_top()
        self.assertEqual(git(self.clone, "rev-parse", f"{sha}^"), self.head)
        self.assertTrue(self.seen(sha))
        self.assertEqual(self.record()["head"], sha)
        self.assertEqual(pushfixes.card(self.config, "api", 199, self.record(), sha)["line"]["text"],
                         f"pushed {sha[:7]}")

    def test_a_push_pr_watch_did_not_make_moves_only_the_review(self):
        fixpush.put(self.config["state_dir"], "api", 199, False, "test", lambda line: None)
        self.settle_all()
        self.said_staged()
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        sha = self.folded()                               # your own push, Auto-push off
        self.assertTrue(self.seen(sha), "the review moves with it, as before")
        self.assertNotIn("pushed", fixpush.of(self.config["state_dir"], "api", 199))
        self.assertIsNone(pushfixes.card(self.config, "api", 199, self.record(), sha)["line"])
        self.assertEqual(self.told(), [])

    def test_changes_beyond_the_fixes_hold_it_and_need_your_call(self):
        self.settle_all()
        self.said_staged()
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3, a change of mine\n"))
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(self.told(), [], "your session is told nothing")
        self.assertIn("db line 3, a change of mine", open(os.path.join(self.clone, "src/db.py")).read())
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        line = card["line"]
        self.assertFalse(card["ready"], "held: the card's first line does not say your session pushes it")
        self.assertTrue(line["needs"])
        self.assertTrue(line["text"].startswith("not pushed: changes the review did not read are in src/db.py"))
        calls = needsyou.of(self.config, "api", 199)
        self.assertEqual([call["text"] for call in calls], [line["text"]])
        self.assertEqual(needsyou.count(self.config), 1, "the menu bar's count")
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(len(self.notified()), 1, "one notification, not one per turn")
        self.assertTrue(self.notified()[0].startswith("api #199 needs your call: not pushed: changes"))
        with open(self.notes) as log:                    # a click opens your PR's card on My PRs
            self.assertEqual(json.loads(log.readline())["card"], "my-prs/api/199")
        pushed = {"number": 199, "head": "8" * 40, "title": "pushed since"}   # another size: the cards are read again
        prwatch.write_json(cardread.path(self.config), {"fetchedAt": None, "repos": {"api": {"prs": [], "mine": [pushed]}}})
        self.assertEqual(needsyou.count(self.config), 0, "a push since: the review is of an older head, as on the card")

    def test_a_checkout_on_another_branch_holds_it(self):
        self.settle_all()
        self.said_staged()
        git(self.clone, "checkout", "-q", "-b", "elsewhere")
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        line = pushfixes.card(self.config, "api", 199, self.record(), self.head)["line"]
        folder = os.path.realpath(self.clone)             # git's top folder: on the Mac /private/var/folders/…
        self.assertEqual(line, {"text": f"not pushed: {folder} is not on the PR's branch {BRANCH} any more",
                                "needs": True})

    def test_a_fix_read_from_the_diff_sent_with_the_reply_has_no_checkout_to_hold_it(self):
        """The work came as `reply … --diff` from a copy pr-watch does not know: your checkout is not that work."""
        self.settle_all()
        record = self.record()
        record["local"]["folder"] = localreview.SENT
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        git(self.clone, "checkout", "-q", "-b", "elsewhere")
        self.assertTrue(pushfixes.checked(self.config, "api", 199, self.record(), T0), "nothing of your checkout to hold it")
        self.assertIsNone(pushfixes.held_now(self.config, "api", 199, self.record()))

    def test_a_hold_in_your_checkout_cleared_lets_it_go(self):
        self.settle_all()
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3, a change of mine\n"))
        self.assertFalse(pushfixes.checked(self.config, "api", 199, self.record(), T0))
        self.write("src/db.py", DB)                       # you put your change away
        self.assertTrue(pushfixes.checked(self.config, "api", 199, self.record(), T0), "clear: nothing holds it")
        self.assertIsNone(pushfixes.held_now(self.config, "api", 199, self.record()))
        self.assertEqual(needsyou.of(self.config, "api", 199), [], "nothing waits for your call any more")

    def test_a_commit_of_your_session_since_the_head_reviewed_holds_nothing(self):
        """A session that folds the fixes into the PR's commit itself: a commit since the head reviewed is its own way,
        never "changes the review did not read"."""
        self.settle_all()
        git(self.clone, "commit", "-q", "--amend", "--no-edit")
        self.assertEqual(pushfixes.checked(self.config, "api", 199, self.record(), T0), ["f1"],
                         "the change over the head reviewed is still the one the review read")
        self.assertIsNone(pushfixes.held_now(self.config, "api", 199, self.record()))
        self.assertEqual(needsyou.of(self.config, "api", 199), [])
        self.assertEqual(self.notified(), [])

    def test_a_hold_the_old_command_wrote_clears(self):
        """Before v1.109.0 the old push-fixes held the push after your session was told ("offered" kept, "tree")."""
        self.settle_all()
        record = self.record()
        fixpush.change(self.config["state_dir"], "api", 199, {"offered": record["local"]["patch"], "held": {
            "why": f"{self.clone} has commits since {self.head[:7]}, the head reviewed", "needs": True, "tree": True,
            "patch": record["local"]["patch"], "head": self.head, "at": "2026-10-07T09:00:00Z"}})
        self.assertTrue(pushfixes.checked(self.config, "api", 199, self.record(), T0), "the checkout is clear")
        self.assertIsNone(pushfixes.held_now(self.config, "api", 199, self.record()))
        self.assertEqual(needsyou.of(self.config, "api", 199), [])

    def pushed_after(self, off):
        """PR Watch pushes the work read, then `off` turns a switch off, then it is seen."""
        self.settle_all()
        self.pushed_by_pr_watch()
        off()
        self.assertTrue(self.seen(self.folded()), "the review moves with it, as for any push of the work read")
        self.assertNotIn("pushed", fixpush.of(self.config["state_dir"], "api", 199))
        self.assertEqual(self.told(), [], "no replies to post")

    def test_enable_auto_push_turned_off_between_the_word_and_the_push_keeps_it_yours(self):
        self.pushed_after(lambda: self.config.update(auto_push={"on": False}))

    def test_the_prs_auto_fix_turned_off_between_the_word_and_the_push_keeps_it_yours(self):
        self.pushed_after(lambda: myprs.put_auto_fix(self.config, "api", 199, False, "test"))

    def test_a_finding_gone_to_you_blocks_it_and_is_your_call(self):
        settle.settle(self.config["state_dir"], "api", 199, "f1", "agreed", ["at most 3 tries"], T0)
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(self.clone, "add", "src")
        self.name_the_fix()
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", selfreview.LOCALLY)
        code, said, _ = settlefinding.record_verdict(self.config, "api", 199, "f2", "repeated",
                                                     ["Close it here", "The pool closes it"], now=T0)
        self.assertEqual(code, 0, said)
        self.said_staged()
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()),
                         ([], "f2 waits for your call on the My PRs card"))
        self.assertEqual([call["id"] for call in needsyou.of(self.config, "api", 199)], ["f2"])
        self.assertEqual(self.notified(), ["api #199 needs your call: f2: a position repeated"])
        needsyou.announce(self.config, "api", 199)
        self.assertEqual(len(self.notified()), 1, "one notification per call, never again")

    def test_auto_push_off_leaves_the_fixes_staged_for_you(self):
        logged = []
        self.assertTrue(fixpush.put(self.config["state_dir"], "api", 199, False, "test", logged.append))
        self.assertEqual(logged, ["config changed: auto_push of api #199: true → false (test)"])
        self.settle_all()
        self.said_staged()
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(self.told(), [], "nothing said to any session")
        self.assertEqual(git(self.clone, "diff", "--cached", "--name-only"), "src/retry.py")
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        self.assertEqual((card["on"], card["ready"]), (False, False))

    def test_enable_auto_push_off_keeps_the_fixes_staged_and_tells_nobody(self):
        """Off, with the PR's own Auto-push on: nothing is pushed, the fixes stay staged ("all agreed · ready to push")
        and the card shows no Auto-push."""
        self.settle_all()
        self.config["auto_push"] = {"on": False}
        self.said_staged()
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(self.told(), [], "nothing said to any session")
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        self.assertEqual((card["on"], card["ready"]), (None, False), "no switch on the card")
        debates = settle.card(self.record()["findings"], settle.of(self.config["state_dir"], "api", 199))
        self.assertEqual(pushfixes.top(debates, card)["top"], "all agreed · ready to push")
        self.assertFalse(pushfixes.active(self.config, "api", 199), "the hook and the threads say your push")

    def test_nothing_is_ready_to_push_while_a_comment_or_a_conflict_is_open(self):
        """2026-10-20, #108: "all agreed · ready to push" over 7 open teammate comments."""
        debates = {"findings": {}, "top": "all agreed · ready to push"}
        off = {"ready": False}
        self.assertEqual(pushfixes.top(debates, off)["top"], "all agreed · ready to push")
        self.assertEqual(pushfixes.top(debates, off, 7)["top"], "")
        self.assertEqual(pushfixes.top(debates, {"ready": True}, 7)["top"], "", "PR Watch does not push over them")

    def test_a_pr_with_auto_fix_off_still_shows_its_auto_push_switch_for_the_card_to_grey(self):
        """The card shows both switches always (the maintainer, 2026-10-20); Auto-push greys while its Auto-fix is off."""
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        self.assertIs(card["on"], True, "its own state, on by default, shown while the PR's Auto-fix is off")
        self.assertFalse(pushfixes.active(self.config, "api", 199), "nothing is pushed by itself while Auto-fix is off")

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

    def test_the_push_top_has_every_name_apppush_asks_of_the_top(self):
        """apppush reaches the top only through its Top (bin/apppush/top.py): a name dropped from PushTop would fail
        at the first live push."""
        from apppush.top import Top
        asked = set(Top.__annotations__) | {name for name, one in vars(Top).items()
                                            if callable(one) and not name.startswith("_")}
        self.assertEqual(len(asked), 11, "SENT and the ten functions")
        self.assertEqual([name for name in sorted(asked) if not hasattr(pushfixes.PUSH_TOP, name)], [])

    def test_the_fix_top_has_every_name_fixpush_asks_of_the_top(self):
        """fixpush reaches the top only through its Top (bin/fixpush/top.py): a name dropped from FixTop would fail at
        the first live use."""
        from fixpush.top import Top
        asked = set(Top.__annotations__) | {name for name, one in vars(Top).items()
                                            if callable(one) and not name.startswith("_")}
        self.assertEqual(len(asked), 10, "SENT, LOCALLY and the eight functions")
        self.assertEqual([name for name in sorted(asked) if not hasattr(pushfixes.FIX_TOP, name)], [])

    def test_the_old_push_fixes_command_is_gone(self):
        """It wrote nothing for one release (v1.109.0), then went: the control script has no word left for it
        (pushfixes.py's main() is fixes-staged's command line)."""
        self.assertFalse(hasattr(fixpush, "gone"))
        with open(os.path.join(REPO, "bin", "pr-watch-ctl.sh")) as source:
            self.assertNotIn("push-fixes", source.read())


class NoCommit(Base):
    """2026-10-26, trading #201: a fix to the PR's description has no commit, so no push ever carried its "fixed
    locally" mark and the card said "Fixes not pushed" for ever."""

    def setUp(self):
        super().setUp()
        self.body = os.path.join(self.tmp, "scratchpad", "pr201-body.md")   # the session's description, on this Mac
        os.makedirs(os.path.dirname(self.body))
        with open(self.body, "w") as out:
            out.write("new description\n")

    def read_work_of(self, path, offered=False):
        """f1 fixed and read as in settle_all(), but the read diff is sent with the reply and its only file is `path`
        (a diff names it without its first "/")."""
        self.settle_all()
        record = self.record()
        record["local"].update({"folder": localreview.SENT, "lines": {path.lstrip("/"): [[26, 30]]}})
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        if offered:
            fixpush.change(self.config["state_dir"], "api", 199, {"offered": record["local"]["patch"]})

    def words(self):
        return [one["text"] for one in self.told()]

    def test_a_fix_outside_the_repo_is_done_at_once_and_the_session_is_told_there_is_nothing_to_push(self):
        self.read_work_of(self.body)
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        record = self.record()
        self.assertEqual([item["mark"] for item in record["findings"] if item["id"] == "f1"], ["done"])
        self.assertNotIn("local", record, "no work left to push")
        self.assertEqual(self.words(), [fixpush.nothing_to_push(devtell.ctl("post-replies", "api", 199))])
        self.assertIn("pr-watch-ctl", self.words()[0], "the whole command, not its name")
        self.assertEqual(mergefacts.of({"head": self.head}, record, [], None, False, False)["local"], 0)
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0), "told once")
        self.assertEqual(len(self.told()), 1)

    def test_a_description_file_the_session_has_since_deleted_is_still_outside_the_repo(self):
        """Trading #201 again: the scratchpad was gone when the turn came, so the file test failed and the push word
        went out for a fix that is no commit."""
        self.read_work_of(self.body)
        os.remove(self.body)
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(self.words(), [fixpush.nothing_to_push(devtell.ctl("post-replies", "api", 199))])

    def test_a_push_already_marked_does_not_keep_it_from_settling(self):
        self.read_work_of(self.body, offered=True)
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertNotIn("local", self.record())
        self.assertEqual(len(self.words()), 1)

    def test_a_fix_in_a_file_of_the_repo_is_still_pushed(self):
        """Not settled as nothing to push: it waits for the session's word that the fixes are staged."""
        self.read_work_of("src/retry.py")
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual([item["mark"] for item in self.record()["findings"] if item["id"] == "f1"],
                         [selfreview.LOCALLY])
        self.assertEqual(self.words(), [])

    def test_a_new_folder_of_the_repo_in_a_sent_diff_is_still_pushed(self):
        self.read_work_of("payments/retry.py")
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertIn(selfreview.LOCALLY, [item["mark"] for item in self.record()["findings"]])
        self.assertEqual(self.words(), [])

    def test_a_fix_read_in_a_checkout_is_never_taken_for_one_outside_the_repo(self):
        self.read_work_of(self.body)
        record = self.record()
        record["local"]["folder"] = self.clone
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertIn(selfreview.LOCALLY, [item["mark"] for item in self.record()["findings"]])

    def test_with_auto_push_off_the_findings_are_done_and_nobody_is_told_to_post(self):
        self.read_work_of(self.body)
        self.config["auto_push"] = {"on": False}
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertNotIn("local", self.record())
        self.assertEqual(self.told(), [])


class WithComment(Base):
    """lena's open comment c5 on src/db.py:9, read by the check; GitHub's answers faked (posts keeps what is sent)."""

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
        self.on_github = {"id": "T5", "isResolved": False, "isOutdated": False, "path": "src/db.py", "line": 9,
                          "originalLine": 9, "comments": {"nodes": [{
                              "databaseId": 5, "url": url, "createdAt": "2026-10-07T09:00:00Z",
                              "body": "The connection leaks here too.", "author": {"login": "lena"}}]}}
        self.posts = []
        self.host = Host(clock=lambda: T0, config=lambda: self.config, notify=lambda *args, **kw: None,
                         github=SimpleNamespace(gh=self.gh, gh_text=lambda *args, **kw: ""), log=lambda state_dir, line: None)
        hosted = mock.patch.object(prwatch, "HOST", self.host)   # the push seen reads the threads again through it
        hosted.start()
        self.addCleanup(hosted.stop)

    def gh(self, host, *args, **kw):
        """GitHub: a thread read again before a post (teamcomments/fresh.py) is on_github; a post is kept in posts."""
        if f"query={fresh.QUERY}" in args:
            return {"data": {"node": self.on_github}}
        self.posts.append(args)
        return {}

    def replied_on_github(self):
        """Your session replied to c5 on GitHub by its own rules, after the check's read."""
        self.on_github["comments"]["nodes"].append({
            "databaseId": 6, "url": "https://github.com/acme/api/pull/199#discussion_r6",
            "createdAt": "2026-10-07T10:40:00Z", "body": "Closed it with a with block.", "author": {"login": "me"}})

    def fix_the_comment(self, state="fixed", reply="Closed it with a with block."):
        """Your session's word on c5 (its fix staged with f1's), then the review reads the local work again."""
        self.settle_all()
        self.write("src/db.py", DB.replace("db line 9\n", "with connect() as db:\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)   # after the review's read in settle_all()
        code, said = commentreport.report(self.config, "api", 199, "c5", state, "closes the connection",
                                          reply=reply, now=later)
        self.assertEqual(code, 0, said)
        with mock.patch.object(prwatch, "clock", return_value=later + timedelta(minutes=1)):
            code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)


class Comments(WithComment):
    """Item: "A teammate's comment goes through the same flow as a finding: fixed, your call, Auto-push, a reply to
    post." """

    def test_auto_push_waits_for_the_comment_then_the_push_carries_its_fix_with_the_findings(self):
        self.settle_all()
        self.assertEqual(pushfixes.checked(self.config, "api", 199, self.record(), T0), [])
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()),
                         ([], "c5 waits for your session's word"))
        self.write("src/db.py", DB.replace("db line 9\n", "with connect() as db:\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        code, said = commentreport.report(self.config, "api", 199, "c5", "fixed", "closes the connection",
                                          reply="Closed it with a with block.", now=later)
        self.assertEqual((code, said), (0, "c5: fixed, staged · on its My PRs card; the review reads your local work "
                                           "again; PR Watch posts your reply once it pushed"))
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()),
                         ([], "c5 waits for the review to read the fix"))
        with mock.patch.object(prwatch, "clock", return_value=later + timedelta(minutes=1)):
            code, text = localreview.read(self.config, "api", 199)   # the review reads the local work again
        self.assertEqual(code, 0, text)
        self.assertEqual(pushfixes.checked(self.config, "api", 199, self.record(), T0), ["f1", "c5"])
        self.pushed_by_pr_watch()
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        self.assertEqual(fixpush.of(self.config["state_dir"], "api", 199)["pushed"]["ids"], ["f1", "c5"])
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertEqual((shown["said"]["state"], shown["said"]["pushed"], shown["answered"]), ("fixed", sha, True),
                         "pushed; its reply posted with the push")

    def test_after_the_push_the_replies_are_posted_once_and_your_session_hears_it_as_a_fact(self):
        self.fix_the_comment()
        self.pushed_by_pr_watch()
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        [told] = self.told()
        self.assertEqual(told["ids"], ["c5"])
        self.assertTrue(told["text"].startswith(f"PR Watch pushed {sha[:7]}"), told["text"])
        self.assertIn("posted your replies to c5", told["text"])
        self.assertIn("Now resolve the threads that are fixed, and keep open, with a reply saying why", told["text"])
        self.assertNotIn("post-replies", told["text"], "no command to run: PR Watch posted them")
        localreview.record_at(self.config, self.repo, 199, sha, self.record())   # the card reads it again
        self.assertEqual(len(self.told()), 1, "still once")
        [call] = self.posts
        self.assertIn("thread=T5", call)
        self.assertIn("body=Closed it with a with block.", call)
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertTrue(shown["said"]["posted"])
        self.assertTrue(shown["answered"], "answered at once")
        self.assertEqual(postreplies.run(self.config, "api", 199, host=self.host)[0], 0)
        self.assertEqual(len(self.posts), 1, "posted once")

    def say_fixed_unread(self):
        """c5 said fixed after the review's last read of the local work (none yet), and a push of that work seen."""
        self.write("src/db.py", DB.replace("db line 9\n", "with connect() as db:\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        teamcomments.say(self.config["state_dir"], "api#199", "T5", "fixed", "closes the connection",
                         "Closed it with a with block.", later.strftime(prwatch.STAMP), head=self.head, seen=5)
        fixpush.change(self.config["state_dir"], "api", 199, {"offered": "the-patch-offered-before"})
        sha = self.folded()
        review = {"head": self.head, "local": {"at": (later - timedelta(minutes=10)).strftime(prwatch.STAMP)}}
        self.assertTrue(pushseen.seen(self.config, "api", 199, review, sha, [], now=later))
        return sha, later

    def test_a_comment_said_fixed_after_the_last_read_is_marked_pushed_by_the_push_that_carried_it(self):
        """Seen on team-repo #120: the push carried the fix but its record named other comments, so the reply
        never went up."""
        sha, _ = self.say_fixed_unread()
        state_dir = self.config["state_dir"]
        [shown] = teamcomments.card(state_dir, "api", 199)["threads"]
        self.assertEqual(shown["said"]["pushed"], sha)
        self.assertEqual(teamcomments.replies(state_dir, "api", 199), [], "its reply went up with the push")
        self.assertEqual(len(self.posts), 1)

    def test_a_fixed_word_said_again_after_the_push_keeps_its_reply_due_and_asks_no_push(self):
        sha, later = self.say_fixed_unread()
        state_dir = self.config["state_dir"]
        teamcomments.say(state_dir, "api#199", "T5", "fixed", "closes the connection", "A new draft.",
                         (later + timedelta(minutes=30)).strftime(prwatch.STAMP), head=sha, seen=5)
        self.assertEqual([teamcomments.label(one) for one in teamcomments.replies(state_dir, "api", 199)], ["c5"])
        self.assertNotIn("c5", teamcomments.flow(state_dir, "api", 199, sha)["fixed"])

    def test_a_push_that_is_not_the_offered_work_still_posts_the_replies(self):
        """Seen on team-repo #108: offered at one patch, the session rebased and folded the comment fixes, the review
        read that push (another patch id): the word to post the replies was never sent."""
        self.fix_the_comment()
        fixpush.change(self.config["state_dir"], "api", 199, {"offered": "the-patch-offered-before-the-rebase"})
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        [reply] = self.told()
        self.assertEqual(reply["ids"], ["c5"])
        self.assertEqual(fixpush.of(self.config["state_dir"], "api", 199)["pushed"]["sha"], sha)

    def test_a_push_pr_watch_did_not_make_that_the_review_read_still_posts_the_replies(self):
        """Seen on orders#167: the fixes were pushed by hand, the review read that push, and the drafted replies
        were never posted: only PR Watch's own push (offered) did."""
        self.fix_the_comment()
        self.assertNotIn("offered", fixpush.of(self.config["state_dir"], "api", 199))
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        [reply] = self.told()
        self.assertEqual(reply["ids"], ["c5"])
        [call] = self.posts
        self.assertIn("body=Closed it with a with block.", call)
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertEqual((shown["said"]["pushed"], shown["answered"]), (sha, True))

    def test_a_fixed_word_on_a_head_the_pr_has_since_left_posts_after_a_push_the_review_read(self):
        """Seen on orders#167: the word was said on 31439e2, PR Watch rebased, then the push: no head matched."""
        self.fix_the_comment()
        teamcomments.say(self.config["state_dir"], "api#199", "T5", "fixed", "closes the connection",
                         "Closed it with a with block.", (datetime.now(timezone.utc) + timedelta(minutes=1)).strftime(
                             prwatch.STAMP), head="31439e2", seen=5)
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        self.assertEqual(len(self.posts), 1)

    def test_a_push_the_review_did_not_carry_still_marks_the_fixed_comment_pushed_and_its_reply_posts(self):
        """Seen on team-repo #118: the push had one more change than the review read, so the review queued again,
        the word stayed unpushed and post-replies said "none drafted"."""
        self.fix_the_comment()
        self.pushed_by_pr_watch()
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3, one more change\n"))
        git(self.clone, "add", "src")
        sha = self.folded()
        self.assertFalse(self.seen(sha), "the review did not carry this push")
        self.assertEqual(localreview.news(self.config, self.repo, 199, sha), "pushed")
        [reply] = self.told()
        self.assertEqual(reply["ids"], ["c5"])
        self.assertEqual(localreview.news(self.config, self.repo, 199, sha), None, "once per head")
        self.assertEqual(len(self.told()), 1)
        self.assertEqual(len(self.posts), 1, "posted with the push")
        self.assertEqual(postreplies.run(self.config, "api", 199, host=self.host)[0], 0)
        self.assertEqual(len(self.posts), 1)

    def test_a_push_not_asked_for_and_not_carried_marks_nothing(self):
        self.fix_the_comment()
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3, one more change\n"))
        git(self.clone, "add", "src")
        sha = self.folded()
        self.assertEqual(localreview.news(self.config, self.repo, 199, sha), "pushed")
        self.assertEqual(self.told(), [])

    def test_a_reply_your_session_posted_before_the_push_was_seen_is_not_posted_again(self):
        """The session replied on GitHub itself before pr-watch saw the push: each thread is read again first, so the
        comments still with no reply of yours are the only ones posted and named, here none."""
        self.fix_the_comment()
        self.pushed_by_pr_watch()
        self.replied_on_github()
        self.assertTrue(self.seen(self.folded()))
        self.assertEqual(self.told(), [], "nothing left to post")
        self.assertEqual(self.posts, [], "not posted twice")
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertEqual((shown["said"]["state"], shown["answered"]), ("fixed", True))
        self.assertEqual(postreplies.run(self.config, "api", 199, host=self.host),
                         (0, "api #199: no reply to post: none drafted to a comment a push of yours fixed"))
        self.assertEqual(self.posts, [])

    def test_with_post_every_reply_off_a_not_changed_reply_keeps_post(self):
        self.config["post_every_reply"] = {"on": False}
        self.settle_all()
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        code, said = commentreport.report(self.config, "api", 199, "c5", "not changed", "the pool closes it",
                                          reply="The pool closes it, so it stays.", now=later)
        self.assertEqual(code, 0, said)
        self.pushed_by_pr_watch()
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        self.assertEqual(self.told(), [], "not in a message")
        self.assertEqual(postreplies.run(self.config, "api", 199, host=self.host),
                         (0, "api #199: no reply to post: none drafted to a comment a push of yours fixed"))
        self.assertEqual(self.posts, [])
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertNotIn("posted", shown["said"], "it waits for your Post")

    def test_a_not_changed_reply_posts_itself_after_the_push_and_merge_waits_for_lena(self):
        """Item: "A reply that changes nothing posts itself after the push, and Merge waits for that teammate". Post
        every reply on (its default): f1's fix waits for the push, so the reply goes up with the fixes' after it."""
        self.settle_all()
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        code, said = commentreport.report(self.config, "api", 199, "c5", "not changed", "the pool closes it",
                                          reply="The pool closes it, so it stays.", now=later)
        self.assertEqual((code, said), (0, "c5: not changed · on its My PRs card; PR Watch posts your "
                                           "reply once it pushed"))
        self.assertEqual(self.posts, [], "not before the push")
        self.pushed_by_pr_watch()
        self.assertTrue(self.seen(self.folded()))
        [replies] = self.told()
        self.assertEqual(replies["ids"], ["c5"])
        [call] = self.posts                               # posted with the push
        self.assertIn("body=The pool closes it, so it stays.", call)
        card = teamcomments.card(self.config["state_dir"], "api", 199)
        [shown] = card["threads"]
        self.assertEqual((shown["answered"], shown["unread"]), (True, "lena"))
        self.assertEqual(mergefacts.readers(card), ["lena"], "Merge waits for lena to read it")

    def test_with_no_push_due_a_not_changed_reply_posts_at_once(self):
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        code, said = commentreport.report(self.config, "api", 199, "c5", "not changed", "the pool closes it",
                                          reply="The pool closes it, so it stays.", now=later)
        self.assertEqual((code, said), (0, "c5: not changed · on its My PRs card; your reply is posted now, as Post "
                                           "every reply is on:\nc5: api#199: your reply to lena is posted on GitHub"))
        [call] = self.posts
        self.assertIn("thread=T5", call)
        self.assertEqual(teamcomments.card(self.config["state_dir"], "api", 199)["threads"][0]["unread"], "lena")

    def test_a_comment_said_fixed_after_the_reviews_read_is_counted_as_pushed(self):
        self.settle_all()
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        commentreport.report(self.config, "api", 199, "c5", "not changed", "the pool closes it", now=later)
        self.pushed_by_pr_watch()
        code, said = commentreport.report(self.config, "api", 199, "c5", "fixed", "closed it after all",
                                          reply="Closed it.", now=later + timedelta(minutes=5))
        self.assertEqual(code, 0, said)
        sha = self.folded()                               # the push carries c5's fix, read or not
        self.assertTrue(self.seen(sha))
        self.assertEqual(fixpush.of(self.config["state_dir"], "api", 199)["pushed"]["ids"], ["f1", "c5"])
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertEqual(shown["said"]["pushed"], sha)
        [reply] = self.told()
        self.assertEqual(reply["ids"], ["c5"])

    def test_a_reply_github_refuses_comes_back_for_post(self):
        self.fix_the_comment()
        self.pushed_by_pr_watch()

        def refused(host, *args, **kw):
            if f"query={fresh.QUERY}" in args:
                return self.gh(host, *args, **kw)
            raise RuntimeError("HTTP 422: Unprocessable Entity")
        self.host.github = SimpleNamespace(gh=refused, gh_text=lambda *args, **kw: "")
        self.assertTrue(self.seen(self.folded()))
        self.assertEqual(self.told(), [], "not said as posted")
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertNotIn("posted", shown["said"], "the draft is back: Post on the card, or post-replies again")
        self.assertFalse(shown["answered"])
        self.host.github = SimpleNamespace(gh=self.gh, gh_text=lambda *args, **kw: "")
        self.assertEqual(postreplies.run(self.config, "api", 199, host=self.host)[0], 0)
        self.assertEqual(len(self.posts), 1)

    def test_with_auto_push_off_post_stays_yours(self):
        self.fix_the_comment()
        fixpush.put(self.config["state_dir"], "api", 199, False, "test", lambda line: None)
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        self.assertEqual(self.told(), [], "no push and no replies told")
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertNotIn("pushed", shown["said"], "the card's Post shows as before: the fix is on GitHub")
        self.assertEqual(postreplies.run(self.config, "api", 199, host=self.host),
                         (1, "api #199: not posted: its Auto-push is off on its My PRs card, so Post on its My PRs "
                             "card is your user's"))
        self.assertEqual(self.posts, [])

    def test_a_comment_left_to_you_is_a_call_and_holds_the_push(self):
        self.settle_all()
        code, said = commentreport.report(self.config, "api", 199, "c5", "your call", "it asks for a new pool")
        self.assertEqual((code, said), (0, "c5: your user's call · on its My PRs card, as needs your call"))
        self.assertEqual(pushfixes.checked(self.config, "api", 199, self.record(), T0), [])
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()),
                         ([], "c5 waits for your call on the My PRs card"))
        self.assertEqual([call["id"] for call in needsyou.of(self.config, "api", 199)], ["c5"])
        self.assertEqual([call["id"] for call in needsyou.of(self.config, "api", 199, current=False)], ["c5"],
                         "a comment's call counts also while the private review is of an older head")
        self.assertEqual(self.notified(), ["api #199 needs your call: c5 from lena: it asks for a new pool"])
        self.assertEqual(needsyou.count(self.config), 1, "the menu bar's count")
        self.assertEqual([one for one in thread.of(self.config["state_dir"], "api", 199).get("log") or []
                          if one["to"] == thread.REVIEW and one["text"] != "fixed locally, staged"], [],
                         "nothing for the review to read but f1's fix")

    def worktree(self):
        """The PR's worktree, your checkout on main: c5's fix staged there."""
        tree = os.path.join(self.tmp, "api-199")
        git(self.clone, "checkout", "-q", "main")
        git(self.clone, "worktree", "add", "-q", tree, BRANCH)
        with open(os.path.join(tree, "src", "db.py"), "w") as out:
            out.write(DB.replace("db line 9\n", "with connect() as db:\n"))
        git(tree, "add", "src")
        return tree

    def command(self, *args):
        """The comment command as your session runs it: (its exit code, what it printed)."""
        out = io.StringIO()
        with mock.patch.object(sys, "argv", ["commentreport.py", *args]), \
                mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": ""}), \
                mock.patch.object(commentreport.prwatch, "load", return_value=self.config), \
                mock.patch.object(commentreport.caller, "who", return_value=None), \
                mock.patch.object(commentreport.threadcarry, "spawn"), redirect_stdout(out), \
                self.assertRaises(SystemExit) as done:
            commentreport.main()
        return done.exception.code, out.getvalue()

    def asked(self):
        """The messages to the review."""
        return [one for one in thread.of(self.config["state_dir"], "api", 199).get("log") or []
                if one["to"] == thread.REVIEW]

    def test_a_comment_fixed_in_a_worktree_with_no_finding_reply_is_read_there(self):
        """Item: "A teammate's comment your session fixed says where the fix is, as a finding's reply does." No reply
        on a finding names a place: the comment's word does, run in the PR's worktree, and the review reads that."""
        tree = self.worktree()
        later = datetime.now(timezone.utc) + timedelta(hours=1)   # after the private review
        code, said = commentreport.report(self.config, "api", 199, "c5", "fixed", "closes the connection",
                                          now=later, here=tree)
        self.assertEqual(code, 0, said)
        [asked] = self.asked()
        self.assertTrue(asked["text"].startswith("fixed locally c5, lena's comment"), asked["text"])
        self.assertEqual(asked["folder"], os.path.realpath(tree), "the review's message carries where the fix is")
        with mock.patch.object(prwatch, "clock", return_value=later + timedelta(minutes=1)):
            code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn(f"the local work in {os.path.realpath(tree)} (branch {BRANCH})", text)
        staged = localreview.git(tree, *localreview.DIFF, self.head, "--")[1]
        local = self.record()["local"]
        self.assertEqual((local["folder"], local["patch"], local["lines"]),
                         (os.path.realpath(tree), localreview.patch_id(tree, staged), {"src/db.py": [[9, 9]]}))
        self.assertTrue(local["patch"])

    def test_the_command_run_in_the_prs_worktree_names_it(self):
        tree = self.worktree()
        here = os.getcwd()
        self.addCleanup(os.chdir, here)
        os.chdir(os.path.join(tree, "src"))               # a subfolder of the worktree names it
        self.assertEqual(self.command("api", "199", "c5", "fixed", "closes the connection", "--diff",
                                      os.path.join(self.tmp, "gone.diff")),
                         (1, f"the diff does not read: {os.path.join(self.tmp, 'gone.diff')}\n"))
        code, said = self.command("api", "199", "c5", "fixed", "closes the connection", "--reply", "Closed it.")
        self.assertEqual(code, 0, said)
        [asked] = self.asked()
        self.assertEqual(asked["folder"], os.path.realpath(tree), "the folder the command ran in")
        os.chdir(self.clone)                               # on main
        code, said = self.command("api", "199", "c5", "fixed", "closes the connection", "--folder", tree)
        self.assertEqual(code, 0, said)
        self.assertEqual(teamcomments.words(self.config["state_dir"])["api#199"]["T5"]["folder"],
                         os.path.realpath(tree), "--folder names it from elsewhere")
        code, said = self.command("api", "199", "c5", "fixed", "closes the connection")
        self.assertEqual((code, said.strip()), (1, f"api #199: nothing sent: {os.path.realpath(self.clone)} is on "
                                                   f"main, not on the PR's {BRANCH}; its {BRANCH} is at "
                                                   f"{self.head[:7]}, the head reviewed. {fixplace.WHERE}"))

    def test_a_comment_fixed_with_its_diff_is_read_from_that_diff_and_the_card_gets_no_diff(self):
        self.write("src/db.py", DB.replace("db line 9\n", "with connect() as db:\n"))
        staged = localreview.git(self.clone, *localreview.DIFF, self.head, "--")[1]
        git(self.clone, "checkout", "-q", "--", "src")    # the fix only in the diff sent
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        code, said = commentreport.report(self.config, "api", 199, "c5", "fixed", "closes the connection",
                                          now=later, diff=staged, here=self.tmp)
        self.assertEqual(code, 0, said)
        [shown] = teamcomments.card(self.config["state_dir"], "api", 199)["threads"]
        self.assertEqual(shown["said"]["state"], "fixed")
        self.assertNotIn("diff", shown["said"], "the diff is the review's, not the card's")
        [asked] = self.asked()
        self.assertEqual(asked["diff"], staged.strip("\n"), "the review's message carries the diff")
        self.assertNotIn("diff", teamcomments.words(self.config["state_dir"])["api#199"]["T5"], "not kept once asked")
        with mock.patch.object(prwatch, "clock", return_value=later + timedelta(minutes=1)):
            code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        local = self.record()["local"]
        self.assertEqual((local["folder"], local["patch"]),
                         (localreview.SENT, localreview.patch_id(self.clone, staged)))

    def test_a_comment_fixed_from_a_folder_on_another_branch_is_refused_and_nothing_is_kept(self):
        git(self.clone, "checkout", "-q", "main")
        code, said = commentreport.report(self.config, "api", 199, "c5", "fixed", "closes the connection",
                                          here=self.clone)
        self.assertEqual((code, said), (1, f"api #199: nothing sent: {os.path.realpath(self.clone)} is on main, not on "
                                           f"the PR's {BRANCH}; its {BRANCH} is at {self.head[:7]}, the head "
                                           f"reviewed. {fixplace.WHERE}"))
        code, said = commentreport.report(self.config, "api", 199, "c5", "fixed", "closes the connection",
                                          folder=self.tmp)
        self.assertEqual((code, said), (1, f"api #199: nothing sent: {self.tmp} is not a clone of api. "
                                           f"{fixplace.WHERE}"))
        self.assertEqual(commentreport.report(self.config, "api", 199, "c5", "fixed", "closes the connection",
                                              diff="  \n"), (1, fixplace.EMPTY))
        self.assertEqual(teamcomments.words(self.config["state_dir"]), {}, "no word kept")
        self.assertNotIn("log", thread.of(self.config["state_dir"], "api", 199), "nothing reaches the review")
        code, said = commentreport.report(self.config, "api", 199, "c5", "not changed", "the pool closes it",
                                          here=self.clone)
        self.assertEqual(code, 0, "a word that names no fix needs no folder")

    def test_the_command_refuses_what_it_does_not_know(self):
        for args, why in ((("c9", "fixed", "x"), "api #199: no teammate's comment c9; its comments: c5"),
                          (("c5", "done", "x"), "say 'fixed', 'your call', 'not changed', not 'done'"),
                          (("c5", "fixed", "  "), "say why, in one line")):
            self.assertEqual(commentreport.report(self.config, "api", 199, *args), (1, why))
        self.assertEqual(teamcomments.words(self.config["state_dir"]), {})

    def test_the_reviews_window_may_not_say_it_nor_post_the_replies_and_a_reply_needs_its_text(self):
        def run(name, *args, **env):
            return subprocess.run([sys.executable, "-B", os.path.join(REPO, "bin", name), *args], capture_output=True,
                                  text=True, env=dict(os.environ, **env))
        done = run("commentreport.py", "api", "199", "c5", "fixed", "why", "--reply")
        self.assertEqual(done.returncode, 1)
        self.assertIn("commentreport.py <repo> <pr> <c-id>", done.stderr, "--reply with no text: the usage")
        done = run("commentreport.py", "api", "199", "c5", "fixed", "why", "--folder", self.tmp, "--diff", "-")
        self.assertEqual(done.returncode, 1)
        self.assertIn("[--folder <path> | --diff <file>|-]", done.stderr, "a fix has one place: the usage")
        done = run("commentreport.py", "api", "199", "c5", "fixed", "why", PR_WATCH_BACKGROUND="review-api-199")
        self.assertEqual((done.returncode, done.stderr.strip()), (1, "pr-watch: the word on a teammate's comment is the "
                                                                     "session's on the PR's branch, not the review's"))
        done = run("postreplies.py", "api", "199", PR_WATCH_BACKGROUND="review-api-199")
        self.assertEqual((done.returncode, done.stderr.strip()), (1, "pr-watch: the replies are the session's on the "
                                                                     "PR's branch, not the review's"))

    def test_a_fix_ticket_or_chat_window_is_not_a_review_and_may_say_it_and_post_the_replies(self):
        for window in ("pr-watch+dev-api-199", "pr-watch+ticket-x", "pr-watch+chat-1"):
            for script, args in (("commentreport.py", ("api", "199", "c5", "fixed", "why")), ("postreplies.py", ("api", "199"))):
                done = subprocess.run([sys.executable, "-B", os.path.join(REPO, "bin", script), *args], capture_output=True,
                                      text=True, env=dict(os.environ, PR_WATCH_BACKGROUND=window))
                self.assertNotIn("not the review's", done.stderr, f"{script} from {window}")


class Staging:
    """PR Watch's own clone beside the bare repo, the fix session's `fixes-staged`, GitHub's answers faked (posts keeps
    what is sent): a mixin for the classes that push as PR Watch."""
    staging = True

    def setUp(self):
        super().setUp()
        mine = os.path.join(self.config["state_dir"], "checkouts", "api")      # PR Watch's own clone of the repo
        os.makedirs(os.path.dirname(mine))
        git(self.tmp, "clone", "-q", self.bare, mine)
        for key, value in (("user.name", "t"), ("user.email", "t@t"), ("commit.gpgsign", "false")):
            git(mine, "config", key, value)
        if not hasattr(self, "host"):                      # WithComment has made its own
            self.posts = []
            self.host = Host(clock=lambda: T0, config=lambda: self.config, notify=lambda *args, **kw: None,
                             github=SimpleNamespace(gh=lambda host, *args, **kw: self.posts.append(args) or {},
                                                    gh_text=lambda *args, **kw: ""), log=lambda state_dir, line: None)
            hosted = mock.patch.object(prwatch, "HOST", self.host)
            hosted.start()
            self.addCleanup(hosted.stop)

    def before_the_read(self):
        if self.staging:
            self.stage()

    def stage(self, note="Bounded the retry and closed the connection.", now=T0):
        """The fix session's `fixes-staged`, run in your checkout."""
        from apppush import staged
        code, said = staged.stage(pushfixes.PUSH_TOP, self.config, "api", 199, note, now=now, here=self.clone)
        self.assertEqual(code, 0, said)
        return said

    def remote_head(self):
        return git(self.bare, "rev-parse", f"refs/heads/{BRANCH}")

    def pushes(self):
        return mock.patch.object(steps, "push", wraps=steps.push)


class AppPush(Staging, Base):
    """PR Watch pushes (bin/apppush/): the fix session stages and says "fixes staged"; once everything is settled and the
    review read what was staged, PR Watch folds it into the PR's one commit in its own clone, pushes with a lease on the
    head reviewed, posts the note and the replies the session wrote, and tells no session to push. The maintainer,
    2026-10-27: "Yes, PR Watch pushes"."""

    def test_no_push_word_is_sent_to_any_session(self):
        self.settle_all()
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(self.told(), [], "no message of the push, to any session")
        self.assertFalse(hasattr(pushfixes, "offer"))
        self.assertFalse(hasattr(fixpush, "offer"))

    def test_nothing_is_pushed_before_the_session_says_fixes_staged(self):
        self.staging = False
        self.settle_all()
        with self.pushes() as pushes:
            self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(pushes.call_count, 0)
        self.assertEqual(self.remote_head(), self.head)

    def test_a_staged_change_with_another_prs_ids_is_pushed_and_the_ids_named_in_one_line(self):
        """Trading #201's change, sent under #200's comment ids, never got its push word and waited with no line
        (2026-10-27)."""
        line = "c15502, c15503 are not #199's: read as part of this change"

        def under_other_ids():
            code, said = threadreply.reply(self.config, "api", 199, "c15502,c15503", "fixed locally, staged",
                                           thread.YOU, here=self.clone)
            self.assertEqual(code, 0, said)
            self.assertIn(line, said)
        with mock.patch.object(self, "name_the_fix", under_other_ids):
            self.settle_all()
        self.assertEqual(fixpush.of(self.config["state_dir"], "api", 199)["foreign"], line)
        self.assertEqual(fixpush.shown(fixpush.of(self.config["state_dir"], "api", 199), self.record(), self.head),
                         {"text": line, "needs": False}, "one line on the card, not a wait")
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertNotEqual(self.remote_head(), self.head)
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            self.assertIn(line, log.read())

    def test_a_push_carrying_another_prs_comments_lists_them_with_their_pr_and_fix(self):
        """The card's rows for a change sent under #200's comment: who said it, which PR, and the fix in the session's
        own words (2026-10-27: "pushed · fixed N comments" lists what was fixed)."""
        folder = os.path.join(self.config["state_dir"], teamcomments.FOLDER)
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "read.json"), "w") as out:
            json.dump({"api#200": {"updatedAt": "2026-10-07T09:00:00Z", "readAt": "2026-10-07T09:00:00Z",
                                   "changesRequested": [], "threads": [{
                                       "id": "T9", "path": "src/stake.py", "line": 3, "outdated": False, "url": "u",
                                       "by": "roman", "name": "Roman Kay", "answered": False, "comments": [{
                                           "id": 15502, "by": "roman", "name": "Roman Kay", "at": "2026-10-07T09:00:00Z",
                                           "url": "u", "text": "Keep the scale at 2 decimals.\nUse `quantize`.",
                                           "mine": False}]}]}}, out)

        def under_other_ids():
            code, said = threadreply.reply(self.config, "api", 199, "c15502", "fixed locally, staged", thread.YOU,
                                           here=self.clone)
            self.assertEqual(code, 0, said)
            code, said = threadreply.reply(self.config, "api", 199, "c15503", "fixed too", thread.YOU, here=self.clone)
            self.assertEqual(code, 0, said)
        with mock.patch.object(self, "name_the_fix", under_other_ids):
            self.settle_all()
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        entry = fixpush.of(self.config["state_dir"], "api", 199)
        self.assertNotIn("others", entry, "kept with the push, not left beside it")
        self.assertEqual(fixpush.shown(entry, self.record(), self.remote_head())["others"], [{
            "id": "c15502", "pr": 200, "by": "roman", "name": "Roman Kay", "words": "Keep the scale at 2 decimals.",
            "text": "Keep the scale at 2 decimals.\nUse `quantize`.", "fix": "fixed locally, staged"},
            {"id": "c15503", "pr": None, "by": "", "name": "", "words": "", "text": "", "fix": "fixed too"}],
            "a second reply keeps the first's comment; one no PR has is listed with no PR")

    def test_the_threads_turn_pushes_what_was_staged(self):
        self.settle_all()
        threadcarry.due(self.config, T0, start=lambda *args: None, found=[])
        self.assertNotEqual(self.remote_head(), self.head)
        self.assertEqual(self.told(), [])

    def test_a_push_refused_for_a_newer_head_goes_back_to_in_review(self):
        self.settle_all()
        other = os.path.join(self.tmp, "other")
        git(self.tmp, "clone", "-q", self.bare, other)
        for key, value in (("user.name", "t"), ("user.email", "t@t"), ("commit.gpgsign", "false")):
            git(other, "config", key, value)
        git(other, "checkout", "-q", BRANCH)
        with open(os.path.join(other, "src", "db.py"), "w") as out:
            out.write(DB.replace("db line 3\n", "db line 3, a teammate's push\n"))
        git(other, "commit", "-q", "-am", "A teammate's push")
        git(other, "push", "-q", "origin", BRANCH)
        newer = git(other, "rev-parse", "HEAD")
        with self.pushes() as pushes:
            self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
            self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0), "no second try")
        self.assertEqual(pushes.call_count, 1)
        self.assertEqual(self.remote_head(), newer, "nothing overwritten")
        entry = fixpush.of(self.config["state_dir"], "api", 199)
        self.assertEqual(("staged" in entry, "pushed" in entry), (False, False))
        self.assertEqual(entry["held"]["why"], "pushed meanwhile: the review reads the new head")
        self.assertEqual(self.record()["head"], self.head, "the watcher's recheck reads the new head")
        self.assertEqual(branchhold.holder(self.config["state_dir"], "api", 199, T0), "", "the branch is given back")

    def test_a_typo_in_an_id_is_still_refused_with_a_folder(self):
        code, said = threadreply.reply(self.config, "api", 199, "f12", "fixed locally, staged", thread.YOU,
                                       here=self.clone)
        self.assertEqual(code, 1, said)
        self.assertIn("no finding f12", said)

    def test_the_staged_fixes_are_claimed_for_one_push_at_a_time(self):
        self.settle_all()
        state = self.config["state_dir"]
        self.assertTrue(fixpush.claim_staged(state, "api", 199, T0))
        self.assertFalse(fixpush.claim_staged(state, "api", 199, T0), "a push of them runs")
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0), "so a second turn pushes nothing")
        self.assertTrue(fixpush.claim_staged(state, "api", 199, T0 + timedelta(minutes=16)), "one that died is forgotten")

    def test_a_push_github_refuses_is_a_call_and_the_staged_work_is_given_up(self):
        self.settle_all()
        with mock.patch.object(steps, "push", return_value=(False, "remote rejected: protected branch")):
            self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        entry = fixpush.of(self.config["state_dir"], "api", 199)
        self.assertEqual(("staged" in entry, entry["held"]["needs"]), (False, True))
        self.assertIn("GitHub refused the push", entry["held"]["why"])
        self.assertEqual(len(needsyou.of(self.config, "api", 199)), 1)
        self.assertEqual(self.remote_head(), self.head)

    def test_a_push_waits_while_another_job_holds_the_branch(self):
        branchhold.take(self.config["state_dir"], "api", 199, "conflict", T0)
        self.settle_all()
        with self.pushes() as pushes:
            self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(pushes.call_count, 0)
        entry = fixpush.of(self.config["state_dir"], "api", 199)
        self.assertEqual(fixpush.shown(entry, self.record(), self.head),
                         {"text": "waits: the conflict job holds the branch", "needs": False})
        branchhold.give(self.config["state_dir"], "api", 199, "conflict")
        self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0), "free: it pushes")


    def rebased_by_pr_watch(self, path, text):
        """Main moves (`path` is `text` there), PR Watch's rebase pushes the PR onto it; the staged work follows it in
        your checkout. Returns PR Watch's rebase result, the review's record already carried to the new head."""
        git(self.clone, "stash", "-q")
        git(self.clone, "checkout", "-q", "main")
        self.write(path, text)
        git(self.clone, "commit", "-q", "-am", "main moves")
        git(self.clone, "push", "-q", "origin", "main")
        git(self.clone, "checkout", "-q", BRANCH)
        git(self.clone, "rebase", "-q", "main")
        git(self.clone, "push", "-q", "--force", "origin", BRANCH)
        git(self.clone, "stash", "pop", "-q")
        git(self.clone, "add", "src")
        new, main = git(self.clone, "rev-parse", "HEAD"), git(self.clone, "rev-parse", "main")
        self.assertTrue(selfcarry.carry(selfreview.MINE_TOP, self.config, self.repo, 199, self.head, new, main,
                                        "main", lambda file, line: line))
        return {"state": "rebased", "head": self.head, "newHead": new, "main": main, "base": "main", "patches": False}

    def test_a_pr_watch_rebase_between_the_read_and_the_push_still_pushes(self):
        self.settle_all()
        fixpush.change(self.config["state_dir"], "api", 199, {"waits": "rebase"})
        before = self.record()["local"]["lines"]["src/retry.py"]
        result = self.rebased_by_pr_watch("src/retry.py", "main one\nmain two\n" + RETRY)
        apppush.after_rebase(prwatch.HOST, pushfixes.PUSH_TOP, self.config, "api", 199, result, T0)
        after = self.record()["local"]["lines"]["src/retry.py"]
        self.assertEqual(after, [[line + 2 for line in span] for span in before], "its lines where main put them")
        entry = fixpush.of(self.config["state_dir"], "api", 199)
        self.assertNotIn("waits", entry, "that rebase ended")
        self.assertTrue(localreview.current(self.record()), "the read stands at the new head")
        with self.pushes() as pushes:
            self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
        [push] = pushes.call_args_list
        self.assertEqual(push.args[2], result["newHead"], "with a lease on the new head")
        new = self.remote_head()
        self.assertEqual(git(self.bare, "rev-parse", f"{new}^"), result["main"], "on main as PR Watch rebased it")
        self.assertTrue(git(self.bare, "show", f"{new}:src/retry.py").startswith("main one\n"))
        self.assertIn("for _ in range(3)", git(self.bare, "show", f"{new}:src/retry.py"), "with the staged fix")
        self.assertEqual(self.record()["head"], new)
        self.assertEqual(next(item for item in self.record()["findings"] if item["id"] == "f1")["mark"], "done")

    def test_staged_work_that_changed_with_the_rebase_is_read_again(self):
        self.settle_all()
        result = self.rebased_by_pr_watch("src/retry.py", RETRY.replace("retry line 39\n", "retry line thirty-nine\n"))
        apppush.after_rebase(prwatch.HOST, pushfixes.PUSH_TOP, self.config, "api", 199, result, T0)
        record = self.record()
        self.assertNotIn("local", record, "the read is gone")
        self.assertEqual(next(item for item in record["findings"] if item["id"] == "f1")["mark"], "")
        message = thread.of(self.config["state_dir"], "api", 199)["log"][-1]
        self.assertEqual((message["from"], message["to"], os.path.realpath(message["folder"])),
                         (thread.YOU, thread.REVIEW, os.path.realpath(self.clone)), "the review reads that folder again")
        self.assertTrue(message["text"].startswith("Fixes staged: in "), message["text"])
        with self.pushes() as pushes:
            self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(pushes.call_count, 0)

    def test_a_rebase_ending_clears_its_waits(self):
        self.settle_all()
        fixpush.change(self.config["state_dir"], "api", 199, {"waits": "rebase"})
        apppush.after_rebase(prwatch.HOST, pushfixes.PUSH_TOP, self.config, "api", 199, {"state": "skipped"}, T0)
        self.assertNotIn("waits", fixpush.of(self.config["state_dir"], "api", 199))
        self.assertIn("staged", fixpush.of(self.config["state_dir"], "api", 199), "the staged work stays")


class AppPushReplies(Staging, WithComment):
    """The same, with lena's comment c5 fixed: the reply the session drafted is posted once, after the push."""

    def test_fixes_staged_leads_to_one_push_with_a_lease_and_the_replies_posted(self):
        self.fix_the_comment()
        with self.pushes() as pushes:
            self.assertTrue(pushfixes.push_settled(self.config, "api", 199, T0))
            self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0), "said once, pushed once")
        [push] = pushes.call_args_list
        self.assertEqual(push.args[2], self.head, "with a lease on the head the review read")
        new = self.remote_head()
        self.assertNotEqual(new, self.head)
        self.assertEqual(git(self.bare, "rev-parse", f"{new}^"), git(self.clone, "rev-parse", f"{self.head}^"),
                         "the PR's one commit, amended")
        self.assertIn("with connect() as db:", git(self.bare, "show", f"{new}:src/db.py"), "the comment's fix too")
        [note] = [call for call in self.posts if "repos/acme/api/issues/199/comments" in call]
        self.assertEqual(note[-1], f"body={fixpush.PUSH_NOTE}\nBounded the retry and closed the connection.")
        [reply] = [call for call in self.posts if "thread=T5" in call]
        self.assertIn("body=Closed it with a with block.", reply)
        entry = fixpush.of(self.config["state_dir"], "api", 199)
        self.assertEqual((entry["pushed"]["sha"], entry["pushed"]["ids"]), (new, ["f1", "c5"]))
        self.assertNotIn("staged", entry)
        self.assertEqual(self.record()["head"], new, "the review moved with the push: no new pass")
        self.assertEqual(branchhold.holder(self.config["state_dir"], "api", 199, T0), "", "the branch is given back")


class TheCard(Base):
    """What the card and the session's hook say of the push: PR Watch pushes what is settled and staged."""

    def test_all_settled_and_staged_the_card_says_pr_watch_pushes_it(self):
        self.settle_all()
        self.said_staged()
        self.assertEqual(self.told(), [], "no word to push, to any session")
        card = pushfixes.card(self.config, "api", 199, self.record(), self.head)
        self.assertEqual((card["on"], card["ready"]), (True, True))
        debates = settle.card(self.record()["findings"], settle.of(self.config["state_dir"], "api", 199))
        self.assertEqual(debates["top"], "all agreed · ready to push")
        self.assertEqual(pushfixes.top(debates, card)["top"], "all agreed · PR Watch pushes it")
        self.assertEqual(pushfixes.top(debates, dict(card, ready=False))["top"], "all agreed · ready to push",
                         "off, or held: the push is yours")

    def test_auto_push_turned_on_again_forgets_the_push_mark(self):
        self.settle_all()
        self.pushed_by_pr_watch()
        fixpush.put(self.config["state_dir"], "api", 199, False, "test", lambda line: None)
        fixpush.put(self.config["state_dir"], "api", 199, True, "test", lambda line: None)
        self.assertNotIn("offered", fixpush.of(self.config["state_dir"], "api", 199))

    def test_the_hook_at_a_prompt_says_no_word_to_push(self):
        self.settle_all()
        self.said_staged()
        with mock.patch("health.api.messaging", return_value=False):   # not this Mac's sessions
            self.assertEqual(threadhint.line(self.config, "s9", self.clone, now=T0), "")
        self.assertNotIn("offered", fixpush.of(self.config["state_dir"], "api", 199))

    def test_the_hook_s_findings_say_who_pushes(self):
        with mock.patch("health.api.messaging", return_value=False):
            heard = threadhint.line(self.config, "s9", self.clone, now=T0)
        self.assertIn("f1 · src/retry.py:42", heard)
        self.assertIn("say fixes staged (the command is below) and PR Watch pushes them. " + fixpush.ONE_COMMIT, heard)
        self.assertIn("fixes-staged", heard)
        self.assertNotIn("never commit", heard)

    def test_nothing_is_pushed_while_something_is_open(self):
        settle.settle(self.config["state_dir"], "api", 199, "f1", "agreed", ["at most 3 tries"], T0)
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        git(self.clone, "add", "src")
        self.name_the_fix()
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", selfreview.LOCALLY)
        self.said_staged()
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0), "f2 is still open")
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()), ([], "f2 still open"))


class Handed(Base):
    """Item: "A change a ticket's session sends a fix session gets PR Watch's push word, not only a finding's fix." The
    story's session hands #199's fix session the architect's answer with `pr-watch-ctl.sh change`; the card shows it
    open, owned by the fix session, until that session says it is done with its worktree; then it settles as a
    teammate's comment fixed does, and Auto-push gives the same word to push."""

    BY = "ABC-10 · Implementing"

    def hand(self):
        code, said = handchange.hand(self.config, "api", 199, "Drop the lock's timer", "https://chat.example/p1",
                                     self.BY, now=T0)
        self.assertEqual((code, said), (0, "h1: handed to the PR's fix session · on its My PRs card until it is done"))

    def lent(self, command, session="s1"):
        """Whether a running session's guard says `command` allowed in the PR's worktree, as its hook reads it."""
        where = devhands.worktree_path(self.config, "api", 199)
        limits = guard.limits([where], branches=[BRANCH], ctl_words=("ack",),
                              more=devhands.grants_path(self.config, session))
        call = {"tool_name": "Bash", "cwd": where, "tool_input": {"command": command}}
        return guard.allowed(call, guard.grown(limits))

    def running_session(self, session="s1"):
        path = devhands.grants_path(self.config, session)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        prwatch.write_json(path, {})

    def test_a_handed_rebase_lets_the_running_session_run_that_rebase_in_its_worktree_and_nothing_else_new(self):
        """Bug (2026-10-19): Fixing #108, in don't-ask mode, was refused `git rebase --onto` for the move PR Watch
        handed it: a hand added no grant."""
        old, new = "76cfc80" + "0" * 33, "e1e208d" + "0" * 33
        self.running_session()
        self.assertFalse(self.lent(f"git rebase --onto {new} {old}"), "no hand yet")
        what = f"Rebase this branch yourself onto {new[:7]}: PR Watch cannot, it conflicts. Run `git rebase --onto {new} {old}`."
        self.assertEqual(handchange.hand(self.config, "api", 199, what, "", self.BY, now=T0)[0], 0)
        self.assertTrue(self.lent(f"git rebase --onto {new} {old}"))
        self.assertTrue(self.lent("git rebase --continue"))
        self.assertTrue(self.lent("git rebase --abort"))
        self.assertFalse(self.lent(f"git rebase --onto {old} {new}"), "another sha")
        self.assertFalse(self.lent(f"git rebase --onto {new} {old}; rm -rf ."), "a second command")
        self.assertFalse(self.lent("git cherry-pick " + new), "not named")
        self.assertFalse(self.lent("git push origin main"))

    def bases(self, session="s1"):
        return guard.grown(guard.limits(["/w"], branches=[BRANCH], more=devhands.grants_path(self.config, session)))["bases"]

    def test_a_handed_rebase_drops_the_guard_s_old_base_of_the_branch_and_other_hands_keep_it(self):
        """Bug (2026-10-20): #108's push of the rebase PR Watch handed was refused for 3.5 h: "built on an older base"."""
        old, new = "76cfc80" + "0" * 33, "e1e208d" + "0" * 33
        self.running_session()
        path = devhands.grants_path(self.config, "s1")
        prwatch.write_json(path, {guard.BASES: {BRANCH: "ca4d60b" + "0" * 33, "other": "b" * 40}})
        self.assertEqual(handchange.hand(self.config, "api", 199, "Drop the lock's timer", "", self.BY, now=T0)[0], 0)
        self.assertEqual(self.bases(), {BRANCH: "ca4d60b" + "0" * 33, "other": "b" * 40}, "no rebase handed")
        what = f"Rebase this branch yourself onto {new[:7]}. Run `git rebase --onto {new} {old}`."
        self.assertEqual(handchange.hand(self.config, "api", 199, what, "", self.BY, now=T0)[0], 0)
        self.assertEqual(self.bases(), {"other": "b" * 40})

    def test_a_hand_naming_a_commit_to_carry_lets_the_session_cherry_pick_that_sha(self):
        sha = "ab12cd3" + "4" * 33
        self.running_session()
        what = f"If the pushed head differs, git cherry-pick {sha} onto it."
        self.assertEqual(handchange.hand(self.config, "api", 199, what, "", self.BY, now=T0)[0], 0)
        self.assertTrue(self.lent(f"git cherry-pick {sha}"))
        self.assertTrue(self.lent("git cherry-pick --continue"))
        self.assertFalse(self.lent("git cherry-pick " + "9" * 40))
        self.assertFalse(self.lent("git rebase --continue"), "no rebase was handed")

    def hand_move(self, sha):
        self.assertEqual(handchange.hand(self.config, "api", 199, f"Rebase this branch yourself onto {sha}.", "",
                                         self.BY, now=T0)[0], 0)

    def closed(self, head=None):
        return {h["id"]: h.get("closed") for h in handed.card(self.config["state_dir"], "api", 199, head)}

    def test_a_second_move_hand_closes_the_first_as_replaced(self):
        """Bug (2026-10-19): #108 listed h1, h2 and h3, each a move onto another head, all open."""
        for sha in ("ed983c4", "ebf11b6", "e1e208d"):
            self.hand_move(sha)
        self.assertEqual(self.closed(), {"h1": "replaced by h3", "h2": "replaced by h3", "h3": None})
        self.assertEqual(handed.flow(self.config["state_dir"], "api", 199)["open"], ["h3"])

    def test_a_hand_that_is_not_a_move_is_left_open_by_a_move(self):
        self.hand()
        self.hand_move("e1e208d")
        self.assertEqual(self.closed(), {"h1": None, "h2": None})

    def test_a_move_onto_the_head_the_pr_now_has_is_closed_as_done_in_that_sha(self):
        """#107 kept h1-h3 open after the story's session pushed e1e208d."""
        self.hand_move("ed983c4")
        self.hand_move("e1e208d")
        self.assertEqual(self.closed("e1e208d" + "0" * 33), {"h1": "replaced by h2", "h2": "done in e1e208d"})

    def test_a_push_reported_to_carry_an_open_hand_settles_it(self):
        self.hand()
        handed.pushed(self.config["state_dir"], "api", 199, ["h1"], "e1e208d" + "0" * 33)
        self.assertEqual(handed.flow(self.config["state_dir"], "api", 199)["open"], [])
        self.assertEqual(handed.card(self.config["state_dir"], "api", 199)[0]["done"]["pushed"], "e1e208d" + "0" * 33)

    def nothing_to_fix(self):
        """Both findings agreed not a problem: no finding open, nothing fixed locally."""
        for finding in ("f1", "f2"):
            code, said, _ = settlefinding.record_verdict(self.config, "api", 199, finding, "not a problem",
                                                         ["fine as it is"], now=T0)
            self.assertEqual(code, 0, said)

    def done(self, here=None):
        """The fix session staged the change in its checkout and says so; the review reads the local work again."""
        self.write("src/db.py", DB.replace("db line 9\n", "no timer\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        code, said = handchange.finish(self.config, "api", 199, "h1", "the lock waits with no timer", now=later,
                                       here=here or self.clone)
        self.assertEqual((code, said), (0, "h1: done, staged · on its My PRs card; the review reads your local work "
                                           "again"))
        return later

    def read_again(self, later):
        with mock.patch.object(prwatch, "clock", return_value=later + timedelta(minutes=1)):
            code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)

    def test_the_review_told_to_read_a_handed_change_owes_no_reply(self):
        """A handed change has no id: reading it is all PR Watch waits for, so the review is told no "ready to push"
        reply is owed and the rules' reply command is not for it (Errors record bba71dde22c4)."""
        text = handchange.READ_IT.format(by="Solve", what="rebase on ee426f3", did="rebased")
        self.assertIn("Your read is all PR Watch waits for", text)
        self.assertIn("send no reply and no \"ready to push\"", text)
        self.assertNotIn("threadreply", text)
        self.assertIn("a message that says it has no id to answer owes no reply", threadreview.RULES)

    def test_a_change_handed_and_done_is_pushed_with_no_finding_open(self):
        self.nothing_to_fix()
        self.hand()
        [shown] = handed.card(self.config["state_dir"], "api", 199)
        self.assertEqual((shown["id"], shown["what"], shown["by"], shown["done"]),
                         ("h1", "Drop the lock's timer", self.BY, None), "open on the card")
        later = self.done()
        [asked] = [one for one in thread.of(self.config["state_dir"], "api", 199)["log"] if one["to"] == thread.REVIEW]
        self.assertTrue(asked["text"].startswith(f"fixed locally, a change {self.BY} handed"), asked["text"])
        self.assertNotIn("h1", asked["text"], "the review is not given the handed change's id: it answers findings only")
        self.assertEqual(asked["ids"], [])
        self.assertEqual(asked["folder"], os.path.realpath(self.clone), "the review reads the fix session's checkout")
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record())[0], [], "the review has not read it")
        self.read_again(later)
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()), (["h1"], None))
        self.assertEqual(pushfixes.checked(self.config, "api", 199, self.record(), T0), ["h1"])
        self.pushed_by_pr_watch()
        sha = self.folded()
        self.assertTrue(self.seen(sha))
        self.assertEqual(fixpush.of(self.config["state_dir"], "api", 199)["pushed"]["ids"], ["h1"])
        [shown] = handed.card(self.config["state_dir"], "api", 199)
        self.assertEqual((shown["done"]["did"], shown["done"]["pushed"]), ("the lock waits with no timer", sha))

    def test_a_change_sent_under_another_prs_ids_is_taken_under_the_open_hand(self):
        """Trading #201 (Errors record bba71dde22c4): the fix session sent its rebase for a read under #200's comment
        ids c15502 and c15503 with h1 open; h1 stayed open and the push waited, silently."""
        self.nothing_to_fix()
        self.hand()
        self.write("src/db.py", DB.replace("db line 9\n", "no timer\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        line = "c15502, c15503 are not #199's: read as part of h1"
        code, said = threadreply.reply(self.config, "api", 199, "c15502,c15503", "fixed locally, staged", thread.YOU,
                                       now=later, here=self.clone)
        self.assertEqual(code, 0, said)
        self.assertEqual(said, f"{handchange.DONE.format(id='h1')}; {line}", "the session gets the line")
        self.assertEqual(fixpush.of(self.config["state_dir"], "api", 199)["foreign"], line, "the card gets it too")
        self.read_again(later)
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()), (["h1"], None))

    def test_a_change_not_done_holds_the_push(self):
        self.settle_all()
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()), (["f1"], None))
        self.hand()
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()),
                         ([], "h1 waits for the fix session to say it is done"))
        self.said_staged()
        self.assertFalse(pushfixes.push_settled(self.config, "api", 199, T0))
        self.assertEqual(self.told(), [])

    def test_the_fix_session_is_told_the_change_with_auto_fix_off_too_and_how_to_say_it_is_done(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.hand()
        [message] = [one for one in thread.of(self.config["state_dir"], "api", 199)["log"] if one["to"] == thread.YOU]
        self.assertEqual((message["kind"], message["ids"], message["who"]), (thread.CHANGE, ["h1"], self.BY))
        self.assertIn(thread.CHANGE, thread.ASKED, "it goes to the fix session with Auto-fix off too")
        text = devtell.carried("api", 199, BRANCH, [message], False)
        self.assertIn(f"{self.BY} (h1): h1 · {self.BY} hands you a change (https://chat.example/p1):\nDrop the lock's "
                      "timer", text)
        self.assertIn(f"{devtell.change_command('api', 199)} <h-id> \"<what you did, one line>\"", text)

    def test_a_change_done_with_no_new_code_needs_no_read_before_the_push(self):
        """Bug (2026-10-19, #108): h1-h3 were done as covered by a push, after the review's last read, and the push
        waited for a read of work that had not changed."""
        self.settle_all()
        self.hand()
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        code, said = handchange.finish(self.config, "api", 199, "h1", "covered by what is staged", now=later,
                                       here=self.clone)
        self.assertEqual(code, 0, said)
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()), (["f1", "h1"], None))

    def test_a_change_done_on_a_clean_worktree_at_the_head_says_on_the_pr_not_staged(self):
        """Bug (2026-10-19, #107): h5 was the PR's description only; the answer said staged and a read of local work."""
        self.nothing_to_fix()
        self.hand()
        code, said = handchange.finish(self.config, "api", 199, "h1", "the PR's description says it", here=self.clone)
        self.assertEqual((code, said), (0, f"h1: done, on the PR at {self.head[:7]} · on its My PRs card"))

    def test_a_rebase_done_names_its_new_sha_until_the_push_moves_the_head(self):
        """Trading #201 (2026-10-27): rebased at 16:40, the push held for the build; the card kept the conflict."""
        self.settle_all()
        handchange.hand(self.config, "api", 199, "PR 199 conflicts with main: rebase on main, fix the conflicts",
                        "", self.BY, now=T0)
        self.write("src/db.py", DB.replace("db line 9\n", "rebased\n"))
        git(self.clone, "commit", "-qam", "rebased on main")
        sha = git(self.clone, "rev-parse", "HEAD").strip()
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        self.assertEqual(handchange.finish(self.config, "api", 199, "h1", "rebased, tests running", now=later,
                                           here=self.clone)[0], 0)
        found = handed.rebased(self.config["state_dir"], "api", 199, self.head, later)
        self.assertEqual((found["id"], found["sha"]), ("h1", sha))
        self.assertIsNone(handed.rebased(self.config["state_dir"], "api", 199, sha, later), "pushed: the head moved")

    def test_a_change_done_with_new_code_waits_for_the_review_to_read_that_code(self):
        self.settle_all()
        self.hand()
        self.write("src/db.py", DB.replace("db line 9\n", "no timer\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        self.assertEqual(handchange.finish(self.config, "api", 199, "h1", "no timer", now=later, here=self.clone)[0], 0)
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()),
                         ([], "h1 waits for the review to read the fix"))
        with mock.patch.object(prwatch, "clock", return_value=later + timedelta(minutes=1)):
            code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()), (["f1", "h1"], None))

    def test_the_review_naming_a_done_handed_change_is_refused_and_nothing_is_recorded(self):
        """Bug (2026-10-20): a handed change is never put to the review, so the review never answers one; only its fix
        session does, with change-done."""
        self.settle_all()
        self.hand()
        self.write("src/db.py", DB.replace("db line 9\n", "no timer\n"))
        git(self.clone, "add", "src")
        later = datetime.now(timezone.utc) + timedelta(hours=1)
        self.assertEqual(handchange.finish(self.config, "api", 199, "h1", "no timer", now=later, here=self.clone)[0], 0)
        log = list(thread.of(self.config["state_dir"], "api", 199)["log"])
        code, said = threadreply.reply(self.config, "api", 199, "h1", "read it, fine", thread.REVIEW)
        self.assertEqual(code, 1, said)
        self.assertIn("no finding h1", said)
        self.assertNotIn("handed", said)
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["log"], log)
        self.assertEqual(pushready.settled(self.config, "api", 199, self.record()),
                         ([], "h1 waits for the review to read the fix"))

    def command(self, *args, background=""):
        out = io.StringIO()
        with mock.patch.object(sys, "argv", ["handchange.py", *args]), \
                mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": background}), \
                mock.patch.object(handchange.prwatch, "load", return_value=self.config), \
                mock.patch.object(handchange.caller, "who", return_value={"session": "s1", "name": self.BY}), \
                mock.patch.object(handchange.takeover, "refusal", return_value=None), \
                mock.patch.object(handchange.threadcarry, "spawn"), redirect_stdout(out), \
                self.assertRaises(SystemExit) as done:
            handchange.main()
        return done.exception.code, out.getvalue()

    def test_the_commands_name_who_handed_it_and_refuse_what_they_do_not_know(self):
        self.assertEqual(self.command("change", "api", "199", "Drop the timer", "--why", "the architect"),
                         (0, "h1: handed to the PR's fix session · on its My PRs card until it is done\n"))
        self.assertEqual(handed.of(self.config["state_dir"], "api", 199)["h1"]["by"], self.BY)
        self.assertEqual(self.command("change", "api", "200", "Drop the timer"),
                         (1, "api #200: not one of your open PRs at the last check\n"))
        self.assertEqual(self.command("change-done", "api", "199", "h7", "done", "--folder", self.clone),
                         (1, "api #199: no handed change h7; its changes: h1\n"))
        self.assertEqual(self.command("change-done", "api", "199", "h1", " "), (1, "say what you did, in one line\n"))
        self.assertEqual(self.command("change", "api", "199", "Drop the timer", background="review-api-199")[0],
                         "pr-watch: a handed change is between the ticket's sessions, not the review's")
        self.assertEqual(self.command("change", "api", "199")[0], handchange.__doc__)
        self.assertEqual(len(handed.of(self.config["state_dir"], "api", 199)), 1, "nothing more handed")

    def test_a_change_handed_with_a_finding_keeps_it_and_the_card_names_it(self):
        """Item: "A My PRs card is calmer", part 4: a change handed with a finding shows in that finding's details."""
        code, said = handchange.hand(self.config, "api", 199, "Drop the lock's timer", "", self.BY, now=T0,
                                     finding="f1")
        self.assertEqual((code, said), (0, "h1: handed to the PR's fix session · with f1 · on its My PRs card until "
                                           "it is done"))
        self.assertEqual(handed.of(self.config["state_dir"], "api", 199)["h1"]["finding"], "f1")
        self.assertEqual(handed.card(self.config["state_dir"], "api", 199)[0]["finding"], "f1")
        [message] = [one for one in thread.of(self.config["state_dir"], "api", 199)["log"] if one["to"] == thread.YOU]
        self.assertTrue(message["text"].startswith(f"h1 · {self.BY} hands you a change with f1:"), message["text"])

    def test_a_change_naming_an_open_findings_criterion_rides_with_it(self):
        record = {"findings": [{"id": "f1", "ac": "9"}, {"id": "f2"}]}
        with mock.patch.object(handchange.selfreview, "read", return_value=record):
            handchange.hand(self.config, "api", 199, "With the AC 9 fix, drop the timer", "", self.BY, now=T0)
            handchange.hand(self.config, "api", 199, "Drop the timer", "", self.BY, now=T0)
        changes = handed.of(self.config["state_dir"], "api", 199)
        self.assertEqual(changes["h1"].get("finding"), "f1")
        self.assertNotIn("finding", changes["h2"])

    def test_a_hand_naming_a_finding_not_open_is_refused(self):
        self.assertEqual(self.command("change", "api", "199", "x", "--finding", "f9"),
                         (1, "api #199: no open finding f9; its open findings: f1, f2\n"))
        self.assertEqual(handed.of(self.config["state_dir"], "api", 199), {}, "nothing handed")
        self.assertEqual(self.command("change-done", "api", "199", "h1", "done", "--finding", "f1")[0],
                         handchange.__doc__)
        self.assertEqual(self.command("change", "api", "199", "x", "--finding")[0], handchange.__doc__)


class Words(unittest.TestCase):

    def test_the_push_line_sends_its_sha_and_ids_for_the_page_to_name_in_words(self):
        """The maintainer, 2026-10-22: "those hashes don't tell me anything": the line is "pushed <sha>", and the page
        names the ids in words (dashboard/ui/itemwords/)."""
        sha = "aa8e194" + "0" * 33
        line = fixpush.shown({"pushed": {"sha": sha, "ids": ["f1", "h1"]}}, {}, sha)
        self.assertEqual(line, {"text": "pushed aa8e194", "needs": False, "sha": sha, "ids": ["f1", "h1"],
                                "others": []})

    def test_a_push_carrying_a_hand_off_and_another_prs_comments_sends_all_of_them(self):
        sha, other = "aa8e194" + "0" * 33, {"id": "c15502", "pr": 200, "by": "roman", "name": "Roman Kay",
                                            "words": "Keep the scale.", "text": "Keep the scale.", "fix": "quantized"}
        line = fixpush.shown({"pushed": {"sha": sha, "ids": ["f1", "h1"], "others": [other]}}, {}, sha)
        self.assertEqual((line["ids"], line["others"]), (["f1", "h1"], [other]))

    def test_your_session_hears_who_pushes(self):
        self.assertTrue(findingwords.ask(True).endswith("leave the push to your user. " + fixpush.ONE_COMMIT))
        self.assertIn("PR Watch pushes them", findingwords.ask(True, push=True))
        self.assertNotIn("leave the push to your user", findingwords.ask(True, push=True))
        self.assertEqual(findingwords.ask(False, push=True), findingwords.ASK[False], "Auto-fix off: nothing is fixed")
        text = devtell.first("api", 199, {"head": "1" * 40, "findings": [{"id": "f1", "problem": "x", "mark": ""}]},
                             BRANCH, True, push=True)
        self.assertIn("PR Watch pushes them", text)
        self.assertIn(devtell.ctl("fixes-staged", "api", 199), text, "the command that says every fix is staged")
        self.assertNotIn("Push now", text)

    def test_a_teammates_comment_says_who_posts_the_reply(self):
        message = {"kind": thread.COMMENT, "who": "lena on GitHub", "text": "c5 · src/db.py:9 · x"}
        mine = devtell.carried("api", 199, BRANCH, [message], True, push=False)
        self.assertIn("leave the push to your user. " + fixpush.ONE_COMMIT, mine)
        self.assertIn("A --reply shows under the comment on the My PRs card, with Post, until a reply of yours is on "
                      "GitHub", mine)
        self.assertIn(fixpush.THREADS, mine)
        pushes = devtell.carried("api", 199, BRANCH, [message], True, push=True)
        self.assertIn("do not commit or push", pushes)
        self.assertIn("PR Watch posts the replies you drafted to the comments it fixed once its push is made", pushes)
        self.assertIn(fixpush.THREADS, pushes)

    def test_no_message_forbids_your_sessions_own_rules_and_none_asks_for_a_second_commit(self):
        """Item: "A PR of yours keeps one commit, and your session replies to and resolves review comments by your
        rules": every message about a push says a fix goes into the PR's one commit, force-pushed with a lease; none
        says "never commit", "never push", "never answer" or "never resolve", and none asks for a new commit."""
        comment = {"kind": thread.COMMENT, "who": "lena on GitHub", "text": "c5 · src/db.py:9 · x"}
        review = {"head": "1" * 40, "findings": [{"id": "f1", "problem": "x", "mark": ""}]}
        pushing = [findingwords.ask(True, push) for push in (True, False)] \
            + [devtell.carried("api", 199, BRANCH, [comment], auto, push)
               for auto in (True, False) for push in (True, False)] \
            + [devtell.first("api", 199, review, BRANCH, True, push=push) for push in (True, False)]
        for text in pushing + [findingwords.ask(False), fixpush.replies("a" * 40, ["c5"], ["c5"])]:
            for word in ("never answer", "never commit", "never push", "never resolve", "a new commit", "commit on top",
                         "the reply is a draft", "push now"):
                self.assertNotIn(word, text.lower(), text)
        for text in pushing:
            self.assertIn("folds the staged fixes into the PR's one commit and force-pushes it with a lease on the old "
                          "head, not as a second commit", text)

    def test_the_switch_is_off_by_default_and_explained(self):
        from settings import api as settings
        self.assertIn("pr_auto_push", settings.switch_words())
        self.assertIs(settings.switch_words()["pr_auto_push"]["default"], False)
        self.assertEqual(settings.switch_words()["pr_auto_push"]["name"], "Auto-push")
        self.assertIn("in the PR's one commit", settings.switch_words()["pr_auto_push"]["on"])

    def test_enable_auto_push_is_on_by_default_explained_and_flipped_like_the_others(self):
        import setup
        from settings import api as settings
        self.assertEqual([fixpush.enabled(config) for config in ({}, {"auto_push": {}}, {"auto_push": {"on": True}},
                                                                 {"auto_push": {"on": False}})],
                         [True, True, True, False], "on unless turned off")
        self.assertEqual(prwatch.DEFAULTS["auto_push"], {"on": True})
        help_words = settings.switch_words()["auto_push"]
        self.assertEqual(help_words["name"], "Auto-push")
        self.assertIs(help_words["default"], True)
        raw = {}
        self.assertEqual(settings.flip(raw, "set-auto-push", False), "Auto-push off")
        self.assertEqual(raw, {"auto_push": {"on": False}})
        self.assertTrue(settings.flip(raw, "set-auto-push", True).startswith("Auto-push on. "))
        with self.assertRaises(SystemExit):
            settings.flip(raw, "set-auto-push", False, "api")                # no switch per repo
        base = {"me": "octo", "repos": []}
        self.assertEqual([setup.validate(dict(base, **more), remote=False)[1]["auto_push"]
                          for more in ({}, {"auto_push": {"on": False}}, {"auto_push": {"on": True}})],
                         [{"on": True}, {"on": False}, {"on": True}], "Settings' Save keeps it, on by default")

    def test_no_page_help_or_doc_says_push_by_itself_or_that_pr_watch_commits_the_fixes(self):
        from settings import api as settings
        sources = ["dashboard/index.html", "dashboard/ui/autofix/autofix.js", "bin/settings/switchhelp.py",
                   "docs/using/my-prs/README.md", "docs/using/how-do-i/README.md", "README.md"]
        for path in sources:
            with open(os.path.join(REPO, path), encoding="utf-8") as source, self.subTest(path=path):
                text = source.read().lower()
                for words in ("push by itself", "never a force push", "review fixes:"):
                    self.assertNotIn(words, text)
        self.assertNotIn("push by itself", json.dumps(settings.switch_words()).lower())


if __name__ == "__main__":
    unittest.main()
