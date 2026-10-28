"""Review and dev sessions follow one protocol (bin/core/caller.py, bin/claims.py, bin/answers.py, bin/answerclock.py,
bin/owners.py, bin/checktell.py, bin/devsession/claimwait.py, bin/teamcomments/ told.waiting()): a session claims its PR, every
message gets an answer or turns red, and every open item has an owner. The maintainer (2026-10-08): "I see yellow and
red, and I don't see anybody fixing it", "I don't see a robust communication protocol between review and dev
sessions", then "ok" to the mockup mockups/session-protocol (4 states, 10 min nudge, 20 min red). No sandbox:
temporary folders, a fake session list, a fake re-run and notifier, and the clock given."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import answerclock  # noqa: E402
import answers  # noqa: E402
from myprs import api as myprs  # noqa: E402
import checkpass  # noqa: E402
import checktell  # noqa: E402
import claims  # noqa: E402
from devsession import claimwait  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
from core import caller, messenger  # noqa: E402
from reviews import api as reviews, messages  # noqa: E402
from health import api as health, sessionlist  # noqa: E402
import owners  # noqa: E402
import selfreview  # noqa: E402
import tellcard  # noqa: E402
import threadcarry  # noqa: E402
import threadreply  # noqa: E402
from tickets import ticketroot  # noqa: E402
import ticketsession  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 8, 14, 52, tzinfo=timezone.utc)
BRANCH = "feature/retry"                               # no ticket key: the PR is its own ticket, "api#199"
MIN = timedelta(minutes=1)


def session(name, cwd="/work/api", since="2026-10-08T14:00:00Z", **more):
    return dict({"pid": 1000 + sum(map(ord, name)), "session": f"id-{name}", "name": name, "cwd": cwd, "busy": False,
                 "tmux": "", "pr_watch": False, "headless": False, "messaging": True, "since": since,
                 "socket": f"/tmp/cc-socks/{name}.sock", "started": 1}, **more)


def who(name):
    return {"session": f"id-{name}", "name": name, "pid": 1000 + sum(map(ord, name))}


class Setup(unittest.TestCase):
    """A PR, api #199, with two findings and Auto-fix on, a fake session list and the helpers the tests share (also
    tests/test_promptwait.py's)."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        for target, name, value in ((ticketroot, "spawn", mock.Mock(side_effect=AssertionError("Jira asked"))),
                                    (sessionlist, "FOLDER", os.path.join(self.tmp, "sessions"))):
            patcher = mock.patch.object(target, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "tickets_dir": os.path.join(self.tmp, "tickets"),
                       "reference_repos": [], "auto_review": {}, "auto_fix": {"on": True},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        self.review = {"head": "1" * 40, "branch": BRANCH, "findings": [
            {"id": "f1", "severity": "critical", "file": "src/retry.py", "problem": "The retry never stops."},
            {"id": "f2", "file": "src/db.py", "problem": "The connection leaks."}]}
        self.keep_review()
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        self.found = [session("API-12", since="2026-10-08T14:40:00Z"), session("API-7", "/work/api-2")]

    def keep_review(self):
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(self.review, out)

    def settle_findings(self):
        for finding in self.review["findings"]:
            finding["mark"] = "done"                      # fixed and settled: the card shows them done
        self.keep_review()

    def comment(self, at):
        """A teammate's new thread on the PR, c14701, read by the check and told to the session (bin/teamcarry.py)."""
        said = {"id": 14701, "by": "lena", "at": at.strftime("%Y-%m-%dT%H:%M:%SZ"), "mine": False,
                "url": "https://github.com/acme/api/pull/199#discussion_r14701", "text": "Keep the old name here."}
        os.makedirs(os.path.join(self.config["state_dir"], teamcomments.FOLDER), exist_ok=True)
        with open(os.path.join(self.config["state_dir"], teamcomments.FOLDER, "read.json"), "w") as out:
            json.dump({"api#199": {"threads": [{"id": "T1", "path": "src/retry.py", "line": 3, "outdated": False,
                                                "url": said["url"], "by": "lena", "answered": False,
                                                "resolved": False, "comments": [said]}]}}, out)
        self.assertEqual([one["label"] for one in teamcomments.take(self.config["state_dir"], "api", 199)],
                         ["c14701"])

    def answers(self):
        return thread.answers_of(thread.of(self.config["state_dir"], "api", 199))

    def look(self, folder):
        return {"/work/api": ("api", BRANCH), "/work/api-2": ("api", BRANCH)}.get(folder, (None, ""))

    def chosen(self, now=T0):
        return ticketsession.chosen(self.config, "api", 199, self.review, self.found, self.look, now)

    def told(self, ids, at=T0, name="API-12"):
        thread.told(self.config["state_dir"], "api", 199, ids, at)
        devtell.change(self.config, "api", 199, {"told": {"session": f"id-{name}", "name": name,
                                                          "at": at.strftime("%Y-%m-%dT%H:%M:%SZ"),
                                                          "status": "delivered"}})

    def owners(self, clock=None, line=None, prompted=None):   # as dashboard/threadcard.py asks
        entry = thread.of(self.config["state_dir"], "api", 199)
        return owners.of("api", self.review, entry, answerclock.of(self.config, "api", 199) if clock is None else clock,
                         line or {"state": "telling", "name": "API-12", "session": "id-API-12"},
                         failing=checktell.failing_names(self.config, "api", 199),
                         comments=teamcomments.waiting(self.config["state_dir"], "api", 199), prompted=prompted)


class Protocol(Setup):

    def test_an_owner_line_names_a_session_without_its_repo_and_with_what_tells_it_from_a_twin(self):
        self.assertEqual([owners.short(name, "web") for name in ("API-12-web", "API-12-web · web-2", "", "web")],
                         ["API-12", "API-12 · web-2", "your session", "web"])

    def test_a_session_restarted_for_an_update_stays_the_tickets_and_is_told_once_listed_again(self):
        """2026-10-27: a restart changes the process; while the session was not listed it was marked ended, and the
        finding raised meanwhile went nowhere."""
        claims.claim(self.config, "api", 199, who("API-12"), T0 + MIN)
        ticketsession.restarting(self.config, "id-API-12", T0 + 2 * MIN)
        gone = [one for one in self.found if one["name"] != "API-12"]
        chosen = ticketsession.chosen(self.config, "api", 199, self.review, gone, self.look, T0 + 3 * MIN)
        self.assertEqual((chosen["sessions"], chosen["ended"]), ([], None), "nobody is told meanwhile, none is ended")
        self.assertNotIn("ended", ticketsession.read(self.config)["api#199"])
        back = [session("API-12", pid=77, since="2026-10-08T14:40:00Z")] + gone
        chosen = ticketsession.chosen(self.config, "api", 199, self.review, back, self.look, T0 + 4 * MIN)
        self.assertEqual(chosen["sessions"][0]["session"], "id-API-12", "the finding goes to it after the restart")
        kept = ticketsession.read(self.config)["api#199"]
        self.assertEqual((kept["pid"], "restarting" in kept), (77, False), "the record is on the new process")
        ticketsession.restarting(self.config, "id-API-12", T0 + 5 * MIN)
        chosen = ticketsession.chosen(self.config, "api", 199, self.review, gone, self.look, T0 + 20 * MIN)
        self.assertTrue(chosen["ended"], "a restart that never came back ends it after a while")

    # ---------- claim ----------

    def test_a_claim_ties_the_pr_by_session_id_and_wins_over_pr_watchs_pick(self):
        first = self.chosen()
        self.assertEqual((first["sessions"][0]["session"], first["claimed"]), ("id-API-12", None),
                         "PR Watch picks the most recent one on it, and only proposes it")
        code, said = claims.claim(self.config, "api", 199, who("API-7"), T0 + MIN)
        self.assertEqual(code, 0, said)
        after = self.chosen(T0 + 2 * MIN)
        self.assertEqual(after["sessions"][0]["session"], "id-API-7", "the claim wins")
        self.assertEqual(after["claimed"], {"by": "session", "at": "2026-10-08T14:53:00Z"})
        line = tellcard.card(self.config, "api", 199, BRANCH, after["sessions"], claimed=after["claimed"])
        self.assertEqual((line["state"], line["name"], line["claimed"]["by"], line["number"]),
                         ("telling", "API-7", "session", 199))
        self.found = [session("API-12", since="2026-10-08T15:00:00Z"), session("API-7", "/work/api-2")]
        self.assertEqual(self.chosen(T0 + 9 * MIN)["sessions"][0]["session"], "id-API-7",
                         "a more recent session never takes it over")
        self.assertEqual(claims.claim(self.config, "api", 199, None)[0], 1, "a terminal claims nothing")
        claims.claim(self.config, "api", 199, who("API-12"), T0 + 10 * MIN)
        self.assertEqual(self.chosen(T0 + 11 * MIN)["sessions"][0]["session"], "id-API-12",
                         "a claim replaces another session's claim")

    def test_unclaim_lets_the_pr_go_and_pr_watch_never_picks_that_session_for_it_again(self):
        claims.claim(self.config, "api", 199, who("API-12"), T0)
        self.assertEqual(claims.unclaim(self.config, "api", 199, who("API-7"), T0)[0], 1, "only its own claim")
        code, said = claims.unclaim(self.config, "api", 199, who("API-12"), T0 + MIN)
        self.assertEqual(code, 0, said)
        self.assertEqual(devtell.of(self.config, "api", 199)["refused"]["id-API-12"]["word"], "unclaimed")
        self.assertEqual(self.chosen(T0 + 2 * MIN)["sessions"][0]["session"], "id-API-7",
                         "the next pick skips the one that let it go")
        claims.claim(self.config, "api", 199, who("API-12"), T0 + 3 * MIN)
        self.assertNotIn("id-API-12", devtell.of(self.config, "api", 199).get("refused") or {},
                         "a claim takes it back")

    def test_the_caller_is_the_session_of_the_nearest_ancestor_with_a_session_file(self):
        folder = sessionlist.FOLDER
        os.makedirs(folder)
        with open(os.path.join(folder, "4000.json"), "w") as out:
            json.dump({"pid": 4000, "sessionId": "id-API-7"}, out)
        table = {os.getpid(): 5000, 5000: 4000, 4000: 3000, 3000: 1}
        self.assertEqual(caller.session_id(health, {}, table), "id-API-7")
        self.assertEqual(caller.session_id(health, {"CLAUDE_CODE_SESSION_ID": "id-env"}, {os.getpid(): 1}), "id-env",
                         "no session file above it: Claude Code's own variable")
        self.assertIsNone(caller.session_id(health, {}, {os.getpid(): 1}), "a terminal")
        rows = [dict(session("API-7", pid=4000, started=1), name="old name"), session("API-7", pid=4100, started=2)]
        self.assertEqual(caller.who(health, rows, {}, table)["name"], "API-7", "the newest process names it")

    # ---------- address by session ----------

    def test_a_message_goes_to_the_newest_process_of_the_session_and_never_to_a_gone_one(self):
        rows = [session("API-12", pid=1, started=1, socket="/tmp/cc-socks/1.sock"),
                session("API-12", pid=2, started=2, socket="/tmp/cc-socks/2.sock"),
                dict(session("API-12-copy", pid=3, started=3, socket="/tmp/cc-socks/3.sock"), name="API-12")]
        self.assertEqual(messenger.socket_of({"session": "id-API-12"}, health, rows), "/tmp/cc-socks/2.sock",
                         "the newest process of that id, never another session with the same name")
        self.assertEqual(messages.send(self.config, {"session": "id-gone", "name": "API-9", "cwd": "/w"}, "hi",
                                      found=rows), ("not reached", messenger.GONE))
        self.assertNotIn("ListAgents", messenger.TOOLS)

    def test_every_message_says_how_to_claim_and_how_to_answer(self):
        said = devtell.first("api", 199, self.review, BRANCH, True)
        for word in ("ack api 199", "not-mine api 199", "claim api 199", "unclaim api 199", "reply api 199",
                     "wait api 199 \"<who>\" \"<what>\" [--link <url>]", "unwait api 199"):   # a story that waits for someone
            self.assertIn(word, said)

    # ---------- answer or escalate ----------

    def test_no_answer_gets_one_nudge_at_10_min_then_red_and_one_notification_at_20(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")   # on, PR Watch's own takes it: test_takeover
        self.told(["f1", "f2"])
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            self.assertEqual(answerclock.due(self.config, T0 + 9 * MIN), [])
            nudges = lambda: [m for m in thread.of(self.config["state_dir"], "api", 199).get("log") or []   # noqa
                              if m["kind"] == thread.NUDGE]
            self.assertEqual(nudges(), [])
            answerclock.due(self.config, T0 + 10 * MIN)
            self.assertEqual([(m["to"], m["ids"]) for m in nudges()], [(thread.YOU, ["f1", "f2"])], "one nudge")
            self.assertIn("ack, not-mine", nudges()[0]["text"])
            answerclock.due(self.config, T0 + 15 * MIN)
            self.assertEqual(len(nudges()), 1, "only one")
            notify.assert_not_called()
            answerclock.due(self.config, T0 + 20 * MIN)
            answerclock.due(self.config, T0 + 25 * MIN)
            self.assertEqual(notify.call_count, 1, "one notification")
            self.assertIn("API-12 has not answered f1 and f2 for 20 min.", notify.call_args[0][1])
            self.assertEqual(notify.call_args[1]["subtitle"], "#199 is stuck.")
            self.assertEqual(notify.call_args[1]["card"], "api/199", "a click opens the PR's card in the dashboard")
        shown = self.owners()
        self.assertEqual((shown["f1"]["kind"], shown["f1"]["who"], shown["f1"]["acts"], shown["f1"]["ids"]),
                         ("stuck", "API-12", "stuck", ["f1", "f2"]))
        self.assertEqual((shown["f2"]["kind"], shown["f2"]["nudged"]), ("stuck", "2026-10-08T15:02:00Z"))
        thread.answer(self.config["state_dir"], "api", 199, ["f1"], thread.ACK, "API-12", "id-API-12", T0 + 26 * MIN)
        shown = self.owners(clock={})
        self.assertEqual((shown["f1"]["kind"], shown["f2"]["kind"]), ("on it", "sent"), "ack: on it; f2 still owed")

    def test_the_review_owes_its_answer_on_the_same_clock(self):
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f2"], "why does it leak?", T0)
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 10 * MIN)
            log = thread.of(self.config["state_dir"], "api", 199)["log"]
            self.assertEqual((log[-1]["kind"], log[-1]["to"], log[-1]["ids"]), (thread.NUDGE, thread.REVIEW, ["f2"]))
            self.assertIn("since 14:52 (UTC)", log[-1]["text"])
            self.assertIn("you (f2): why does it leak?", log[-1]["text"], "it quotes it: a new window never had it")
            answerclock.due(self.config, T0 + 20 * MIN)
            self.assertIn("the review has not answered f2", notify.call_args[0][1])
        self.assertEqual(self.owners()["f2"]["kind"], "review stuck")

    def test_the_review_owes_nothing_while_its_pass_runs(self):
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f2"], "why does it leak?", T0)
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify, \
                mock.patch.object(answerclock.threadreview, "busy", return_value=True):
            answerclock.due(self.config, T0 + 25 * MIN)
            notify.assert_not_called()
        self.assertEqual([m for m in thread.of(self.config["state_dir"], "api", 199)["log"]
                          if m["kind"] == thread.NUDGE], [], "it answers once the pass ends")

    def test_replies_on_earlier_findings_owe_nothing_on_a_new_reviews_findings_of_the_same_ids(self):
        """Bug (PR 90, 2026-10-08): your session replied on f1 and f2, a pass fixed them all, and the next pass
        numbered its new findings f1 and f2 again; the clock read the old replies as owed on them, nudged the review
        five seconds later with no message text, and turned them red at once. An earlier f1 told and never answered
        did the same on your side."""
        state = self.config["state_dir"]
        for ids, text in ((["f1"], "Fixed: f1, please read it"), (["f2"], "why does it leak?")):
            thread.say(state, "api", 199, thread.YOU, thread.REVIEW, ids, text, T0)
        self.told(["f1"], T0 + MIN)                       # told again, and not answered
        self.review["findings"] = []                      # a pass fixed them all
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(self.review, out)
        later, head = T0 + 240 * MIN, "2" * 40
        draft = {"head": head, "summary": "two new", "findings": [
            {"file": "src/retry.py", "line": 4, "problem": "The retry has no delay."},
            {"file": "src/db.py", "line": 9, "problem": "The pool is never closed."}]}
        for path, value in ((selfreview.start_path(self.config, "api", 199), {"head": head, "branch": BRANCH}),
                            (selfreview.draft_path(self.config, "api", 199), draft)):
            with open(path, "w") as out:
                json.dump(value, out)
        with mock.patch.object(selfreview.prwatch, "clock", return_value=later):
            code, said = selfreview.end(self.config, self.config["repos"][0], 199)
        self.assertEqual(code, 0, said)
        self.review = selfreview.read(self.config, "api", 199)
        self.assertEqual([one["id"] for one in self.review["findings"]], ["f1", "f2"], "the ids used again")
        nudges = lambda: [m for m in thread.of(state, "api", 199)["log"] if m["kind"] == thread.NUDGE]  # noqa: E731
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, later + timedelta(seconds=5))
            answerclock.due(self.config, later + 25 * MIN)
            notify.assert_not_called()
        self.assertEqual((nudges(), thread.waiting(thread.of(state, "api", 199))), ([], {}), "nothing owed, no nudge")
        self.assertEqual(answerclock.of(self.config, "api", 199), {}, "no red")
        thread.say(state, "api", 199, thread.YOU, thread.REVIEW, ["f1"], "Does the retry need a delay here?",
                   later + MIN)
        with mock.patch.object(answerclock.prwatch, "notify_by_rule"):
            answerclock.due(self.config, later + 11 * MIN)
        self.assertEqual([m["ids"] for m in nudges()], [["f1"]], "a reply on the new f1 is owed")
        self.assertIn("since 18:53 (UTC)", nudges()[0]["text"])
        self.assertIn("you (f1): Does the retry need a delay here?", nudges()[0]["text"])
        self.assertNotIn("please read it", nudges()[0]["text"], "never the reply about the earlier f1")

    def test_a_session_you_stopped_telling_owes_nothing(self):
        self.told(["f1", "f2"])
        tellcard.press(self.config, "api", 199, "stop", "id-API-12", "API-12")
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 25 * MIN)
            notify.assert_not_called()
        self.assertEqual([m for m in thread.of(self.config["state_dir"], "api", 199).get("log") or []
                          if m["kind"] == thread.NUDGE], [], "nothing reaches it: no nudge, no red")
        with mock.patch.object(tellcard.prwatch, "clock", return_value=T0 + 60 * MIN):
            tellcard.press(self.config, "api", 199, "again", "id-API-12", "API-12")
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 61 * MIN)
            notify.assert_not_called()                    # told again: the clock starts over

    def test_not_mine_shows_its_words_and_nothing_more_goes_to_that_session(self):
        self.told(["f1", "f2"])
        self.assertEqual(answers.answer(self.config, "api", 199, thread.NOT_MINE, "", "", who("API-12"))[0], 1,
                         "it must say why")
        self.assertEqual(answers.answer(self.config, "api", 199, thread.NOT_MINE, "", "x", None)[0], 1, "a terminal")
        self.assertEqual(answers.answer(self.config, "api", 199, thread.ACK, "", "", who("API-7"))[0], 1,
                         "only the session told, or the ticket's own, answers")
        code, said = answers.answer(self.config, "api", 199, thread.NOT_MINE, "", "#199 is API-7's PR",
                                    who("API-12"), T0 + MIN)
        self.assertEqual(code, 0, said)
        tell = devtell.of(self.config, "api", 199)
        self.assertEqual(devtell.refused(tell, "id-API-12")["why"], "#199 is API-7's PR")
        self.assertIsNone(threadcarry.tellable(tell, [session("API-12")]), "nothing more goes to it")
        shown = self.owners()
        self.assertEqual((shown["f1"]["kind"], shown["f1"]["who"], shown["f1"]["why"], shown["f1"]["acts"],
                          shown["f1"]["ids"]), ("not mine", "API-12", "#199 is API-7's PR", "not mine", ["f1", "f2"]))
        line = tellcard.card(self.config, "api", 199, BRANCH, [session("API-12")], [{"session": "id-API-7"}])
        self.assertEqual((line["state"], line["refused"]["why"], line["others"]),
                         ("not mine", "#199 is API-7's PR", [{"session": "id-API-7"}]))
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 30 * MIN)
            notify.assert_not_called()
        self.assertEqual(self.chosen()["sessions"][0]["session"], "id-API-7", "PR Watch never picks it for #199")
        self.assertFalse(ticketsession.hears(self.config, "api", 199, self.review, "id-API-12", T0 + 2 * MIN),
                         "nor does the prompt hook tell it")

    def test_each_item_gets_its_own_nudge_and_notification_and_an_answer_brings_none_back(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")   # on, PR Watch's own takes it: test_takeover
        self.told(["f1"])
        thread.told(self.config["state_dir"], "api", 199, ["f2"], T0 + 5 * MIN)
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 20 * MIN)
            self.assertEqual(notify.call_count, 1)
            self.assertIn("has not answered f1 for 20 min", notify.call_args[0][1])
            thread.answer(self.config["state_dir"], "api", 199, ["f1"], thread.ACK, "API-12", "id-API-12",
                          T0 + 21 * MIN)
            answerclock.due(self.config, T0 + 22 * MIN)
            self.assertEqual(notify.call_count, 1, "f1 answered: nothing comes back for f2 before its own 20 min")
            answerclock.due(self.config, T0 + 25 * MIN)
            answerclock.due(self.config, T0 + 30 * MIN)
            self.assertEqual(notify.call_count, 2, "f2's own, once")
        nudges = [m["ids"] for m in thread.of(self.config["state_dir"], "api", 199)["log"] if m["kind"] == thread.NUDGE]
        self.assertEqual(nudges, [["f1", "f2"]], "one reminder for the items due by then")

    def test_a_check_that_turns_green_or_a_finding_marked_owes_nothing(self):
        failingchecks.change(self.config["state_dir"], "api", 199, {"head": "abc1234", "failing": [{"name": "test"}]})
        self.told(["f1", "check:test"])
        self.assertEqual(self.owners(clock={})["check:test"]["kind"], "sent")
        failingchecks.change(self.config["state_dir"], "api", 199, {"failing": []})   # green
        self.review["findings"][0]["mark"] = "done"
        self.keep_review()
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 25 * MIN)
            notify.assert_not_called()
        self.assertEqual(answerclock.of(self.config, "api", 199), {})
        self.assertNotIn("check:test", self.owners(clock={}), "a green check has no owner line")

    # ---------- a teammate's comment told ----------

    def test_an_ack_with_no_id_takes_the_comment_told_and_leaves_settled_findings_alone(self):
        """Item: "A session's ack names the comment it was told, not findings already fixed." On #194 (2026-10-09) a
        session told f1, f2, then a teammate's comment an hour after both were settled, acked with no id: the ack named
        f1, f2, never the comment, and the card looked stuck."""
        self.told(["f1", "f2"])
        self.assertEqual(answers.answer(self.config, "api", 199, thread.ACK, "", "", who("API-12"), T0 + MIN)[0], 0)
        self.settle_findings()
        settled = self.answers()
        self.comment(T0 + 90 * MIN)
        self.assertNotIn("c14701", self.owners(), "told, no answer yet: no owner line under it")
        with mock.patch.object(answers.prwatch, "log_action") as logged:
            code, said = answers.answer(self.config, "api", 199, thread.ACK, "", "", who("API-12"), T0 + 100 * MIN)
        self.assertEqual((code, said), (0, "c14701: yours; the card says you are on it"))
        self.assertEqual(logged.call_args[0][1], "api PR 199: API-12 said ack on c14701")
        kept = self.answers()
        self.assertEqual({one: kept[one] for one in ("f1", "f2")}, settled,
                         "settled findings keep their answer and time")
        self.assertEqual(kept["c14701"]["word"], thread.ACK)
        self.assertEqual(self.owners()["c14701"], {"kind": "on it", "who": "API-12", "since": "2026-10-08T16:32:00Z",
                                                   "comment": True},
                         "the card says the session is on c14701, with none of the card's moves")

    def test_an_ack_may_name_the_comment_told_by_its_label(self):
        self.told(["f1"])
        self.comment(T0 + 5 * MIN)
        self.assertEqual(answers.known(self.config, "api", 199), ["f1", "f2", "c14701"])
        code, said = answers.answer(self.config, "api", 199, thread.ACK, "c14701", "", who("API-12"), T0 + 6 * MIN)
        self.assertEqual((code, said), (0, "c14701: yours; the card says you are on it"))
        self.assertEqual(list(self.answers()), ["c14701"], "f1 and f2 untouched")

    def test_an_ack_with_no_id_and_nothing_open_is_no_error_and_lists_the_known_ids(self):
        """An ack of a report with nothing open (bin/threadsays.py) exited 1, and its session spent a round on it."""
        self.told(["f1", "f2"])
        self.settle_findings()
        self.comment(T0 + 5 * MIN)
        teamcomments.say(self.config["state_dir"], "api#199", "T1", teamcomments.FIXED, "renamed it back", "",
                         "2026-10-08T15:00:00Z", seen=14701)   # the session's word on it: no longer open
        code, said = answers.answer(self.config, "api", 199, thread.ACK, "all", "", who("API-12"), T0 + 10 * MIN)
        self.assertEqual((code, said), (0, "api #199: nothing open, no ack needed; known: f1, f2"))
        self.assertEqual(self.answers(), {}, "nothing written")
        self.assertNotIn("c14701", self.owners(), "a comment the session said fixed shows its word, not an owner")
        code, said = answers.answer(self.config, "api", 199, thread.NOT_MINE, "", "#199 is API-7's PR",
                                    who("API-12"), T0 + 11 * MIN)
        self.assertEqual(code, 0, "not-mine with nothing open still refuses the PR")
        self.assertEqual(devtell.refused(devtell.of(self.config, "api", 199), "id-API-12")["ids"], ["f1", "f2"])

    def test_a_refused_answer_lists_the_open_handed_changes_among_the_known_ids(self):
        """A session read "known: none" with a change open and thought change-done would be refused."""
        from handed import api as handed, store
        self.told(["f1", "f2"])
        self.settle_findings()
        state_dir = self.config["state_dir"]
        for what in ("one", "two", "three"):
            handed.add(state_dir, "api", 199, what, "", "API-7", "2026-10-08T15:00:00Z")
        handed.mark(state_dir, "api", 199, "h1", did="done")
        store.close(state_dir, "api", 199, ["h3"], "replaced by h4")
        code, said = answers.answer(self.config, "api", 199, thread.ACK, "all", "", who("API-12"), T0 + 10 * MIN)
        self.assertEqual((code, said), (0, "api #199: nothing open, no ack needed; known: f1, f2, h2"))

    # ---------- nobody claimed it ----------

    def test_nobody_on_it_waits_for_a_session_and_auto_fix_starts_one_after_10_min(self):
        line = tellcard.card(self.config, "api", 199, BRANCH, [], [], 2)
        self.assertEqual((line["state"], line["number"], line["waits"]), ("none", 199, 2))
        shown = self.owners(line=line)
        self.assertEqual((shown["f1"]["kind"], shown["f1"]["acts"], shown["f1"]["ids"], shown["f2"]["kind"]),
                         ("waits", "nobody", ["f1", "f2"], "waits"))
        started = []
        start = lambda *pr: started.append(pr)   # noqa: E731
        devstart.due(self.config, T0, lambda: [], self.look, start)
        devstart.due(self.config, T0 + 9 * MIN, lambda: [], self.look, start)
        self.assertEqual(started, [], "a session may claim it first")
        devstart.due(self.config, T0 + 10 * MIN, lambda: [], self.look, start)
        self.assertEqual(started, [("api", 199)])

    def test_start_a_new_one_ends_the_wait_and_a_session_clears_it(self):
        self.assertFalse(claimwait.ready(self.config, "api#199", T0))
        self.assertTrue(claimwait.ready(self.config, "api#199", T0 + 10 * MIN))
        claimwait.clear(self.config, "api#199")
        self.assertFalse(claimwait.ready(self.config, "api#199", T0 + 11 * MIN), "a new wait")
        claimwait.skip(self.config, "api#199", T0 + 11 * MIN)
        self.assertTrue(claimwait.ready(self.config, "api#199", T0 + 11 * MIN))

    # ---------- failing checks ----------

    def test_a_check_judged_flaky_is_run_again_once_per_head_and_else_goes_to_the_session(self):
        failingchecks.change(self.config["state_dir"], "api", 199, {
            "head": "abc1234", "failing": [{"name": "test", "required": True, "at": "2026-10-08T14:40:00Z",
                                            "url": "https://github.com/acme/api/actions/runs/123/job/9"}]})
        reruns = []
        ran = lambda repo, run: (reruns.append(run), (True, ""))[1]   # noqa: E731
        flaky = {"test": {"verdict": "Flaky: green and red on this same commit.", "details": "- What failed: x"}}
        repo = self.config["repos"][0]
        checks = lambda: [m for m in thread.of(self.config["state_dir"], "api", 199).get("log") or []   # noqa: E731
                          if m["kind"] == thread.CHECK]
        checktell.found(self.config, repo, 199, "abc1234", flaky, T0, rerun_it=ran)
        self.assertEqual((reruns, checks()), (["123"], []), "re-run, not told")
        checktell.found(self.config, repo, 199, "abc1234", flaky, T0 + MIN, rerun_it=ran)
        self.assertEqual(reruns, ["123"], "once per head")
        self.assertEqual(checks()[-1]["ids"], ["check:test"], "the second time it goes to the session")
        checktell.found(self.config, repo, 199, "def5678", flaky, T0 + 2 * MIN, rerun_it=ran)
        self.assertEqual(reruns, ["123", "123"], "a new head: once more")
        self.assertEqual(failingchecks.of(self.config["state_dir"], "api", 199)["reruns"]["test"],
                         {"head": "def5678", "at": "2026-10-08T14:54:00Z", "run": "123", "ok": True, "why": ""})
        broke = {"test": {"verdict": "The PR: the query plan changed.", "details": "- Fix: add the index"}}
        checktell.found(self.config, repo, 199, "fff0000", broke, T0, rerun_it=ran)
        self.assertEqual(reruns, ["123", "123"], "the PR's fault: no re-run")
        self.assertIn("The PR: the query plan changed.", checks()[-1]["text"])
        self.assertIn("A red required check is yours to fix, whoever broke it", checks()[-1]["text"])
        self.assertNotIn("If the PR caused it", checks()[-1]["text"], "required: never only when the PR caused it")
        self.assertIn("ack api 199 check:test", checks()[-1]["text"])
        refused = lambda repo, run: (False, "gh run rerun: HTTP 403")   # noqa: E731
        before = len(checks())
        checktell.found(self.config, repo, 199, "aaa1111", flaky, T0, rerun_it=refused)
        self.assertEqual(len(checks()), before + 1, "a re-run GitHub refused: told instead")

    def test_only_a_verdict_that_says_flaky_first_is_flaky_and_auto_fix_off_runs_nothing(self):
        self.assertTrue(checktell.flaky("Flaky: green and red on this same commit."))
        self.assertFalse(checktell.flaky("The PR, not flaky: the new test asserts the wrong value; a flaky retry won't help"))
        self.assertTrue(checktell.flaky("Infra: the runner died."), "a check judged infra is run again as a flaky one")
        self.assertFalse(checktell.flaky("The PR, not infra: the test asserts the wrong value"))
        self.assertFalse(checktell.flaky("Slower since 4055370 (850 → 5090 ms) and never flaky: fix the query"),
                         "a timing test that climbs is never re-run")
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        ran = mock.Mock(return_value=(True, ""))
        self.assertEqual(checktell.found(self.config, self.config["repos"][0], 199, "abc1234",
                                         {"test": {"verdict": "Flaky.", "details": "x"}}, T0, rerun_it=ran), ([], False))
        ran.assert_not_called()

    def test_a_flaky_check_that_fails_again_after_its_re_run_goes_to_the_session_once(self):
        failingchecks.change(self.config["state_dir"], "api", 199, {
            "head": "abc1234", "mine": True, "failing": [{"name": "test", "at": "2026-10-08T14:58:00Z"}],
            "found": {"test": {"verdict": "Flaky.", "details": "x", "head": "abc1234"}},
            "reruns": {"test": {"head": "abc1234", "at": "2026-10-08T14:55:00Z", "run": "1", "ok": True, "why": ""}}})
        checks = lambda: [m for m in thread.of(self.config["state_dir"], "api", 199).get("log") or []   # noqa: E731
                          if m["kind"] == thread.CHECK]
        self.assertEqual(len(checktell.again(self.config, T0 + 10 * MIN)), 1)
        self.assertIn("failed again", checks()[0]["text"])
        checktell.again(self.config, T0 + 11 * MIN)
        self.assertEqual(len(checks()), 1, "once")
        state, repo = self.config["state_dir"], self.config["repos"][0]
        read = lambda failed: failingchecks.change(state, "api", 199, {"found": {"test": {   # noqa: E731
            "verdict": "Flaky: fix the test's wait in its own small PR.", "details": "- x", "head": "abc1234",
            "failed": failed}}})
        anew = {"test": {"verdict": "Flaky: fix the test's wait in its own small PR.", "details": "- x"}}
        read("2026-10-08T14:58:00Z")                   # the new failure's pass read the failure again() told
        checktell.found(self.config, repo, 199, "abc1234", anew, T0 + 12 * MIN)
        self.assertEqual(len(checks()), 1, "that pass does not tell it a second time")
        read("2026-10-08T15:20:00Z")                   # a later failure on the same head
        checktell.found(self.config, repo, 199, "abc1234", anew, T0 + 13 * MIN)
        self.assertEqual(len(checks()), 2, "a later failure is told")
        failingchecks.change(state, "api", 199, {"reruns": {"test": {"head": "abc1234", "at": "2026-10-08T14:55:00Z",
                                                                     "run": "1", "ok": True, "why": ""}}})
        read("2026-10-08T14:58:00Z")
        self.assertEqual(checktell.again(self.config, T0 + 14 * MIN), [], "a pass read it first: it told, not again()")

    def test_the_card_shows_pr_watchs_re_run_of_a_flaky_check(self):
        failingchecks.change(self.config["state_dir"], "api", 199, {
            "head": "abc1234", "failing": [{"name": "test", "required": True}],
            "found": {"test": {"verdict": "Flaky.", "details": "x", "head": "abc1234", "at": "2026-10-08T14:45:00Z"}},
            "reruns": {"test": {"head": "abc1234", "at": "2026-10-08T14:50:00Z", "run": "1", "ok": True, "why": ""}}})
        pr = {"number": 199, "head": "abc1234" + "0" * 33, "ci": {"failing": [{"name": "test", "required": True}]}}
        self.assertEqual(checkpass.card(self.config, "api", pr)["failing"][0]["rerun"],
                         {"at": "2026-10-08T14:50:00Z", "ok": True, "why": ""})

    # ---------- the real sender ----------

    def test_a_reply_names_the_session_that_ran_it_never_the_one_told(self):
        self.told(["f1"])
        code, said = threadreply.reply(self.config, "api", 199, "f1", "fixed locally", thread.YOU, T0,
                                         session={"session": "id-API-7", "name": "API-7"})
        self.assertEqual(code, 0, said)
        code, said = threadreply.reply(self.config, "api", 199, "f1", "and noted", thread.YOU, T0 + MIN)
        self.assertEqual(code, 0, said)
        lines = thread.threads(thread.of(self.config["state_dir"], "api", 199))["f1"]
        self.assertEqual([one["who"] for one in lines], ["API-7", "API-12"], "from a terminal: the session told")


if __name__ == "__main__":
    unittest.main()
