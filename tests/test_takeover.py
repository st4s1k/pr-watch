"""PR Watch's own session takes a PR from yours (bin/takeover.py, bin/devstart.py): with a PR's Auto-fix on, a session
of yours that has not answered for 10 min, or that ended, has the PR taken by a session Auto-fix starts; the card says
why; your session's late answer or claim is told it is taken; a teammate's comment alone starts one too. The
maintainer (2026-10-09), on a PR whose session ended overnight while a comment waited for the morning: "do we need a
dev session when we have those turned on", then "go with your pick". No sandbox: tests/test_devstart.py's setup
(temporary folders, a fake session list, fake windows, the clock given)."""
import json
import os
import re
import shlex
import sys
import unittest
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
import test_devstart as devstart_tests  # noqa: E402  (the module, not its classes: their tests run there only)
import answerclock  # noqa: E402
import answers  # noqa: E402
import claims  # noqa: E402
import commentreport  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
import fixtools  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import threadcarry  # noqa: E402
import threadhint  # noqa: E402
import threadreply  # noqa: E402
import ticketsession  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from myprs import api as myprs  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

T0, RETRY, TIE = devstart_tests.T0, devstart_tests.RETRY, devstart_tests.TIE
FakeHands, session = devstart_tests.FakeHands, devstart_tests.session
MIN = timedelta(minutes=1)
YOURS = {"session": "id-API-12", "name": "API-12", "pid": 1500}   # the session of yours, as bin/core/caller.py finds it


class FixRestart(unittest.TestCase):

    def need(self, started, work=("f1",), review=None):
        """takeover.need() for a PR's own fix session that ended, with work waiting on the PR."""
        chosen = {"sessions": [], "ended": {"name": "API-12 · Auto-fix", "at": "2026-10-07T09:00:00Z"}, "fix": True}
        with mock.patch.object(takeover, "work", return_value=list(work)), \
                mock.patch.object(takeover, "checks", return_value=[]), \
                mock.patch.object(takeover, "newer", return_value=False), \
                mock.patch.object(takeover.ticketsession, "read",
                                  return_value={"API-12": {"claimed": ticketsession.STARTED}}):
            return takeover.need({}, "api", 199, review or {}, chosen, "API-12", dict(started, session="s9"), T0, [])

    def test_a_fix_session_a_restart_of_the_mac_ended_starts_again(self):
        self.assertTrue(self.need({"bootEnded": True})["again"])

    def test_a_fix_session_that_ended_with_a_staged_fix_waiting_starts_again_and_says_what_waits(self):
        review = {"findings": [{"id": "f2", "mark": selfreview.LOCALLY}]}
        again = self.need({}, work=[], review=review)
        self.assertTrue(again["again"])
        self.assertEqual(again["why"], "started again · a staged fix")

    def test_a_fix_session_that_ended_with_a_finding_open_starts_again(self):
        self.assertTrue(self.need({})["again"])

    def test_a_fix_session_started_again_that_ends_within_30_min_asks(self):
        self.assertIsNone(self.need({"again": True, "began": "2026-10-07T08:40:00Z"}))

    def test_a_fix_session_started_again_that_ran_over_30_min_starts_again(self):
        self.assertTrue(self.need({"again": True, "began": "2026-10-07T08:20:00Z"})["again"])

    def test_a_fix_session_that_ended_with_nothing_waiting_asks(self):
        self.assertIsNone(self.need({}, work=[]))


class Takeover(devstart_tests.Setup):

    def setUp(self):
        super().setUp()
        self.found = [session("API-12", "/work/api")]             # yours, on the PR's branch: the ticket's
        self.assertEqual(self.due(), [], "yours is on it: it is told, as before")

    def told(self, ids, at=T0):
        """The findings went to your session at `at`, as bin/threadcarry.py records it."""
        thread.told(self.config["state_dir"], "api", 199, ids, at)
        devtell.change(self.config, "api", 199, {"told": {"session": "id-API-12", "name": "API-12",
                                                          "at": at.strftime("%Y-%m-%dT%H:%M:%SZ"),
                                                          "status": "delivered"}})

    def take(self, at):
        """The turn finds yours silent and the start runs: the session it launched."""
        self.assertEqual(self.due(at), [f"api #199: Auto-fix starts ABC-120's session ({takeover.QUIET})"])
        hands = FakeHands(alive=self.alive)
        self.assertEqual(devstart.run(self.config, "api", 199, at, hands), (True, "started ABC-120's session"))
        return hands.launched[0]

    def comment(self):
        """A teammate's open thread on the PR, c14701, as the check reads it."""
        said = {"id": 14701, "by": "lena", "at": "2026-10-07T08:00:00Z", "mine": False, "text": "Keep the old name.",
                "url": "https://github.com/acme/api/pull/199#discussion_r14701"}
        os.makedirs(os.path.join(self.config["state_dir"], teamcomments.FOLDER), exist_ok=True)
        with open(os.path.join(self.config["state_dir"], teamcomments.FOLDER, "read.json"), "w") as out:
            json.dump({"api#199": {"threads": [{"id": "T1", "path": "src/retry.py", "line": 3, "outdated": False,
                                                "url": said["url"], "by": "lena", "answered": False,
                                                "resolved": False, "comments": [said]}]}}, out)

    def ctl_words(self, text):
        """The pr-watch-ctl.sh words a message names, as devtell.ctl() writes them."""
        return set(re.findall(re.escape(shlex.quote(devtell.CTL)) + r" (\S+)", text))

    def runs_only_its_words(self, text, what):
        """A message to PR Watch's own fixer names pr-watch-ctl.sh only with words it may run (fixtools.CTL_WORDS)."""
        self.assertIn("ack api 199", text, f"{what}: how to answer")
        self.assertEqual(self.ctl_words(text) - set(fixtools.CTL_WORDS), set(), f"{what}: a word it may not run")
        self.assertNotIn(" wait api 199", text, what)
        self.assertNotIn("unwait", text, what)

    def sender(self, sent):
        """A send that keeps (session, text) in `sent` and says it went."""
        return lambda config, target, text: sent.append((target["session"], text)) or ("sent", "")

    def settle_findings(self):
        review = selfreview.read(self.config, "api", 199)
        for item in review["findings"]:
            item["mark"] = "not relevant"
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(review, out)

    # ---------- no answer in 10 min ----------

    def test_a_session_of_yours_silent_for_10_min_has_the_pr_taken_by_pr_watchs_own(self):
        self.told(["f1", "f2"])
        self.assertEqual(self.due(T0 + 9 * MIN), [], "9 min: still yours")
        launched = self.take(T0 + 10 * MIN)
        self.assertIn("Auto-fix is on for api #199 and API-12, the person's session, did not answer in 10 min.",
                      launched["text"])
        self.assertIn("2 open findings of the private review at 1111111.", launched["text"])
        kept = ticketsession.read(self.config)[TIE]
        self.assertEqual((kept["session"], kept["claimed"]), (launched["session"], ticketsession.STARTED),
                         "the ticket is its now, in place of yours")
        tell = self.tell()
        self.assertEqual((tell["state"], tell["because"], tell["ids"]), ("started", takeover.QUIET, ["f1", "f2"]),
                         "the card: PR Watch's own session fixes this, and why")
        self.assertNotIn("ABC-120 · Auto-fix ended", self.actions(), "not listed yet is not gone")
        self.assertEqual(self.due(T0 + 11 * MIN), [], "never a second one")
        self.found.append(session("ABC-120 · Auto-fix", self.where, sid=launched["session"]))
        tell = self.tell()
        self.assertEqual((tell["state"], tell["session"], tell["because"]), ("started", launched["session"],
                                                                             takeover.QUIET))
        self.assertEqual([one["name"] for one in tell["also"]], ["API-12"], "yours gets nothing more")

    def test_your_sessions_late_answer_and_its_claim_are_told_it_is_taken(self):
        self.told(["f1", "f2"])
        launched = self.take(T0 + 10 * MIN)
        late = T0 + 12 * MIN
        for code, said in (answers.answer(self.config, "api", 199, thread.ACK, "f1", "", YOURS, late),
                           answers.answer(self.config, "api", 199, thread.NOT_MINE, "", "not mine", YOURS, late),
                           claims.claim(self.config, "api", 199, YOURS, late),
                           threadreply.reply(self.config, "api", 199, "f1", "fixed locally", thread.YOU, late,
                                             session=YOURS),
                           commentreport.report(self.config, "api", 199, "c14701", "fixed", "renamed", now=late,
                                                session="id-API-12")):
            self.assertEqual(code, 1, said)
            self.assertEqual(said, "api #199 is taken: PR Watch's own session fixes it now, because API-12, the "
                                   f"person's session, did not answer in 10 min. Leave {RETRY} to it: change nothing "
                                   "there and answer nothing for it. The person can give it back to you on its My PRs "
                                   "card.")
        self.assertEqual(ticketsession.read(self.config)[TIE]["session"], launched["session"], "still its")
        own = {"session": launched["session"], "name": "ABC-120 · Auto-fix", "pid": 1700}
        self.assertEqual(answers.answer(self.config, "api", 199, thread.ACK, "f1", "", own, late)[0], 0,
                         "the one that took it answers")
        self.found.append(session("ABC-120 · Auto-fix", self.where, sid=launched["session"]))
        ok, _ = ticketsession.switch(self.config, "api", 199, "id-API-12", found=self.found)
        self.assertTrue(ok, "you can still give it back on the card")
        self.assertEqual(answers.answer(self.config, "api", 199, thread.ACK, "f2", "", YOURS, late)[0], 0)

    def test_an_answer_within_10_min_keeps_it_yours(self):
        self.told(["f1", "f2"])
        thread.answer(self.config["state_dir"], "api", 199, ["f1", "f2"], thread.ACK, "API-12", "id-API-12",
                      T0 + 5 * MIN)
        self.assertEqual((self.due(T0 + 30 * MIN), self.started), ([], []))

    def test_an_answer_while_it_starts_stops_the_start_quietly(self):
        self.told(["f1", "f2"])
        self.assertEqual(len(self.due(T0 + 10 * MIN)), 1)
        thread.answer(self.config["state_dir"], "api", 199, ["f1", "f2"], thread.ACK, "API-12", "id-API-12",
                      T0 + 10 * MIN + timedelta(seconds=30))
        hands = FakeHands(alive=self.alive)
        self.assertEqual(devstart.run(self.config, "api", 199, T0 + 11 * MIN, hands), (False, "no longer wanted"))
        self.assertEqual((hands.launched, ticketsession.read(self.config)[TIE]["session"]), ([], "id-API-12"))

    def test_a_session_you_give_the_pr_to_has_its_own_10_min(self):
        """What the one before was told and never answered is not the new one's silence."""
        self.told(["f1", "f2"])
        self.found.append(session("API-13", "/work/api"))
        ok, _ = ticketsession.switch(self.config, "api", 199, "id-API-13", found=self.found, now=T0 + 12 * MIN)
        self.assertTrue(ok)
        self.assertEqual((self.due(T0 + 12 * MIN), self.started), ([], []))

    def test_a_failing_check_alone_keeps_its_reminder(self):
        self.settle_findings()
        failingchecks.change(self.config["state_dir"], "api", 199, {"head": "1" * 40, "failing": [{"name": "test"}]})
        self.told(["check:test"])
        self.assertEqual(self.due(T0 + 10 * MIN), [], "nothing for a session started by Auto-fix to fix")
        answerclock.due(self.config, T0 + 10 * MIN)
        self.assertEqual([m["ids"] for m in thread.of(self.config["state_dir"], "api", 199)["log"]
                          if m["kind"] == thread.NUDGE], [["check:test"]])

    def test_the_checks_yours_was_told_wait_for_the_one_that_took_it_and_then_go_to_it(self):
        failingchecks.change(self.config["state_dir"], "api", 199, {"head": "1" * 40, "failing": [{"name": "test"}]})
        self.told(["f1", "f2", "check:test"])
        launched = self.take(T0 + 10 * MIN)
        sent = []
        send = lambda config, target, text: sent.append((target["session"], text)) or ("sent", "")  # noqa: E731
        threadcarry.run(self.config, "api", 199, T0 + 11 * MIN, send=send, found=self.found, look=self.look,
                        review=False)
        self.assertEqual(sent, [], "not seen running yet: nobody is told, and nothing is dropped")
        self.found.append(session("ABC-120 · Auto-fix", self.where, sid=launched["session"]))
        threadcarry.run(self.config, "api", 199, T0 + 12 * MIN, send=send, found=self.found, look=self.look,
                        review=False)
        self.assertEqual([who for who, _ in sent], [launched["session"]])
        self.assertIn("check:test", sent[0][1])

    def test_with_auto_fix_on_the_10_min_step_is_the_takeover_not_a_reminder(self):
        self.told(["f1"])
        nudges = lambda: [m for m in thread.of(self.config["state_dir"], "api", 199).get("log") or []  # noqa: E731
                          if m["kind"] == thread.NUDGE]
        answerclock.due(self.config, T0 + 10 * MIN)
        self.assertEqual(nudges(), [], "a reminder would wake the session the PR is taken from")
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        answerclock.due(self.config, T0 + 11 * MIN)
        self.assertEqual([m["ids"] for m in nudges()], [["f1"]], "Auto-fix off: the reminder, as before")

    def test_a_session_auto_fix_started_is_never_taken_from_and_is_reminded(self):
        self.found = []
        devstart.due(self.config, T0, lambda: self.found, self.look, start=lambda *pr: None)
        hands = FakeHands(alive=self.alive)
        devstart.run(self.config, "api", 199, T0, hands)
        sid = hands.launched[0]["session"]
        self.found = [session("ABC-120 · Auto-fix", self.where, sid=sid)]
        self.tell()                                                  # the ticket's since its launch: API-12 ended
        self.assertEqual(self.due(T0 + 15 * MIN), [], "its own is never taken from")
        answerclock.due(self.config, T0 + 15 * MIN)                   # its first prompt told f1 and f2 at T0
        self.assertEqual([m["ids"] for m in thread.of(self.config["state_dir"], "api", 199)["log"]
                          if m["kind"] == thread.NUDGE], [["f1", "f2"]], "it gets the reminder")

    # ---------- the words it may run ----------

    def test_pr_watchs_own_fixer_is_never_told_to_run_wait_or_unwait(self):
        """Found by the review of "PR Watch's own fixer may run only the pr-watch-ctl.sh words pr-fix answers with"
        (2026-10-13): every message ended with wait and unwait, which its list and its guard refuse."""
        failingchecks.change(self.config["state_dir"], "api", 199, {"head": "1" * 40, "failing": [{"name": "test"}]})
        self.told(["f1", "f2", "check:test"])
        launched = self.take(T0 + 10 * MIN)
        self.assertIn("2 open findings", launched["text"])
        self.runs_only_its_words(launched["text"], "its first prompt")
        own = session("ABC-120 · Auto-fix", self.where, sid=launched["session"])
        self.found.append(own)
        sent = []
        threadcarry.run(self.config, "api", 199, T0 + 12 * MIN, send=self.sender(sent), found=self.found,
                        look=self.look, review=False)
        self.assertEqual([who for who, _ in sent], [launched["session"]])
        self.assertIn("check:test", sent[0][1])
        self.runs_only_its_words(sent[0][1], "a carried message")
        answer = {"kind": thread.REPLY, "who": "the review", "ids": ["f1"], "text": "Checked the staged fix: agreed."}
        text_of = threadcarry.carried_text(self.config, "api", 199)    # an answer to its own reply (threadsender)
        self.runs_only_its_words(text_of([answer], own), "an answer to its reply")
        self.assertIn("unwait api 199", text_of([answer], YOURS), "a session of yours may still mark the story")
        devtell.change(self.config, "api", 199, {"told": None})       # its messages did not reach it: the hook's way
        kept = ticketsession.read(self.config)[devstart_tests.TIE]       # the story's session in api
        with mock.patch.object(threadhint.prwatch, "session_repo", return_value=self.config["repos"][0]), \
                mock.patch.object(threadhint.devsession, "branch_of", return_value=RETRY):
            heard = threadhint.line(self.config, launched["session"], self.where, T0 + 13 * MIN)
            self.assertIn("The retry never stops.", heard)
            self.runs_only_its_words(heard, "the hook's line")
            ticketsession.change(self.config, devstart_tests.TIE, dict(kept, session="id-cleared"))   # a /clear: a new id
            heard = threadhint.line(self.config, "id-cleared", self.where, T0 + 14 * MIN)
            self.assertIn("The retry never stops.", heard)
            self.runs_only_its_words(heard, "the hook's line after a /clear")

    def test_a_session_of_yours_is_still_told_how_to_mark_the_story_waiting(self):
        sent = []
        threadcarry.run(self.config, "api", 199, T0, send=self.sender(sent), found=self.found, look=self.look,
                        review=False)
        self.assertEqual([who for who, _ in sent], ["id-API-12"])
        for word in ('wait api 199 "<who>" "<what>" [--link <url>]', "unwait api 199"):
            self.assertIn(word, sent[0][1])

    # ---------- your session gone ----------

    def test_the_tickets_session_of_yours_ended_and_pr_watchs_own_takes_it_after_the_wait(self):
        self.found = []                                              # API-12 ended
        self.assertEqual(self.due(T0 + MIN), ["api #199: Auto-fix starts ABC-120's session (API-12 ended)"])
        hands = FakeHands(alive=self.alive)
        self.assertEqual(devstart.run(self.config, "api", 199, T0 + MIN, hands)[0], True)
        self.assertIn("and API-12 ended.", hands.launched[0]["text"])
        kept = ticketsession.read(self.config)[TIE]
        self.assertEqual((kept["session"], kept.get("ended")), (hands.launched[0]["session"], None),
                         "the card no longer asks which session is next")
        self.assertEqual(self.tell()["because"], "API-12 ended")

    def test_with_the_wait_a_session_may_claim_it_first(self):
        self.found = []
        with mock.patch.object(devstart.claimwait, "WAIT", timedelta(minutes=10)):
            self.assertEqual(self.due(T0 + MIN), [], "the wait starts")
            self.found = [session("API-12", "/work/api")]          # back again: the ticket's
            self.assertEqual(self.due(T0 + 12 * MIN), [])
        self.assertEqual(self.started, [])

    # ---------- teammates' comments ----------

    def test_a_teammates_comment_alone_starts_it_and_its_first_prompt_names_the_comment(self):
        self.settle_findings()
        self.comment()
        ticketsession.change(self.config, TIE, None)           # nobody on the ticket
        self.found = []
        self.assertEqual(self.due(T0 + MIN), ["api #199: Auto-fix starts ABC-120's session (nobody was on it)"],
                         "a comment alone starts one now")
        self.assertEqual(self.tell()["state"], "starting", "the card shows it for a comment alone")
        hands = FakeHands(alive=self.alive)
        self.assertEqual(devstart.run(self.config, "api", 199, T0 + MIN, hands), (True, "started ABC-120's session"))
        text = hands.launched[0]["text"]
        self.assertIn("Teammates' comments wait for you (c14701)", text)
        self.assertNotIn("0 open findings", text)
        self.runs_only_its_words(text, "its first prompt, a comment alone")
        self.assertEqual(self.tell()["ids"], ["c14701"])
        self.assertEqual(teamcomments.pending(self.config["state_dir"], "api", 199), ["c14701"],
                         "told by the carry once it is listed, never marked told by the start")

    def test_the_comments_your_session_was_told_go_again_to_the_one_that_took_it(self):
        self.comment()
        self.assertEqual([one["label"] for one in teamcomments.take(self.config["state_dir"], "api", 199)],
                         ["c14701"], "told to yours")
        self.assertEqual(teamcomments.pending(self.config["state_dir"], "api", 199), [])
        self.told(["f1", "f2"])
        self.take(T0 + 10 * MIN)
        self.assertEqual(teamcomments.pending(self.config["state_dir"], "api", 199), ["c14701"],
                         "the carry tells it to the session that took the PR")

    def test_a_session_that_took_it_and_whose_window_ended_unseen_gives_the_ticket_back(self):
        self.told(["f1", "f2"])
        self.take(T0 + 10 * MIN)
        self.alive.clear()
        devstart.due(self.config, T0 + 60 * MIN, lambda: None)      # never seen running: however late
        self.assertEqual(devstart.read(self.config)[TIE]["state"], "failed")
        self.assertEqual(ticketsession.read(self.config), {}, "the ticket chooses again")


if __name__ == "__main__":
    unittest.main()
