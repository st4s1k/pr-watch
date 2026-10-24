"""Your session's word on a failing check (bin/threadreply.py, bin/devtell.py carried(), bin/thread/ waiting()): a
message that carries only failing checks ends with the protocol and the check's own answer, never "Answer each
finding"; `reply <repo> <pr> check:<name> "<text>"` keeps the word under a check failing now, the card shows it there,
and no review gets it. Errors record 3ab0e58562f7 (2026-10-12, trading #198): "there is no way to send 'noted, no
change' for a check". No sandbox: temporary folders, a fake session list, the clock given."""
import io
import os
import sys
import unittest
from contextlib import redirect_stdout
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
import test_sessionprotocol as protocol_tests  # noqa: E402  (the module, not its classes: their tests run there only)
from test_sessionprotocol import BRANCH, MIN, T0, checktell, devtell, selfreview, thread, threadreply, who  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
import localreview  # noqa: E402
import threadcard  # noqa: E402

WORD = "noted, no change: not this PR"
EACH_FINDING = "Answer each finding with one command"


class CheckWord(protocol_tests.Setup):

    def setUp(self):
        super().setUp()
        failingchecks.change(self.config["state_dir"], "api", 199, {"head": "abc1234", "failing": [
            {"name": "labeler", "required": False, "at": "2026-10-08T14:40:00Z"}]})

    def tell_check(self, at=T0):
        """The check's message, as checktell.found() keeps it for the session (kind CHECK, id check:labeler)."""
        reading = {"verdict": "Not the PR: the size label only.", "details": "- What failed: size L"}
        checktell.tell(self.config, "api", 199, "labeler", {"name": "labeler", "required": False}, reading, "abc1234",
                       at)
        return [one for one in thread.of(self.config["state_dir"], "api", 199)["log"] if one["kind"] == thread.CHECK]

    def reply(self, said, text, sender=thread.YOU, at=T0 + MIN, diff=None):
        return threadreply.reply(self.config, "api", 199, said, text, sender, at, diff, who("API-12"))

    def log(self):
        return thread.of(self.config["state_dir"], "api", 199).get("log") or []

    # ---------- the message ----------

    def test_a_check_github_does_not_require_is_never_split_over_and_no_pass_s_reading_is_made_up(self):
        """Item: "A check GitHub does not require gets no failing-check pass, and no pass ever suggests splitting a
        PR". Given to a session on the card, the labeler goes with no pass's reading: its message says only that it
        failed, and never to split the PR."""
        text = checktell.message("api", 199, "labeler", {"name": "labeler", "required": False}, {}, "abc1234")
        self.assertTrue(text.startswith("labeler failed at abc1234.\n\nNot required: it does not block the merge, "
                                        "and the PR is never split over it."), text)
        self.assertNotIn("The failing-check pass read it", text)
        read = checktell.message("api", 199, "test", {"name": "test", "required": True},
                                 {"verdict": "the PR.", "details": "- x"}, "abc1234")
        self.assertTrue(read.startswith("test failed (required) at abc1234. The failing-check pass read it: the PR."
                                        "\n\n- x\n\nA red required check is yours to fix"), read)

    def test_a_message_of_one_failing_check_ends_with_its_own_answer_and_no_finding_line(self):
        text = devtell.carried("api", 199, BRANCH, self.tell_check(), True)
        self.assertNotIn(EACH_FINDING, text)
        self.assertNotIn("Auto-fix is on: for each finding", text, "no finding's line for a check")
        self.assertIn(f"{devtell.command('api', 199)} check:<name> \"<what you say>\"", text)
        self.assertIn("goes to no review: none answers a check", text)
        self.assertIn("ack api 199 check:labeler", text, "the check's own claim, as before")
        self.assertTrue(text.endswith(devtell.protocol("api", 199)), "the protocol last")

    def test_a_message_with_a_finding_and_a_check_says_both(self):
        answer = {"kind": thread.REPLY, "who": "review", "ids": ["f1"], "text": "Agreed: stage it."}
        text = devtell.carried("api", 199, BRANCH, [answer] + self.tell_check(), True)
        self.assertIn(EACH_FINDING, text)
        self.assertIn("Auto-fix is on: for each finding", text)
        self.assertIn("check:<name>", text)
        self.assertLess(text.index(EACH_FINDING), text.index("check:<name>"))

    def test_a_reminder_about_a_check_alone_names_no_finding(self):
        nudge = {"kind": thread.NUDGE, "who": "PR Watch", "ids": ["check:labeler"], "text": "check:labeler waits"}
        text = devtell.carried("api", 199, BRANCH, [nudge], True)
        self.assertNotIn(EACH_FINDING, text)
        self.assertIn("check:<name>", text)

    def test_a_reminder_about_a_finding_and_a_check_says_both(self):
        nudge = {"kind": thread.NUDGE, "who": "PR Watch", "ids": ["f1", "check:labeler"], "text": "f1, check:labeler"}
        text = devtell.carried("api", 199, BRANCH, [nudge], True)
        self.assertIn(EACH_FINDING, text)
        self.assertIn("check:<name>", text)

    # ---------- the reply command ----------

    def test_your_sessions_word_on_a_failing_check_is_kept_under_it_and_no_review_gets_it(self):
        self.tell_check()
        self.told(["check:labeler"])
        thread.answer(self.config["state_dir"], "api", 199, ["check:labeler"], thread.ACK, "API-12", "id-API-12", T0)
        self.assertEqual(self.reply("check:labeler", WORD),
                         (0, threadreply.KEPT.format(checks="check:labeler")))
        said = self.log()[-1]
        self.assertEqual((said["from"], said["to"], said["ids"], said["text"]),
                         (thread.YOU, thread.PR_WATCH, ["check:labeler"], WORD))
        entry = thread.of(self.config["state_dir"], "api", 199)
        self.assertEqual(thread.due(entry, thread.REVIEW)[0], [], "nothing for any review")
        shown = threadcard.replies(entry)["check:labeler"]
        self.assertEqual([(one["who"], one["parts"][0]["text"]) for one in shown], [("API-12", WORD)], "on the card")
        self.assertEqual(self.owners(clock={})["check:labeler"]["kind"], "on it", "the ack and its owner stay")
        self.assertEqual(self.answers()["check:labeler"]["word"], thread.ACK)

    def test_a_question_on_a_check_waits_for_no_review(self):
        self.assertEqual(self.reply("check:labeler", "is this check needed?")[0], 0)
        self.assertEqual(thread.waiting(thread.of(self.config["state_dir"], "api", 199)), {})

    def test_a_diff_with_a_checks_word_is_not_the_fix_the_review_reads(self):
        self.assertEqual(self.reply("check:labeler", "fixed locally, staged", diff="diff --git a/x b/x\n+y")[0], 0)
        self.assertEqual(localreview.sent(self.config, "api", 199, self.review), [])

    def test_a_checks_word_that_says_fixed_needs_no_folder_of_the_fix(self):
        """No review reads a check's word (bin/fixplace.py checks only a reply about findings)."""
        self.assertEqual(threadreply.reply(self.config, "api", 199, "check:labeler", "fixed locally, staged",
                                           thread.YOU, T0 + MIN, here=self.tmp)[0], 0)
        self.assertNotIn("folder", self.log()[-1])

    def test_a_new_failure_of_the_check_does_not_show_the_word_on_the_earlier_one(self):
        self.assertEqual(self.reply("check:labeler", WORD)[0], 0)
        checktell.resend(self.config, "api", 199, ["check:labeler"], T0 + 2 * MIN)   # the same failure, moved
        self.assertIn("check:labeler", threadcard.replies(thread.of(self.config["state_dir"], "api", 199)))
        self.tell_check(T0 + 3 * MIN)                      # its next failure, told anew
        self.assertNotIn("check:labeler", threadcard.replies(thread.of(self.config["state_dir"], "api", 199)))

    def test_a_pr_with_no_private_review_still_takes_a_word_on_its_check(self):
        os.remove(selfreview.record_path(self.config, "api", 199))
        self.assertEqual(self.reply("check:labeler", WORD)[0], 0)
        self.assertEqual(self.reply("check:lint", WORD),
                         (1, "api #199: no finding or failing check check:lint; its findings: none; failing checks: "
                             "check:labeler"))
        self.assertEqual(self.reply("f1", WORD), (1, "api #199: no private review of it is recorded"))

    def test_a_matrix_jobs_name_with_a_comma_is_one_check(self):
        matrix = {"failing": [{"name": "test (ubuntu-latest, 3.12)"}]}
        failingchecks.change(self.config["state_dir"], "api", 199, matrix)
        self.assertEqual(self.reply("check:test (ubuntu-latest, 3.12)", WORD)[0], 0)
        self.assertEqual(self.log()[-1]["ids"], ["check:test (ubuntu-latest, 3.12)"])

    def test_a_reply_on_a_finding_and_a_check_sends_the_finding_and_keeps_the_check(self):
        code, said = self.reply("f1,check:labeler", "fixed locally")
        self.assertEqual(code, 0)
        self.assertIn(threadreply.KEPT.format(checks="check:labeler"), said)
        self.assertEqual([(one["to"], one["ids"]) for one in self.log()],
                         [(thread.REVIEW, ["f1"]), (thread.PR_WATCH, ["check:labeler"])])

    def test_a_check_not_failing_now_is_refused_and_the_failing_ones_are_listed(self):
        self.assertEqual(self.reply("check:test", WORD),
                         (1, "api #199: no finding or failing check check:test; its findings: f1, f2; failing checks: "
                             "check:labeler"))
        failingchecks.change(self.config["state_dir"], "api", 199, {"failing": []})   # green
        self.assertEqual(self.reply("check:labeler", WORD),
                         (1, "api #199: no finding or failing check check:labeler; its findings: f1, f2; failing "
                             "checks: none"))
        self.assertEqual(self.log(), [], "nothing kept")

    def test_the_review_cannot_answer_a_check(self):
        code, said = self.reply("check:labeler", "not mine to say", sender=thread.REVIEW)
        self.assertEqual(code, 1)
        self.assertNotIn("failing checks", said)
        self.assertEqual(self.log(), [])

    def test_the_command_on_a_check_alone_starts_no_carry(self):
        out = io.StringIO()
        with mock.patch.object(sys, "argv", ["threadreply.py", "api", "199", "check:labeler", WORD]), \
                mock.patch.dict(os.environ, {"PR_WATCH_BACKGROUND": ""}), \
                mock.patch.object(threadreply.prwatch, "load", return_value=self.config), \
                mock.patch.object(threadreply.closedpr.github, "once", return_value={"state": "OPEN"}), \
                mock.patch.object(threadreply.caller, "who", return_value=who("API-12")), \
                mock.patch.object(threadreply.threadcarry, "spawn") as spawn, redirect_stdout(out), \
                self.assertRaises(SystemExit) as done:
            threadreply.main()
        self.assertEqual(done.exception.code, 0, out.getvalue())
        spawn.assert_not_called()


if __name__ == "__main__":
    unittest.main()
