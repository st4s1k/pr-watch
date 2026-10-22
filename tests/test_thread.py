"""The thread under each finding (bin/threadreply.py, dashboard/threadcard.py, dashboard/minethread.py): your session
answers a finding with one command, the review the same way, the card shows it under the finding and says when a
question waits; Send to my session tells the session on the PR's branch. The maintainer (2026-10-06): "yes queue it" to
"each finding's talk shows under it on the card; Send to channel becomes Send to my session". No sandbox: a temporary
state folder, the clock given."""
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
from myprs import api as myprs  # noqa: E402
import background  # noqa: E402
import devtell  # noqa: E402
import fixplace  # noqa: E402
import minethread  # noqa: E402
from thread import replytext  # noqa: E402
import selfreview  # noqa: E402
import threadcard  # noqa: E402
import threadreply  # noqa: E402
import threadreview  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 6, 22, 27, tzinfo=timezone.utc)
BRANCH = "feature/retry"
DIFF = ("diff --git a/src/retry.py b/src/retry.py\n--- a/src/retry.py\n+++ b/src/retry.py\n@@ -40,0 +41,4 @@\n"
        "+    if self.tries >= 3:\n+        return\n+    # stop\n+\n"
        "diff --git a/tests/test_retry.py b/tests/test_retry.py\n--- a/tests/test_retry.py\n+++ b/tests/test_retry.py\n"
        "@@ -1,0 +2,2 @@\n+def test_stops():\n+    assert Retry().stops()")   # 2 files, +6 −0


class Threads(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "auto_fix": {"on": True}, "reference_repos": [],
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        self.review = {"head": "1" * 40, "branch": BRANCH, "findings": [
            {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "", "mark": ""},
            {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "", "mark": "done"}]}
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)))
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(self.review, out)

    def reply(self, ids, text, sender=thread.YOU, at=T0, diff=None, session=None):
        return threadreply.reply(self.config, "api", 199, ids, text, sender, at, diff, session)

    def main(self, *args, window=""):
        """The command as a session runs it: (its exit code, what it printed, the carries it started)."""
        out = io.StringIO()
        with mock.patch.object(sys, "argv", ["threadreply.py", *args]), \
                mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": window}), \
                mock.patch.object(threadreply.prwatch, "load", return_value=self.config), \
                mock.patch.object(threadreply.closedpr.github, "once", return_value={"state": "OPEN"}), \
                mock.patch.object(threadreply.threadcarry, "spawn") as spawn, redirect_stdout(out), \
                self.assertRaises(SystemExit) as done:
            threadreply.main()
        return done.exception.code, out.getvalue(), spawn.call_args_list

    def card(self, now=T0, listed=()):
        return threadcard.of(self.config, "api", 199, self.review, lambda: list(listed), now)

    # ---------- the reply command ----------

    def test_your_sessions_reply_goes_to_the_review_and_the_reviews_to_your_session(self):
        self.assertEqual(self.reply("f1", "fixed locally"), (0, threadreply.GOES[thread.YOU]))
        code, said = self.reply("f1,f2", "read it: f1 fixed locally", thread.REVIEW)
        self.assertEqual((code, said), (0, "sent to your session: pr-watch brings it to the Claude session on the PR's "
                                       "branch"))
        log = thread.of(self.config["state_dir"], "api", 199)["log"]
        self.assertEqual([(one["from"], one["to"], one["ids"], one["who"]) for one in log],
                         [("you", "review", ["f1"], "your session"), ("review", "you", ["f1", "f2"], "review")])
        with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
            self.assertIn("api PR 199: your session on f1: fixed locally", source.read())

    def test_all_names_every_open_finding_and_an_unknown_one_or_no_text_is_refused(self):
        self.assertEqual(self.reply("all", "noted")[0], 0)
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["log"][0]["ids"], ["f1"], "f2 is done")
        self.assertEqual(self.reply("f9", "why?"), (1, "api #199: no finding f9; its findings: f1, f2"))
        self.assertEqual(self.reply("f1", "  "), (1, "say something: the text is empty"))
        self.assertEqual(threadreply.reply(self.config, "api", 7, "f1", "x", thread.YOU, T0),
                         (1, "api #7: no private review of it is recorded"))
        self.assertEqual(len(thread.of(self.config["state_dir"], "api", 199)["log"]), 1, "nothing kept for those")

    def test_the_review_answers_about_a_finding_a_pass_has_since_recorded_fixed(self):
        """A review session's report (2026-10-08): a pass at the same head moved f1 and f2 into "fixed" before the
        review answered your session's message about f2, and the answer was refused ("no finding f2; its findings:
        none"), so your session never got it."""
        self.review.update(findings=[], fixed=[
            {"id": "f1", "where": "description", "problem": "The description names no ticket."},
            {"id": "f2", "where": "description", "problem": "The description says nothing of the retry."}])
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(self.review, out)
        self.assertEqual(self.reply("f2", "Already fixed before your read landed."), (0, threadreply.GOES[thread.YOU]))
        self.assertEqual(self.reply("f2", "Read it: fixed in the description.", thread.REVIEW)[0], 0)
        log = thread.of(self.config["state_dir"], "api", 199)["log"]
        self.assertEqual([(one["from"], one["to"], one["ids"]) for one in log],
                         [("you", "review", ["f2"]), ("review", "you", ["f2"])])
        self.assertEqual(self.reply("f9", "why?", thread.REVIEW),
                         (1, "api #199: no finding f9; its findings: none; fixed: f1, f2"))
        self.assertEqual(self.reply("all", "noted")[0], 1, "all: the open ones only, and none is open")
        self.assertEqual(len(thread.of(self.config["state_dir"], "api", 199)["log"]), 2, "nothing kept for those")

    def test_the_review_answers_about_a_teammates_comment_fixed_locally_by_its_id(self):
        """Errors record 4c59192c842e (2026-10-07): the review was asked to read a teammate's comment your session
        fixed locally (c14628, not one of its findings), its findings were none, and the reply command refused every
        id, so its "ready to push" never reached your session."""
        self.review.update(findings=[])
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(self.review, out)
        os.makedirs(os.path.join(self.config["state_dir"], "team-comments"))
        with open(os.path.join(self.config["state_dir"], "team-comments", "read.json"), "w") as out:
            comments = [{"id": 14628, "by": "lena"}, {"id": 14700, "by": "lena"}]   # the thread's first, a reply
            json.dump({"api#199": {"threads": [{"id": "T1", "path": "src/kafka.py", "line": 299, "by": "lena",
                                                "comments": comments}]}}, out)
        self.assertEqual(self.reply("c14628", "Read it: fixed locally, ready to push.", thread.REVIEW)[0], 0)
        self.assertEqual(self.reply("c14700", "The reply in its thread is fixed too.", thread.REVIEW)[0], 0)
        log = thread.of(self.config["state_dir"], "api", 199)["log"]
        self.assertEqual([(one["from"], one["to"], one["ids"]) for one in log],
                         [("review", "you", ["c14628"]), ("review", "you", ["c14628"])], "kept by the thread's label")
        self.assertEqual(self.reply("c999", "why?", thread.REVIEW),
                         (1, "api #199: no finding or comment c999; its findings: none; teammates' comments: c14628"))
        self.assertEqual(self.reply("c14628,f9", "why?", thread.REVIEW),
                         (1, "api #199: no finding or comment f9; its findings: none; teammates' comments: c14628"),
                         "one unknown id refuses it all, and only it is named")
        self.assertEqual(self.reply("14628", "why?", thread.REVIEW)[0], 1, "a comment is named with its c")
        pointer = (f"api #199: nothing sent: c14628 names a teammate's comment; say your word on it with "
                   f"{devtell.comment_command('api', 199)} <c-id> fixed|\"your call\"|\"not changed\" \"<why>\"")
        self.assertEqual(self.reply("c14628", "fixed locally"), (1, pointer),
                         "your session's word on a comment goes with the comment command, never as a reply")
        self.assertEqual(self.reply("f9", "why?"), (1, "api #199: no finding f9; its findings: none"),
                         "your side is not offered the comments")
        self.assertEqual(len(thread.of(self.config["state_dir"], "api", 199)["log"]), 2, "nothing kept for those")
        code, said, spawned = self.main("api", "199", "c14628", "ready to push", window="pr-watch-api-199")
        self.assertEqual((code, spawned), (0, [mock.call("api", 199)]), said)
        self.assertEqual(self.main("api", "199", "c1", "why?", window="pr-watch-api-199")[0], 1)
        self.assertEqual(self.main("api", "199", "c14628", "fixed")[0], 1, "anywhere else: your side's, refused")

    def test_the_command_run_in_a_review_window_is_the_reviews_answer_and_starts_its_run(self):
        code, said, spawned = self.main("api", "199", "f1", "it loops forever", window="pr-watch-api-199")
        self.assertEqual((code, spawned), (0, [mock.call("api", 199)]))
        self.assertTrue(said.startswith("sent to your session"), said)
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["log"][0]["from"], thread.REVIEW)
        thread.release(self.config["state_dir"], "api", 199)
        code, said, spawned = self.main("api", "199", "f1", "why?")
        self.assertEqual((code, said.strip(), len(spawned)), (0, threadreply.GOES[thread.YOU], 1),
                         "anywhere else: yours")
        code, said, spawned = self.main("api", "199", "f7", "why?")
        self.assertEqual((code, spawned), (1, []))

    def test_your_side_is_named_after_the_session_pr_watch_tells(self):
        devtell.change(self.config, "api", 199, {"told": {"session": "id-API-12", "name": "API-12", "status": "sent"}})
        self.reply("f1", "why?")
        self.assertEqual(thread.threads(thread.of(self.config["state_dir"], "api", 199))["f1"][0]["who"], "API-12")

    def test_your_sides_reply_names_the_session_it_runs_in_and_the_answer_goes_back_to_it(self):
        """2026-10-08: the card named the session told, not the one that sent the reply."""
        devtell.change(self.config, "api", 199, {"told": {"session": "id-API-12", "name": "API-12", "status": "sent"}})
        ran_in = mock.patch.object(threadreply.caller, "who")
        with ran_in as who:
            who.return_value = {"session": "id-API-7", "name": "API-7"}
            self.main("api", "199", "f1", "why?")
            who.return_value = {"session": "id-API-3", "name": ""}
            self.main("api", "199", "f1", "and this?")
            who.return_value = None
            self.main("api", "199", "f1", "fine")
            thread.release(self.config["state_dir"], "api", 199)
            who.reset_mock()
            self.main("api", "199", "f1", "it loops", window="pr-watch-api-199")
            who.assert_not_called()                       # the review's window: the review's answer
        log = thread.of(self.config["state_dir"], "api", 199)["log"]
        self.assertEqual([(one["who"], one.get("session"), one.get("for")) for one in log],
                         [("API-7", "id-API-7", None), ("an unnamed session", "id-API-3", None),
                          ("API-12", None, None), ("review", None, None)],
                         "no sender known: as before, and so its answer goes as before")
        self.reply("f1", "why?", session={"session": "id-API-7", "name": "API-7"})
        self.reply("f1", "it loops", thread.REVIEW)
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["log"][-1]["for"], "id-API-7")

    def test_the_command_is_pr_watchs_ctl_and_the_review_is_told_it_too(self):
        with open(os.path.join(REPO, "bin", "pr-watch-ctl.sh")) as source:
            self.assertIn('reply)       shift; "$PY" -B "$HERE/threadreply.py" "$@" ;;', source.read())
        self.reply("f1", "why?")
        text = threadreview.text_of(self.config, "api", 199, thread.of(self.config["state_dir"], "api", 199)["log"])
        self.assertIn(f"{threadreview.command('threadreply.py')} api 199 <id>", text)
        self.assertIn("your session (f1): why?", text)

    def test_the_command_takes_a_diff_as_a_file_or_from_stdin_and_the_other_side_reads_it_whole(self):
        """The maintainer: "this doesn't even fit in my screen", a staged diff pasted in a reply."""
        path = os.path.join(self.tmp, "f1.diff")
        with open(path, "w") as out:
            out.write(DIFF + "\n")
        self.assertEqual(fixplace.split_option(["api", "199", "f1", "fixed", "--diff", path], "--diff"),
                         (["api", "199", "f1", "fixed"], path))
        self.assertEqual(fixplace.split_option(["api", "199", "f1", "fixed"], "--diff"),
                         (["api", "199", "f1", "fixed"], None))
        self.assertEqual(fixplace.split_option(["api", "199", "f1", "fixed", "--diff"], "--diff")[1], "",
                         "named with no file")
        self.assertEqual(fixplace.split(["api", "199", "f1", "fixed", "--folder", self.tmp]),
                         (["api", "199", "f1", "fixed"], None, self.tmp))
        self.assertIsNone(fixplace.split(["api", "199", "f1", "fixed", "--diff", path, "--folder", self.tmp]),
                          "a fix has one place")
        self.assertIsNone(fixplace.read_diff(os.path.join(self.tmp, "gone.diff")))
        with mock.patch.object(sys, "stdin", io.TextIOWrapper(io.BytesIO(DIFF.encode() + b"\n+caf\xe9"))):
            self.assertEqual(fixplace.read_diff("-"), DIFF + "\n+caf\ufffd", "a byte no UTF-8 has still reads")
        with mock.patch.object(threadreply.caller, "who", return_value=None):   # a terminal, not the tests' session
            self.assertEqual(self.main("api", "199", "f1", "fixed locally", "--diff", path)[0], 0)
        log = thread.of(self.config["state_dir"], "api", 199)["log"]
        self.assertEqual((log[0]["text"], log[0]["diff"]), ("fixed locally", DIFF), "kept beside the text")
        self.assertIn(f"your session (f1): fixed locally\n\nIts diff:\n```diff\n{DIFF}\n```",
                      threadreview.text_of(self.config, "api", 199, log), "the review gets it whole")
        self.assertEqual(self.reply("f1", "staged", diff=" \n"),
                         (1, "the diff is empty: stage the change first, or leave --diff out"))
        self.assertIn("--diff <file>", devtell.answer("api", 199), "your session is told how")

    def test_the_command_takes_one_place_for_the_fix_a_folder_or_a_diff(self):
        """The maintainer, 2026-10-12: the review reads only the fix your session's reply names (bin/fixplace.py)."""
        path = os.path.join(self.tmp, "f1.diff")
        with open(path, "w") as out:
            out.write(DIFF + "\n")
        for args in (("--folder", self.tmp, "--diff", path), ("--folder",)):
            with self.subTest(args=args):
                self.assertEqual(self.main("api", "199", "f1", "fixed locally", *args)[0], threadreply.__doc__)
        with mock.patch.object(threadreply.fixplace.localreview, "check",
                               return_value=("/work/api-199", "HEAD", "/work/api-199 is on feature/retry")) as check:
            code, said, _ = self.main("api", "199", "f1", "fixed locally", "--folder", "~/api-199")
        self.assertEqual(code, 0, said)
        self.assertEqual(check.call_args[0][1], os.path.expanduser("~/api-199"), "the folder said, made whole")
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["log"][-1]["folder"], "/work/api-199")
        self.assertIn("--folder <your worktree> or --diff <file>", devtell.answer("api", 199), "your session is told")
        with open(os.path.join(REPO, "skills", "pr-fix", "SKILL.md")) as source:
            self.assertIn('reply $REPO $PR <id> "<text>" --folder "$PWD"', source.read(),
                          "Auto-fix's session names its worktree by itself")

    # ---------- a reply as written ----------

    def test_a_reply_keeps_its_lines_its_lists_and_its_code_blocks(self):
        said = ("fixed locally, staged:\nthe retry stops\n- after 3 tries\n- `test_retry` covers it\n  and the timeout"
                "\n\n```python\nif self.tries >= 3:\n    return\n```\nready?")
        self.assertEqual(replytext.parts(said), [
            {"kind": "text", "text": "fixed locally, staged:\nthe retry stops"},
            {"kind": "list", "items": ["after 3 tries", "`test_retry` covers it\nand the timeout"], "start": None},
            {"kind": "code", "text": "if self.tries >= 3:\n    return"},
            {"kind": "text", "text": "ready?"}])
        self.assertEqual(replytext.parts("first\n\n\nsecond\n2. two\n3. three"),
                         [{"kind": "text", "text": "first"}, {"kind": "text", "text": "second"},
                          {"kind": "list", "items": ["two", "three"], "start": 2}])
        self.assertEqual(replytext.parts("look:\n~~~\nnever closed"),
                         [{"kind": "text", "text": "look:"}, {"kind": "code", "text": "never closed"}],
                         "a fence never closed runs to the end")

    def test_a_diff_in_a_reply_is_one_line_with_its_files_and_its_lines(self):
        fenced = replytext.parts(f"staged:\n```diff\n{DIFF}\n```\nok", label=replytext.STAGED)
        self.assertEqual([part["kind"] for part in fenced], ["text", "diff", "text"])
        self.assertEqual((fenced[1]["line"], fenced[1]["text"]), ("staged diff · 2 files, +6 −0", DIFF))
        pasted = replytext.parts(f"staged:\n{DIFF}\n\n- f1 fixed\n- f2 fixed")
        self.assertEqual([(part["kind"], part.get("line")) for part in pasted],
                         [("text", None), ("diff", "diff · 2 files, +6 −0"), ("list", None)],
                         "with no fence each hunk runs as long as its @@ header says")
        self.assertEqual([part["kind"] for part in replytext.parts("see:\n@@ -1,2 +1,2 @@\n a\n-b\n+c\nthat is it")],
                         ["text", "diff", "text"], "a hunk alone is a diff too")
        in_hunk = "```\ndiff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n--- old\n+new\n```"
        self.assertEqual(replytext.parts(in_hunk)[0]["line"], "diff · 1 file, +1 −1",
                         "in a hunk, a removed line that starts with --- counts")
        self.assertEqual(replytext.parts("```diff\n-a\n+b\n+c\n```")[0]["line"], "diff · +2 −1", "no file named")
        self.assertEqual(replytext.parts("fixed locally", DIFF + "\n\n", replytext.STAGED),
                         [{"kind": "text", "text": "fixed locally"},
                          {"kind": "diff", "line": "staged diff · 2 files, +6 −0", "text": DIFF}],
                         "a file's diff: last")

    # ---------- the card ----------

    def test_the_card_shows_each_findings_thread_and_a_question_that_waits_says_why_once_late(self):
        self.reply("f1", "why is this a problem?")
        shown = self.card()
        self.assertEqual(shown["threads"]["f1"], [{"who": "your session", "at": "2026-10-06T22:27:00Z",
                                                   "parts": [{"kind": "text", "text": "why is this a problem?"}]}])
        self.assertEqual(shown["waiting"], {"f1": {"since": "2026-10-06T22:27:00Z", "why": "on its way to the review"}})
        thread.given(self.config["state_dir"], "api", 199, thread.REVIEW, 1)
        self.assertEqual(self.card(T0 + timedelta(minutes=2))["waiting"]["f1"]["why"], "", "not late yet")
        with mock.patch.object(threadreview, "answering", return_value=("busy", "s-review")):
            self.assertEqual(self.card(T0 + timedelta(minutes=6))["waiting"]["f1"]["why"],
                             "the review's session runs but did not answer (busy): Open terminal shows it")
        thread.nobody(self.config["state_dir"], "api", 199, "nobody answers: tmux is not installed")   # given already
        self.assertEqual(self.card(T0 + timedelta(minutes=6))["waiting"]["f1"]["why"], "nobody answers: tmux is not installed")
        self.reply("f1", "it loops forever", thread.REVIEW, T0 + timedelta(minutes=7))
        self.assertEqual(self.card(T0 + timedelta(minutes=8))["waiting"], {}, "answered")
        self.reply("f1", "like this", thread.REVIEW, T0 + timedelta(minutes=9), DIFF)
        self.reply("f1", "staged", thread.YOU, T0 + timedelta(minutes=10), DIFF)
        replies = self.card(T0 + timedelta(minutes=10))["threads"]["f1"]
        self.assertEqual([one["parts"][-1].get("line") for one in replies],
                         [None, None, "diff · 2 files, +6 −0", "staged diff · 2 files, +6 −0"],
                         "your session's diff is its staged work; the review's a diff")

    def test_a_review_that_asks_in_its_window_instead_of_replying_shows_its_question_at_once(self):
        """2026-10-07: the review agreed, then asked "Send it to API-12 and mark f1?" in its window, which nobody
        reads; the card said "did not answer (idle)" for good."""
        self.reply("f1", "fixed locally")
        thread.given(self.config["state_dir"], "api", 199, thread.REVIEW, 1)
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        with open(os.path.join(logs, "s-review.jsonl"), "w") as out:
            for entry in ({"type": "user", "message": {"content": "pr-watch brings 1 message from API-12"}},
                          {"type": "assistant", "message": {"content": [
                              {"type": "text", "text": "The local fix closes f1. Send it to API-12 and mark f1?"}]}}):
                out.write(json.dumps(entry) + "\n")
        idle, busy = [{"session": "s-review", "busy": False}], [{"session": "s-review", "busy": True}]
        with mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")}), \
                mock.patch.object(threadreview, "window", return_value=("pr-watch-api-199", {"session": "s-review"})):
            self.assertEqual(self.card(T0 + timedelta(minutes=1), idle)["waiting"]["f1"]["why"],
                             "the review asks: Send it to API-12 and mark f1? · Open terminal to answer it",
                             "at once, not after 5 min, and never \"did not answer\"")
            self.assertEqual(self.card(T0 + timedelta(minutes=1), busy)["waiting"]["f1"]["why"], "", "busy: it goes on")

    def test_the_review_is_told_to_run_the_reply_and_the_marks_itself_and_never_to_ask_in_its_window(self):
        self.reply("f1", "fixed locally")
        text = threadreview.text_of(self.config, "api", 199, thread.of(self.config["state_dir"], "api", 199)["log"])
        self.assertIn("Nobody reads this window: never ask in it", text)
        self.assertIn("the reply and the marks below are yours to run, now, in this turn", text)
        self.assertIn("say \"ready to push\" with the reply", text)
        self.assertIn("A teammate's comment fixed locally (c<n>, not one of your findings): read it the same way and "
                      "answer with its c<n> as the <id>", text)
        self.assertIn("that session does not read this window, so never ask in it for a go-ahead", selfreview.PROMPT)

    def test_a_note_waits_for_nothing_and_a_pass_that_runs_takes_it_later(self):
        self.reply("f1", "noted, ready to push")
        self.assertEqual(self.card(T0 + timedelta(hours=1))["waiting"], {})
        self.reply("f1", "fixed locally", at=T0 + timedelta(minutes=1))
        with mock.patch.object(threadreview, "busy", return_value=True):
            self.assertEqual(self.card()["waiting"]["f1"]["why"], "it reaches the review once its pass ends")

    def test_a_new_finding_with_an_old_id_shows_only_the_replies_about_it(self):
        """Bug (2026-10-09): a review numbers new findings on from its highest id, so a fixed f1 came back as a new f1,
        and the card showed "Fixed: f1, please read it" under it, from hours before it existed."""
        def raised(hours):
            stamp = (T0 + timedelta(hours=hours)).strftime("%Y-%m-%dT%H:%M:%SZ")
            thread.reviewed(self.config["state_dir"], "api", 199, [{"id": "f1", "since": "new"}], stamp)

        def shown():
            said = threadcard.replies(thread.of(self.config["state_dir"], "api", 199)).get("f1", [])
            return [one["parts"][0]["text"] for one in said]
        self.reply("f1", "Fixed: f1, please read it")
        self.reply("f1", "read it: fixed", thread.REVIEW, T0 + timedelta(minutes=1))
        raised(4)
        self.assertEqual(shown(), [], "the earlier f1's replies are not the new f1's")
        self.reply("f1", "does the new one loop too?", at=T0 + timedelta(hours=4, minutes=1))
        self.assertEqual(shown(), ["does the new one loop too?"], "a reply after it shows")
        self.assertEqual(self.card(T0 + timedelta(hours=5))["threads"]["f1"][0]["parts"][0]["text"],
                         "does the new one loop too?", "on the card")
        raised(6)
        self.assertEqual(shown(), [], "and a third f1 starts empty again")

    def test_the_telling_line_shows_with_the_prs_auto_fix_on_or_once_something_was_told(self):
        self.assertIsNone(self.card(), "nothing to show: no thread, Auto-fix off")
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        self.assertEqual(self.card()["tell"], {"state": "none", "number": 199, "branch": BRANCH, "ticket": None, "waits": 1,
                                               "others": []},
                         "f1 waits for a session on the branch; f2 is done")
        with mock.patch.object(threadcard.settle, "of", return_value={"f1": {"state": "your call"}}):
            self.assertEqual(self.card()["tell"]["waits"], 0, "a finding gone to you is never sent: it waits for nobody")
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        devtell.change(self.config, "api", 199, {"told": {"session": "id-API-12", "name": "API-12", "at": "x",
                                                          "status": "sent"}})
        self.assertEqual(self.card()["tell"]["state"], "off", "told by Send: the line says so")
        devtell.change(self.config, "api", 199, {"told": {"session": "id-API-12", "name": "API-12", "at": "x",
                                                          "status": "failed"}})
        self.review["findings"][0]["mark"] = "fixed locally"   # nothing open, and its last message failed
        self.assertEqual(self.card()["tell"]["state"], "off", "the line stays: its Tell again sends what waits")

    # ---------- Send to my session ----------

    def press(self, **request):
        repos = [{"name": "api", "mine": [{"number": 199, "title": "Retry"}]}]
        with mock.patch.object(background, "listing", return_value={"sessions": {}}), \
                mock.patch.object(minethread.health, "sessions", return_value=[]):
            return minethread.send(self.config, repos, dict({"repo": "api", "pr": 199}, **request))

    def test_send_to_my_session_owes_the_finding_to_the_session_on_the_branch(self):
        self.assertEqual(self.press(id="f1"), (True, f"api #199: f1 to your session; no Claude session on {BRANCH} to "
                                                     "tell"))
        self.assertEqual(devtell.of(self.config, "api", 199)["findings"], ["f1"], "the next run tells it")
        self.assertEqual(self.press(id="f2"), (False, "api #199: no open finding f2"), "f2 is done")
        self.assertEqual(self.press(id="f9"), (False, "api #199: no open finding f9"))
        self.assertEqual(self.press(repo="api", pr=7), (False, "api #7 is not one of your open PRs"))

    def test_with_the_prs_auto_fix_on_a_finding_told_by_itself_is_not_sent_again(self):
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        thread.told(self.config["state_dir"], "api", 199, ["f1"], T0)
        ok, said = self.press(id="f1")
        self.assertTrue(ok)
        self.assertTrue(said.startswith("Already with your session since "), said)
        self.assertNotIn("findings", devtell.of(self.config, "api", 199), "nothing owed")
        self.reply("f1", "will do", at=T0 + timedelta(minutes=1))   # your session answered: Send is back
        self.assertTrue(self.press(id="f1")[1].startswith("api #199: f1 to your session"))

    def test_the_phone_cannot_tell_your_sessions(self):
        self.assertEqual(minethread.action(self.config, [], {"action": "thread-send", "repo": "api", "pr": 199}, True),
                         (400, {"ok": False, "message": "Your sessions are told only from the Mac itself."}))


if __name__ == "__main__":
    unittest.main()
