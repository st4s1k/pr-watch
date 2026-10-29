"""pr-watch tells your PR's dev session each new finding, and carries the thread of each finding both ways
(bin/ticketsession.py, bin/devtell.py, bin/threadcarry.py, bin/threadreview.py). The maintainer: "we gotta signal a
dev session from another session that a channel needs listening to", "one dev session per ticket", "if it's off no
messaging, if it's on, fixing found issues automatically", then "what do channels do then if we found a solution without them?". No sandbox: temporary
folders, a fake session list and log, a fake `claude`, the review's window and the clock given."""
import json
import os
import shlex
import shutil
import stat
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
from core import messenger, paneinput, tmux  # noqa: E402
from kit import door_hands  # noqa: E402
from reviews import api as reviews, messages  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from myprs import api as myprs  # noqa: E402
from tickets import api as tickets  # noqa: E402
import background  # noqa: E402
from devsession import devsession  # noqa: E402
import devtell  # noqa: E402
from health import api as health, sessionlist  # noqa: E402
import selfreview  # noqa: E402
import tellcard  # noqa: E402
import fixmove  # noqa: E402
import oneturn  # noqa: E402
import threadcarry  # noqa: E402
import threadhint  # noqa: E402
import threadcard  # noqa: E402
import threadreply  # noqa: E402
import threadreview  # noqa: E402
import threadsays  # noqa: E402
import ticketsession  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 6, 9, 0, tzinfo=timezone.utc)
BRANCH = "feature/retry"
REVIEW_SESSION = "5e55-review"
WINDOW = "review-api-199"


def session(name, cwd="/work/api", messaging=True, **more):
    row = dict({"pid": 1000 + sum(map(ord, name)), "session": f"id-{name}", "name": name, "cwd": cwd, "busy": False, "tmux": "",
                "pr_watch": False, "headless": False, "messaging": messaging, "since": "2026-10-06T08:00:00Z"}, **more)
    row.setdefault("by_pr_watch", row["pr_watch"])
    return row


class Carry(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "auto_fix": {"on": True}, "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        self.review = {"head": "1" * 40, "branch": BRANCH, "findings": [
            {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": ""}]}
        self.save_review()
        myprs.put_auto_fix(self.config, "api", 199, True, "test")    # the PR's own Auto-fix, on its card
        self.found = [session("API-12")]
        self.sent = []
        self.answer = ("sent", "")

    def save_review(self):
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(self.review, out)

    def look(self, folder):
        return {"/work/api": ("api", BRANCH), "/work/api-2": ("api", BRANCH), "/work/api-main": ("api", "main"),
                "/work/web": ("web", BRANCH)}.get(folder, (None, ""))

    def send(self, config, target, text):
        self.sent.append((target["name"], text))
        return self.answer

    def run_once(self, at=T0, **more):
        return threadcarry.run(self.config, "api", 199, at, send=self.send, found=self.found, look=self.look, **more)

    def say(self, sender, ids, text, at=T0, who=None):
        to = thread.YOU if sender == thread.REVIEW else thread.REVIEW
        return thread.say(self.config["state_dir"], "api", 199, sender, to, ids, text, at, who=who)

    def due(self, at, found=None):
        started = []
        threadcarry.due(self.config, at, start=lambda *pr: started.append(pr),
                        found=self.found if found is None else found, look=self.look, start_dev=lambda *pr: None)
        return started

    # ---------- which session ----------

    def test_only_a_session_on_the_prs_branch_counts_for_a_pr_with_no_ticket_the_newest_discussion_first(self):
        found = [session("main", "/work/api-main"), session("web", "/work/web"), session("API-12"),
                 session("review", tmux="review-api-199", pr_watch=True), session("runner", headless=True),
                 session("API-7", "/work/api-2"), session("nowhere", "/tmp")]
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        for name, when in (("API-12", 100), ("API-7", 200)):
            path = os.path.join(logs, f"id-{name}.jsonl")
            open(path, "w").close()
            os.utime(path, (when, when))
        own = ticketsession.of_pr(self.config, "api", 199, self.review)
        there = ticketsession.on_ticket(self.config, own, "api", BRANCH, found, self.look)
        self.assertEqual([one["name"] for one in there], ["API-7", "API-12"], "the most recent discussion first")
        self.assertEqual(ticketsession.chosen(self.config, "api", 199, self.review, None, self.look),
                         {"ticket": None, "sessions": [], "ended": None, "claimed": None, "near": []},
                         "no list on this Mac: nobody chosen")

    def test_the_latest_request_is_the_first_line_of_the_last_prompt_typed(self):
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        lines = [{"type": "user", "message": {"content": "fix the retry loop\nand rerun the tests"}},
                 {"type": "assistant", "message": {"content": [{"type": "text", "text": "Done."}]}},
                 {"type": "user", "message": {"content": [{"type": "tool_result", "content": "ok"}]}},
                 {"type": "user", "isMeta": True, "message": {"content": "meta"}},
                 {"type": "user", "message": {"content": "<command-name>/clear</command-name>"}}]
        with open(os.path.join(logs, "id-API-12.jsonl"), "w") as out:
            out.write("\n".join(json.dumps(line) for line in lines) + "\n")
        self.assertEqual(devsession.asked("id-API-12"), "fix the retry loop")
        self.assertEqual(devsession.asked("id-none"), "")

    def test_the_latest_request_is_read_again_only_when_the_log_changed(self):
        """The session's name's menu lists every session of yours on every card: an unchanged log is read once."""
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        path = os.path.join(logs, "id-API-12.jsonl")
        with open(path, "w") as out:
            out.write(json.dumps({"type": "user", "message": {"content": "fix the retry loop"}}) + "\n")
        with mock.patch.object(devsession.sessionfile, "tail", wraps=devsession.sessionfile.tail) as tail:
            self.assertEqual([devsession.asked("id-API-12") for _ in range(3)], ["fix the retry loop"] * 3)
            self.assertEqual(tail.call_count, 1, "read once while it is the same")
            with open(path, "a") as out:
                out.write(json.dumps({"type": "user", "message": {"content": "now the docs"}}) + "\n")
            self.assertEqual(devsession.asked("id-API-12"), "now the docs", "a changed log is read again")

    def test_a_sessions_log_is_searched_for_once_while_it_is_there(self):
        """Each card asks every session's log (its hover, the most recent first): a search reads every project
        folder."""
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        path = os.path.join(logs, "id-API-12.jsonl")
        open(path, "w").close()
        with mock.patch.object(sessionlist.glob, "glob", wraps=sessionlist.glob.glob) as search:
            self.assertEqual([health.transcript("id-API-12") for _ in range(3)], [path] * 3)
            self.assertEqual(search.call_count, 1, "found once")
            os.remove(path)
            self.assertIsNone(health.transcript("id-API-12"), "gone: searched again, and none")
            self.assertEqual(search.call_count, 2)

    def test_the_session_list_says_headless_messaging_and_since(self):
        folder = os.path.join(self.tmp, "sessions")
        os.makedirs(folder)
        for pid, more in ((os.getpid(), {"peerProtocol": 1, "messagingSocketPath": "/tmp/s", "statusUpdatedAt": 1791277200000}),
                          (os.getppid(), {"entrypoint": "sdk-cli"})):
            with open(os.path.join(folder, f"{pid}.json"), "w") as out:
                json.dump(dict({"pid": pid, "sessionId": f"s{pid}", "cwd": "/w", "status": "idle"}, **more), out)
        listed = {one["pid"]: one for one in health.sessions(folder)}
        self.assertEqual((listed[os.getpid()]["messaging"], listed[os.getpid()]["headless"],
                          listed[os.getpid()]["since"]), (True, False, "2026-10-06T09:00:00Z"))
        self.assertEqual((listed[os.getppid()]["messaging"], listed[os.getppid()]["headless"]), (False, True))
        self.assertTrue(health.messaging(f"s{os.getpid()}", folder))
        self.assertFalse(health.messaging(f"s{os.getppid()}", folder))

    # ---------- what is told ----------

    def test_the_first_find_tells_the_open_findings_once_with_no_press_and_how_to_answer(self):
        self.run_once()
        self.assertEqual(len(self.sent), 1)
        name, text = self.sent[0]
        self.assertEqual(name, "API-12")
        self.assertTrue(text.startswith(f"pr-watch, api #199 ({BRANCH}): 2 open findings of the private review at "
                                        "1111111."), text)
        self.assertIn("f1 · src/retry.py:42\nThe retry never stops.", text)
        self.assertIn("run the repo's tests, stage what you changed (git add)", text)
        self.assertIn("do not commit or push: when every fix is staged, say fixes staged (the command is below) and PR "
                      "Watch pushes them", text, "Auto-push is on by default")
        self.assertIn(f"Answer each finding with one command: {devtell.command('api', 199)} <id>", text)
        self.assertEqual(devtell.command("api", 199), f"{shlex.quote(devtell.CTL)} reply api 199")
        self.assertTrue(devtell.CTL.endswith(os.path.join("bin", "pr-watch-ctl.sh")), "one pr-watch command")
        self.assertNotIn("channel", text.lower())
        told = devtell.of(self.config, "api", 199)["told"]
        self.assertEqual((told["session"], told["what"], told["status"]), ("id-API-12", "f1, f2", "sent"))
        self.assertEqual(thread.unanswered(thread.of(self.config["state_dir"], "api", 199)),
                         {"f1": "2026-10-06T09:00:00Z", "f2": "2026-10-06T09:00:00Z"}, "each waits for its answer")
        self.assertNotIn("folders", thread.of(self.config["state_dir"], "api", 199),
                         "the review reads only the fix a reply names: no folder kept to guess from")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "nothing new: nothing sent")
        self.assertFalse(os.path.exists(os.path.join(self.config["state_dir"], "channels")), "no channel file")

    def test_each_new_review_result_and_mark_is_told(self):
        self.run_once()
        self.review["findings"].append({"id": "f3", "file": "a.py", "line": 1, "problem": "New.", "fix": "", "since": "new"})
        self.save_review()
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        threadsays.marked(self.config, "api", 199, "f2", "not relevant", T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 2)
        text = self.sent[1][1]
        self.assertIn("2 new messages for you", text)
        self.assertIn("pr-watch (f3): private review at 1111111: 1 new, 0 fixed, 2 still open", text)
        self.assertIn("f3 · a.py:1\nNew.", text)
        self.assertIn("pr-watch (f2): f2 marked not relevant on the card by the person: final", text)
        self.assertIn("f3", thread.unanswered(thread.of(self.config["state_dir"], "api", 199)), "a new one waits too")
        self.assertEqual(thread.threads(thread.of(self.config["state_dir"], "api", 199)), {},
                         "a result and a mark are no reply under a finding")
        self.assertIn(devtell.ctl("ack", "api", 199), text, "a report with something open still asks for its ack")

    def nothing_open(self):
        """The review at the same head found the PR clean: every finding fixed (selfreview's record of it)."""
        self.review.update(findings=[], fixed=[{"id": "f1"}, {"id": "f2"}], previousHead="0" * 40)
        self.save_review()

    def test_a_report_with_nothing_open_is_one_plain_line_and_asks_for_no_ack(self):
        """Seen on a PR whose review found nothing left: "Nothing left open." came with "Answer this message within 10
        minutes", and the session's ack was refused: nothing open to answer. It cost the session a round."""
        self.run_once()
        self.nothing_open()
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertRegex(self.sent[1][1], r"^pr-watch, api #199 \(feature/retry\): private review at 1111111: 0 new, "
                                          r"2 fixed, 0 still open\. Fixed: f1, f2\. Nothing left open: no answer "
                                          r"needed\.\n\n\(message [0-9a-f]{8}\)$")
        entry = thread.of(self.config["state_dir"], "api", 199)
        self.assertEqual({one: at for one, at in thread.owed(entry).items() if one not in ("f1", "f2")}, {},
                         "no ack clock started for it")

    def test_a_second_pass_at_the_same_head_with_nothing_new_tells_the_session_nothing(self):
        """Seen on a PR reviewed again at the same head (its title and description), no push between: the same "0
        new, 0 fixed, 0 still open" went to its session a second time, and the session spent a round on it."""
        self.run_once()
        self.nothing_open()
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.review.update(fixed=[], previousHead="1" * 40)       # the same head again: nothing fixed since
        self.save_review()
        with mock.patch.object(threadsays.prwatch, "log_action") as logged:
            threadsays.reviewed(self.config, "api", 199, self.review, T0 + timedelta(minutes=40))
        self.assertEqual(logged.call_args[0][1], "api PR 199: private review at 1111111: nothing new, nothing fixed, "
                                                 "nothing open, as told before: your session is not told again")
        self.run_once(T0 + timedelta(minutes=41))
        self.assertEqual(len(self.sent), 2, "nothing more told")
        self.review["findings"] = [{"id": "f4", "file": "a.py", "line": 1, "problem": "New.", "fix": "", "since": "new"}]
        self.save_review()
        threadsays.reviewed(self.config, "api", 199, self.review, T0 + timedelta(minutes=50))
        self.run_once(T0 + timedelta(minutes=51))
        self.assertIn("1 new, 0 fixed, 0 still open", self.sent[2][1], "something new is told")
        self.assertIn(devtell.ctl("ack", "api", 199), self.sent[2][1])

    def test_auto_fix_off_tells_nothing_by_itself_and_a_send_press_still_goes(self):
        self.config["auto_fix"] = {"on": False}
        self.run_once()
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, [], "off: no message by itself")
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199).get("log"), None, "no result kept for it")
        self.assertEqual(threadhint.line(self.config, "id-API-12", "/work/api"), "", "and no hook line either")
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["state"], "off")
        tellcard.owe(self.config, "api", 199, ["f2"])          # a Send press (dashboard/minethread.py)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertEqual(len(self.sent), 1)
        text = self.sent[0][1]
        self.assertIn("sent from its My PRs card, 1 finding of the private review at 1111111", text)
        self.assertIn("f2 · src/db.py:9", text)
        self.assertNotIn("f1 · ", text)
        self.assertIn("Auto-fix is off: list these findings to your user", text)
        self.assertNotIn("git add", text)
        self.assertIn("reply api 199", text, "how to answer, also with Auto-fix off")

    def test_turning_the_prs_auto_fix_on_sends_its_open_findings_also_to_a_session_told_before(self):
        """The card's switch on (dashboard/minethread.py): the open findings owed to the session on the branch, to fix,
        though a Send told it before; then each new message by itself."""
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        tellcard.owe(self.config, "api", 199, ["f2"])          # a Send press while it was off
        self.run_once()
        self.assertIn("Auto-fix is off", self.sent[0][1])
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        tellcard.owe(self.config, "api", 199, ["f1", "f2"])    # what turning it on owes
        self.run_once(T0 + timedelta(minutes=1))
        self.assertIn("sent from its My PRs card, 2 findings of the private review at 1111111.", self.sent[1][1])
        self.assertIn("Auto-fix is on: for each finding, take the review's fix", self.sent[1][1])
        threadsays.marked(self.config, "api", 199, "f2", "not relevant", T0)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertIn("f2 marked not relevant on the card by the person: final", self.sent[2][1], "then by itself")

    def test_with_none_on_the_branch_nothing_is_sent_and_the_line_says_who_is_told_later(self):
        self.found = [session("main", "/work/api-main")]
        self.run_once()
        self.assertEqual(self.sent, [])
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, []),
                         {"state": "none", "number": 199, "branch": BRANCH, "ticket": None, "waits": 0, "others": []})

    def test_with_none_on_the_branch_the_sessions_in_the_repo_on_another_branch_are_named_with_theirs(self):
        """The maintainer, on "No Claude session on <branch>" beside sessions busy in the repo's folder: "why is nothing
        happening". The note next to Auto-fix names them, each with its branch; never another repo's nor pr-watch's."""
        found = [session("main", "/work/api-main"), session("web", "/work/web"), session("", "/work/api-main"),
                 session("review", "/work/api-main", pr_watch=True), session("runner", "/work/api-main", headless=True)]
        others = devsession.elsewhere(self.config, "api", BRANCH, found, self.look)
        self.assertEqual(others, [{"session": "id-main", "name": "main", "branch": "main"},
                                  {"session": "id-", "name": "an unnamed session", "branch": "main"}],
                         "each with its session id: the card's select gives the PR to one")
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, [], others, 2),
                         {"state": "none", "number": 199, "branch": BRANCH, "ticket": None, "waits": 2,
                          "others": others})
        self.assertEqual(devsession.elsewhere(self.config, "api", BRANCH, [session("API-12")], self.look), [],
                         "one on the PR's branch is not elsewhere")
        self.assertEqual(devsession.elsewhere(self.config, "api", "", [session("API-12")], self.look), [],
                         "no branch known: nobody is on another one")
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, [session("API-12")], others, 2)["others"], others,
                         "a session on the branch is told: the others are what the name's menu offers")
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, [], others, 2),
                         {"state": "off", "number": 199, "branch": BRANCH, "ticket": None},
                         "Auto-fix off: no note, so nobody named")

    def test_a_claude_code_without_messaging_gets_no_send_the_hooks_way(self):
        self.found = [session("API-12", messaging=False)]
        self.run_once()
        self.assertEqual(self.sent, [])
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["state"], "no messaging")

    # ---------- several, stop ----------

    def test_two_on_the_branch_the_first_seen_is_told_and_keeps_it_the_other_gets_nothing(self):
        """One dev session per ticket (bin/ticketsession.py): a PR with no ticket key is its own ticket."""
        self.found = [session("API-12"), session("API-7", "/work/api-2", since="2026-10-06T07:00:00Z")]
        self.run_once()
        self.assertEqual(self.sent[0][0], "API-12")
        card = tellcard.card(self.config, "api", 199, BRANCH, threadcarry.ticket_sessions(self.config, "api", 199,
                                                                                          self.found, self.look))
        self.assertEqual((card["name"], [one["name"] for one in card["also"]]), ("API-12", ["API-7"]),
                         "API-7 is named: it gets nothing")
        self.found = [session("API-12", "/work/api-main"), session("API-7", "/work/api-2")]   # API-12 left the branch
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual([name for name, _ in self.sent], ["API-12", "API-12"], "still the PR's own: no switch by itself")

    def test_stop_telling_says_so_once_then_nothing_and_tell_again_sends_the_findings(self):
        self.run_once()
        tellcard.press(self.config, "api", 199, "stop", "id-API-12", "API-12")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertIn("pr-watch stops telling you about this PR", self.sent[1][1])
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["state"], "stopped")
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertEqual(len(self.sent), 2, "stopped: nothing more")
        tellcard.press(self.config, "api", 199, "again", "id-API-12", "API-12")
        self.run_once(T0 + timedelta(minutes=3))
        self.assertIn("2 open findings", self.sent[2][1])
        self.assertEqual(tellcard.press(self.config, "api", 199, "go", "x"), (False, "which session?"))

    def test_after_stop_telling_a_result_an_answer_and_findings_owed_send_nothing(self):
        """The maintainer (2026-10-08): after Stop telling, the PR's findings and the review's answer still reached
        the session. Nothing goes to it until you pick it again, also with Auto-fix off."""
        self.run_once()                                   # API-12 told the findings
        tellcard.press(self.config, "api", 199, "stop", "id-API-12", "API-12")
        self.run_once(T0 + timedelta(minutes=1))          # the stop, said once
        self.reply_from("API-12", "f1", "why does it never stop?", T0 + timedelta(minutes=1))
        with self.window():
            self.run_once(T0 + timedelta(minutes=2), hands=door_hands([]))
        self.review_answers("f1", "it retries on every error", T0 + timedelta(minutes=3))
        threadsays.reviewed(self.config, "api", 199, self.review, T0 + timedelta(minutes=3))
        tellcard.owe(self.config, "api", 199, ["f1", "f2"])   # what a Send press or Auto-fix turned on owes
        self.run_once(T0 + timedelta(minutes=4))
        self.assertEqual(len(self.sent), 2, "stopped: no result, no answer, no findings")
        self.assertNotIn("findings", devtell.of(self.config, "api", 199), "what was owed meanwhile is dropped")
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["state"], "stopped")
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["state"], "stopped",
                         "Auto-fix off: still stopped, so its line offers Tell again")
        self.assertEqual(tellcard.press(self.config, "api", 199, "again", "id-API-12", "API-12"),
                         (True, "Telling API-12 again: Auto-fix is off for this PR, so Send to my session tells it"),
                         "with Auto-fix off no findings go by themselves")

    # ---------- delivery ----------

    def test_a_held_message_is_said_and_one_info_record_and_the_next_still_goes(self):
        self.answer = ("held", "waits for approval in API-12")
        self.run_once()
        card = tellcard.card(self.config, "api", 199, BRANCH, self.found)
        self.assertEqual((card["told"]["status"], card["told"]["notice"]), ("held", "waits for approval in API-12"))
        with open(os.path.join(self.config["state_dir"], "errors.log")) as source:
            records = [json.loads(line) for line in source if line.strip()]
        self.assertEqual([(one["severity"], one["message"]) for one in records],
                         [("info", "api #199: pr-watch's message to API-12 waits for your approval there (api)")])
        self.answer = ("sent", "")
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 2, "the next message still goes")

    def test_a_sent_message_its_session_did_not_take_in_two_minutes_is_not_delivered(self):
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        log = os.path.join(logs, "id-API-12.jsonl")
        with open(log, "w") as out:
            out.write("{}\n")
        self.run_once()
        devtell.settle(self.config, T0 + timedelta(minutes=1))
        self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "sent", "not yet")
        devtell.settle(self.config, T0 + timedelta(minutes=3))
        self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "not delivered")

    # ---------- the review's side ----------

    def window(self, name=WINDOW):
        return mock.patch.object(threadreview, "window", return_value=(name, {"session": REVIEW_SESSION}) if name else None)

    def test_your_message_is_typed_into_the_reviews_window_and_the_reviews_answer_comes_back(self):
        self.run_once()                                   # told the findings first
        self.say(thread.YOU, ["f1"], "fixed locally: the loop stops after three tries", who="API-12")
        typed = []
        with self.window():
            self.run_once(T0 + timedelta(minutes=1),
                          hands=door_hands(typed))
        self.assertEqual(len(typed), 1)
        name, text = typed[0]
        self.assertEqual(name, WINDOW)
        self.assertIn("API-12 (f1): fixed locally: the loop stops after three tries", text)
        self.assertIn("You are the review of api #199", text)
        self.assertIn("threadreply.py api 199 <id>", text, "how it answers")
        self.assertEqual(len(self.sent), 1, "your own message is not told back to you")
        self.say(thread.REVIEW, ["f1"], "read it: f1 fixed locally against 1111111")
        with self.window():
            self.run_once(T0 + timedelta(minutes=2), hands=door_hands(typed))
        self.assertEqual(len(typed), 1, "the review's own message is not typed back into it")
        self.assertIn("review (f1): read it: f1 fixed locally against 1111111", self.sent[1][1])
        self.assertEqual([one["text"] for one in thread.threads(thread.of(self.config["state_dir"], "api", 199))["f1"]],
                         ["fixed locally: the loop stops after three tries", "read it: f1 fixed locally against 1111111"])

    def told_line(self):
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            return [line for line in log.read().splitlines() if " (message " in line][-1]

    def test_a_rebase_line_keeps_the_new_head_in_actions_log(self):
        """Seen on #110: the 90-character worktree path came first and the cut of the summary dropped "the new head"."""
        where = "/Users/someone/work/" + "x" * 70
        self.run_once()                                   # the findings first
        thread.say(self.config["state_dir"], "api", 199, thread.PR_WATCH, thread.YOU, [],
                   fixmove.WORDS[fixmove.MOVED].format(pr=199, new="7c0d0a9", where=where),
                   T0 + timedelta(minutes=1), kind=thread.REBASE)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertIn("rebased #199 to 7c0d0a9", self.told_line())

    def test_a_summary_cut_short_ends_at_a_word_with_an_ellipsis(self):
        self.run_once()                                   # the findings first
        thread.say(self.config["state_dir"], "api", 199, thread.PR_WATCH, thread.YOU, [], "word " * 40,
                   T0 + timedelta(minutes=1), kind=thread.REBASE)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertRegex(self.told_line(), r"word…")
        self.assertNotIn("wor…", self.told_line())

    def typed_after_pass(self, findings, fixed):
        """What the review is given for a message on f1 said while a pass ran, once that pass's record has these."""
        self.say(thread.YOU, ["f1"], "fixed locally: the loop stops after three tries", who="API-12")
        self.review.update(findings=findings, fixed=fixed)
        self.save_review()
        typed = []
        with self.window():
            self.run_once(T0 + timedelta(minutes=1),
                          hands=door_hands(typed))
        self.assertEqual(len(typed), 1)
        return typed[0][1]

    def test_your_message_on_findings_is_one_asked_line_each_and_a_check_is_none(self):
        self.run_once()
        self.say(thread.YOU, ["f1", "check:ci"], "fixed locally: the loop stops after three tries", who="API-12")
        with self.window():
            self.run_once(T0 + timedelta(minutes=1), hands=door_hands([]))
        with open(os.path.join(self.config["state_dir"], "state-machine.log")) as source:
            lines = [line.split(" ", 1)[1] for line in source.read().splitlines() if " finding " in line]
        self.assertEqual(lines, ["finding api#199/f1: none → asked by session v1"])

    def test_a_reply_on_a_finding_the_pass_closed_comes_with_no_order_to_mark_or_settle_it(self):
        text = self.typed_after_pass([], ["f1"])
        self.assertIn("API-12 (f1): fixed locally", text)
        self.assertIn("already closed by the pass at " + "1" * 7, text)
        self.assertIn("threadreply.py api 199 <id>", text, "it still answers")
        self.assertNotIn("selfmark.py", text)
        self.assertNotIn("settlefinding.py", text)

    def test_a_reply_on_a_finding_still_open_comes_with_the_marks_and_the_settle_command(self):
        text = self.typed_after_pass(self.review["findings"][:1], [])
        self.assertNotIn("already closed", text)
        self.assertIn("selfmark.py", text)
        self.assertIn("settlefinding.py", text)

    def test_the_reviews_answer_reaches_your_session_also_with_auto_fix_off(self):
        """Off, nothing goes by itself; an answer to what your session asked is no "by itself"."""
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        tellcard.owe(self.config, "api", 199, ["f1"])      # a Send press
        self.run_once()
        self.say(thread.REVIEW, ["f1"], "it matters: the upload retries forever")
        threadsays.marked(self.config, "api", 199, "f2", "done", T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 2)
        self.assertIn("review (f1): it matters", self.sent[1][1])
        self.assertNotIn("marked done", self.sent[1][1], "a mark goes only with Auto-fix on")

    def test_a_review_with_no_window_is_reopened_with_its_memory_else_a_new_session_else_nobody_answers(self):
        self.say(thread.YOU, ["f2"], "why does it leak?", who="API-12")
        with self.window(None), mock.patch.object(background, "reopen", return_value="review-api-199-2") as reopen:
            said = self.run_once()
        self.assertIn("why does it leak?", reopen.call_args.kwargs["first"])
        self.assertIn("api PR 199: the review's session reopened with its memory to answer your session", said[0])
        self.say(thread.YOU, ["f2"], "and f1?", who="API-12")
        with self.window(None), mock.patch.object(background, "reopen", side_effect=background.Nothing("gone")), \
                mock.patch.object(threadreview, "fresh_session", return_value="review-api-199-2") as fresh:
            said = self.run_once(T0 + timedelta(minutes=1))
        self.assertIn("the review's own could not be opened again (gone)", fresh.call_args.args[3])
        self.assertIn("a new review session answers your session", said[0])
        self.say(thread.YOU, ["f2"], "anyone?", who="API-12")
        with self.window(None), mock.patch.object(background, "reopen", side_effect=background.Nothing("gone")), \
                mock.patch.object(threadreview, "fresh_session", side_effect=RuntimeError("tmux is not installed")):
            self.run_once(T0 + timedelta(minutes=2))
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["nobody"],
                         "nobody answers: gone; a new session did not start either: tmux is not installed")

    def test_while_a_pass_of_the_pr_runs_your_message_waits_for_it(self):
        self.say(thread.YOU, ["f1"], "why?", who="API-12")
        typed = []
        with self.window(), mock.patch.object(threadreview, "busy", return_value=True):
            self.run_once(hands=door_hands(typed))
            self.assertEqual(self.due(T0 + timedelta(minutes=10), found=[]), [], "nothing to start while it runs")
        self.assertEqual(typed, [])
        with self.window():
            self.run_once(T0 + timedelta(minutes=11), hands=door_hands(typed))
        self.assertEqual(len(typed), 1, "typed once the pass ended")

    def test_a_message_the_door_could_not_place_says_why_on_the_card(self):
        self.run_once()                                   # told the findings first
        self.say(thread.YOU, ["f1"], "why?", who="API-12")
        row = {"session": REVIEW_SESSION, "pid": 1, "messaging": True, "waiting": ""}
        timed_out = reviews.TellHands(send=lambda config, target, text: ("failed", "timed out sending to the socket"),
                                      found=[row])
        with self.window(), mock.patch.object(reviews.TellHands, "pause", lambda hands, seconds: None), \
                mock.patch.object(reviews.TellHands, "log", lambda hands, session: None):
            self.run_once(T0 + timedelta(minutes=1), hands=timed_out)
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199)["nobody"], threadreview.UNHEARD)
        self.say(thread.YOU, ["f1"], "and now?", who="API-12")
        with self.window():
            self.run_once(T0 + timedelta(minutes=2), hands=door_hands([], answer=paneinput.REFUSED))
        self.assertIn("nobody answers: neither the send to its socket nor its window", thread.of(
            self.config["state_dir"], "api", 199)["nobody"])

    def test_a_review_window_whose_session_is_gone_reopens_it(self):
        self.run_once()                                   # told the findings first
        self.say(thread.YOU, ["f1"], "why?", who="API-12")
        typed = []
        with self.window(), mock.patch.object(background, "reopen", return_value="review-api-199-again") as reopened:
            self.run_once(T0 + timedelta(minutes=1), hands=door_hands(typed, row=None))
        self.assertEqual(typed, [], "no process of it: nothing typed")
        reopened.assert_called_once()

    def test_a_conflict_pass_in_the_prs_window_is_no_review_to_answer_in(self):
        path = background.home(self.config, "sessions.json")
        os.makedirs(os.path.dirname(path))
        with open(path, "w") as out:
            json.dump({WINDOW: {"repo": "api", "pr": 199, "session": "s-conflict", "conflict": {"files": ["a.py"]}}}, out)
        with mock.patch.object(tmux, "alive", return_value=True):
            self.assertIsNone(threadreview.window(self.config, "api", 199))
        self.assertFalse(threadreview.busy(self.config, "api", 199),
                         "a running conflict pass does not hold your message")

    def test_the_turns_own_run_never_gives_to_the_review(self):
        """The turn runs under the sessions' lock, which reopening a review takes too: in its own process it gives
        only to your side; a message for the review always starts a run of its own."""
        self.say(thread.YOU, ["f1"], "why?", who="API-12")
        typed = []
        with self.window():
            self.run_once(review=False, hands=door_hands(typed))
        self.assertEqual((typed, thread.due(thread.of(self.config["state_dir"], "api", 199), thread.REVIEW)[1]),
                         ([], 1))
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199).get("given", {}).get("review"), None,
                         "still to give")
        self.assertEqual(self.due(T0 + timedelta(minutes=1)), [("api", 199)], "a run of its own takes it")

    def test_the_review_answering_your_session_waits_for_a_limit_of_the_usage_tab_and_your_own_session_never(self):
        self.run_once()                                   # told the findings first
        self.say(thread.YOU, ["f1"], "why?", who="API-12")               # a question for the review ...
        self.say(thread.REVIEW, ["f2"], "read it: f2 fixed")             # ... and an answer for your session
        held = {"limit": "5 h window", "until": "2026-10-06T12:10:00Z"}
        typed = []
        with self.window(), mock.patch.object(threadcarry.prwatch.HOST, "held", return_value=held) as asked:
            self.run_once(T0 + timedelta(minutes=1), hands=door_hands(typed))
            self.assertEqual(typed, [], "the review is not given your question while a limit holds it")
            self.assertIn("read it: f2 fixed", self.sent[-1][1], "what the review said still goes to your session")
            self.assertEqual(self.due(T0 + timedelta(minutes=2)), [], "no run of its own for the review")
        asked.assert_called_with(self.config, reviews.ANSWERING, T0 + timedelta(minutes=2))
        with self.window():
            self.run_once(T0 + timedelta(minutes=3), hands=door_hands(typed))
        self.assertEqual(len(typed), 1, "lifted: it is given")

    def test_a_finding_whose_send_timed_out_is_sent_once_and_told_as_unknown(self):
        pauses = []
        with mock.patch.object(reviews.TellHands, "pause", lambda hands, seconds: pauses.append(seconds)), \
                mock.patch.object(reviews.TellHands, "log", lambda hands, session: None):
            self.answer = ("failed", "timed out sending to /tmp/cc-socks/55021.sock (API-12)")
            self.run_once()
        self.assertEqual((len(self.sent), len(pauses)), (1, 1), "one send, one wait for its log, never sent again")
        told = tellcard.card(self.config, "api", 199, BRANCH, self.found)["told"]
        self.assertEqual(told["status"], reviews.UNKNOWN)
        self.assertFalse(os.path.exists(os.path.join(self.config["state_dir"], "errors.log")), "no warning")

    def test_a_finding_whose_send_timed_out_but_reached_its_log_is_not_sent_again(self):
        log = os.path.join(self.tmp, "s.jsonl")

        def send(config, target, text):
            self.sent.append((target["name"], text))
            with open(log, "w") as out:
                out.write(text)
            return "failed", "timed out sending to /tmp/cc-socks/55021.sock (API-12)"
        self.send = send
        with mock.patch.object(reviews.TellHands, "log", lambda hands, session: log):
            self.run_once()
        self.assertEqual(len(self.sent), 1)
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["told"]["status"], "sent")

    def test_a_finding_whose_send_and_window_fail_ends_as_failed(self):
        self.answer = ("failed", "the messenger did not start")
        with mock.patch.object(reviews.TellHands, "log", lambda hands, session: None), \
                mock.patch.object(reviews.TellHands, "type_into", lambda *a: paneinput.NOT_SENT), \
                mock.patch.object(reviews.TellHands, "screen", lambda hands, window: "❯ \n"):
            self.found = [session("API-12", tmux="w-api-12")]
            with mock.patch.object(reviews.TellHands, "window_gone", lambda hands, window: ""):
                self.run_once()
        self.assertEqual(len(self.sent), 1, "one send, then the window once")
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["told"]["status"], "failed")

    def test_an_answer_whose_send_failed_waits_for_tell_again(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")   # off: only the review's answers go
        self.say(thread.REVIEW, ["f1"], "it matters: the upload retries forever")
        self.answer = ("failed", "the messenger did not start")
        self.run_once()
        self.assertEqual(len(self.sent), 1)
        self.answer = ("sent", "")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(self.due(T0 + timedelta(minutes=2)), [], "no new try each turn")
        self.assertEqual(len(self.sent), 1)
        self.assertEqual(tellcard.card(self.config, "api", 199, BRANCH, self.found)["told"]["status"], "failed")
        tellcard.press(self.config, "api", 199, "again", "id-API-12", "API-12")
        self.run_once(T0 + timedelta(minutes=3))
        self.assertEqual(len(self.sent), 2)
        self.assertIn("review (f1): it matters: the upload retries forever", self.sent[1][1], "nothing lost")

    def test_with_auto_fix_on_tell_again_sends_the_findings_then_the_answer_that_waited(self):
        self.run_once()                                   # told the open findings
        self.say(thread.REVIEW, ["f1"], "it matters: the upload retries forever")
        self.answer = ("failed", "the messenger did not start")
        self.run_once(T0 + timedelta(minutes=1))
        self.answer = ("sent", "")
        tellcard.press(self.config, "api", 199, "again", "id-API-12", "API-12")
        self.run_once(T0 + timedelta(minutes=2))
        self.assertIn("2 open findings", self.sent[2][1], "the findings first, as for a session told the first time")
        self.assertNotIn("it matters", self.sent[2][1])
        self.assertEqual(self.due(T0 + timedelta(minutes=3)), [("api", 199)], "the answer still waits: a run for it")
        thread.release(self.config["state_dir"], "api", 199)
        self.run_once(T0 + timedelta(minutes=3))
        self.assertIn("review (f1): it matters: the upload retries forever", self.sent[3][1], "then the answer")

    # ---------- a renamed session ----------

    def test_a_renamed_session_gets_the_message_under_its_new_name_and_keeps_the_ticket(self):
        """#74 (2026-10-08): its session, renamed "API-12-web", was never told to push its fixes: PR Watch kept the old
        name. A rename keeps the session id: the message goes to it, and the new name is kept, also under the
        findings."""
        self.run_once()                                   # told the open findings, as API-12
        self.found = [dict(session("API-12"), name="API-12-web")]
        threadcarry.ticket_sessions(self.config, "api", 199, self.found, self.look)   # a card drawn
        kept = ticketsession.read(self.config)["api#199"]
        self.assertEqual((kept["session"], kept["name"]), ("id-API-12", "API-12-web"), "its new name is kept")
        self.assertEqual(devtell.who(self.config, "api", 199), "API-12-web", "the lines under its findings say it")
        self.say(thread.REVIEW, ["f1"], "it matters: the upload retries forever")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(self.sent[1][0], "API-12-web")
        self.assertIn("it matters", self.sent[1][1])

    def test_a_message_that_did_not_reach_its_session_shows_and_goes_again_once_another_process_of_it_runs(self):
        """A message that did not reach its session is never dropped: the card says so, and it goes again at the
        next look once another process of the session runs (a resumed session); the process it missed gets no new
        try each turn."""
        self.answer = ("not reached", messenger.GONE)
        self.run_once()
        card = tellcard.card(self.config, "api", 199, BRANCH, self.found)
        self.assertEqual((card["told"]["status"], card["told"]["name"], card["told"]["notice"]),
                         ("not reached", "API-12", messenger.GONE))
        self.say(thread.REVIEW, ["f1"], "it matters: the upload retries forever")
        self.assertEqual(self.due(T0 + timedelta(minutes=1)), [], "the process it missed: no new try each turn")
        self.answer = ("sent", "")
        self.found = [dict(session("API-12"), pid=4242, name="API-12-web")]   # resumed in a new process, renamed
        self.assertEqual(self.due(T0 + timedelta(minutes=2)), [("api", 199)], "another process of it: a run")
        thread.release(self.config["state_dir"], "api", 199)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertEqual(self.sent[1][0], "API-12-web")
        self.assertIn("2 open findings", self.sent[1][1], "what did not reach it, the open findings first")
        self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "sent")

    def test_a_message_that_timed_out_is_never_sent_again_and_settles_by_the_log(self):
        """Seen 2026-10-19: "claude: no answer in 120 s" left PRs stuck; 2026-10-27 the resend came twice. A timeout
        is told as unknown, sent once; two minutes later the session's log says whether it arrived."""
        self.answer = ("failed", "claude: no answer in 120 s")
        log = os.path.join(self.tmp, "s.jsonl")
        open(log, "w").close()
        with mock.patch.object(reviews.TellHands, "pause"), mock.patch.object(reviews.TellHands, "log",
                                                                              lambda hands, session: log), \
                mock.patch.object(devtell.health, "transcript", lambda session: log):
            self.run_once()
            self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], reviews.UNKNOWN)
            self.assertEqual(self.due(T0 + timedelta(minutes=2)), [], "no resend at the next look")
            devtell.settle(self.config, T0 + timedelta(minutes=3))
            self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "not delivered")
            self.assertEqual(len(self.sent), 1, "sent once")

    def test_a_message_that_timed_out_and_landed_later_settles_as_delivered(self):
        self.answer = ("failed", "claude: no answer in 120 s")
        log = os.path.join(self.tmp, "s.jsonl")
        open(log, "w").close()
        with mock.patch.object(reviews.TellHands, "pause"), mock.patch.object(reviews.TellHands, "log",
                                                                              lambda hands, session: log), \
                mock.patch.object(devtell.health, "transcript", lambda session: log), \
                mock.patch.object(devtell, "size", lambda session: None):   # no log size at the send: the mark settles it
            self.run_once()
            with open(log, "w") as out:                   # the busy session ended its turn and took it
                out.write(self.sent[0][1])
            devtell.settle(self.config, T0 + timedelta(minutes=3))
        self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "delivered")

    def test_a_failure_that_is_no_timeout_is_not_sent_again_though_its_session_is_idle(self):
        self.answer = ("failed", "the messenger did not start")
        self.run_once()
        self.assertEqual(self.due(T0 + timedelta(minutes=2)), [])
        self.assertEqual(len(self.sent), 1)

    def test_tell_again_goes_to_the_sessions_newest_process_under_its_new_name(self):
        """#74's "Tell API-12 again" went to the old name and failed the same way: the old window, still named
        API-12, was taken for the session. It goes to the process updated last, under the name it has there."""
        self.answer = ("not reached", messenger.GONE)
        self.run_once()
        stale = dict(session("API-12"), pid=1111, started=5, updated=2)              # the old window, still open
        self.found = [dict(session("API-12"), name="API-12-web", started=1, updated=9), stale]
        self.say(thread.REVIEW, ["f1"], "it matters: the upload retries forever")
        self.assertEqual(self.due(T0 + timedelta(minutes=1)), [], "renamed in the process it missed: it waits")
        self.answer = ("sent", "")
        tellcard.press(self.config, "api", 199, "again", "id-API-12", "API-12-web")
        self.run_once(T0 + timedelta(minutes=2))
        told = devtell.of(self.config, "api", 199)["told"]
        self.assertEqual((self.sent[1][0], told["session"], told["pid"], told["status"]),
                         ("API-12-web", "id-API-12", session("API-12")["pid"], "sent"))

    def test_after_change_session_what_did_not_go_goes_to_the_session_picked(self):
        """The card says the message did not go: the session you pick there gets what waited, at the next look."""
        myprs.put_auto_fix(self.config, "api", 199, False, "test")   # off: only the review's answers go
        self.say(thread.REVIEW, ["f1"], "it matters: the upload retries forever")
        self.answer = ("failed", "the messenger did not start")
        self.run_once()
        self.found = [session("API-12"), session("API-7", "/work/api-2")]
        self.assertTrue(ticketsession.switch(self.config, "api", 199, "id-API-7", "API-7", found=self.found, now=T0)[0])
        self.answer = ("sent", "")
        self.assertEqual(self.due(T0 + timedelta(minutes=1)), [("api", 199)], "the session picked takes it")
        thread.release(self.config["state_dir"], "api", 199)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(self.sent[1][0], "API-7")
        self.assertIn("review (f1): it matters: the upload retries forever", self.sent[1][1], "nothing lost")

    def test_with_auto_fix_off_a_send_press_that_did_not_reach_its_session_goes_again(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        tellcard.owe(self.config, "api", 199, ["f1"])           # Send on f1
        self.answer = ("not reached", messenger.GONE)
        self.run_once()
        self.answer = ("sent", "")
        self.found = [dict(session("API-12"), pid=4242)]       # resumed in a new window
        self.assertEqual(self.due(T0 + timedelta(minutes=1)), [("api", 199)])
        thread.release(self.config["state_dir"], "api", 199)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 2)
        self.assertIn("The retry never stops.", self.sent[1][1], "f1 again")

    def test_what_auto_fix_sent_and_did_not_reach_its_session_does_not_go_once_auto_fix_is_off(self):
        self.answer = ("not reached", messenger.GONE)
        self.run_once()                                   # the open findings, by Auto-fix
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.answer = ("sent", "")
        self.found = [dict(session("API-12"), pid=4242)]       # resumed in a new window
        self.due(T0 + timedelta(minutes=1))
        thread.release(self.config["state_dir"], "api", 199)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "off: nothing is sent by itself")

    def test_a_message_not_delivered_brings_send_back_for_its_findings(self):
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        with open(os.path.join(logs, "id-API-12.jsonl"), "w") as out:
            out.write("{}\n")
        self.run_once()
        self.assertEqual(sorted(thread.unanswered(thread.of(self.config["state_dir"], "api", 199))), ["f1", "f2"])
        devtell.settle(self.config, T0 + timedelta(minutes=3))
        self.assertEqual(thread.unanswered(thread.of(self.config["state_dir"], "api", 199)), {},
                         "its session never took it: Send to my session is back")

    # ---------- the review's answer goes back to the session that asked ----------

    def reply_from(self, name, ids, text, at):
        """Your side's reply command, run in the session named `name` (caller.who()'s)."""
        return threadreply.reply(self.config, "api", 199, ids, text, thread.YOU, at,
                                 session={"session": f"id-{name}", "name": name})

    def review_answers(self, ids, text, at):
        return threadreply.reply(self.config, "api", 199, ids, text, thread.REVIEW, at)

    def test_the_reviews_answer_goes_to_the_session_that_sent_the_reply_and_the_card_names_it(self):
        """2026-10-08: a session replied while another was told; the answer went to the one told, which ignored it."""
        self.found = [session("API-12"), session("API-7", "/work/web")]
        self.run_once()                                   # API-12, the ticket's own, told the findings
        self.reply_from("API-7", "f1", "why does it never stop?", T0)
        with self.window():
            self.run_once(T0 + timedelta(minutes=1), hands=door_hands([]))
        self.review_answers("f1", "it retries on every error", T0 + timedelta(minutes=2))
        self.run_once(T0 + timedelta(minutes=3))
        self.assertEqual([name for name, _ in self.sent], ["API-12", "API-7"])
        self.assertIn("review (f1): it retries on every error", self.sent[1][1])
        threadsays.marked(self.config, "api", 199, "f2", "done", T0 + timedelta(minutes=4))
        self.run_once(T0 + timedelta(minutes=5))
        self.assertEqual(self.sent[2][0], "API-12", "what pr-watch says by itself still goes to the ticket's own")
        self.assertNotIn("it retries", self.sent[2][1], "the answer went once")
        self.assertEqual(devtell.who(self.config, "api", 199), "API-12", "the telling line stays the ticket's own")
        shown = threadcard.replies(thread.of(self.config["state_dir"], "api", 199))["f1"]
        self.assertEqual([one["who"] for one in shown], ["API-7", "review"], "the card names who sent it")

    def test_an_answer_whose_session_is_gone_or_did_not_take_it_goes_to_the_tickets_own(self):
        self.run_once()
        self.reply_from("API-7", "f1", "why?", T0)
        self.review_answers("f1", "it loops", T0 + timedelta(minutes=1))
        self.run_once(T0 + timedelta(minutes=2), review=False)   # API-7 is not in the list: gone
        self.assertEqual(self.sent[1][0], "API-12")
        self.assertIn("review (f1): it loops", self.sent[1][1])
        self.found.append(session("API-7", "/work/web"))
        self.reply_from("API-7", "f2", "why?", T0 + timedelta(minutes=3))
        self.review_answers("f2", "it leaks", T0 + timedelta(minutes=4))
        answers, sent = {"API-7": ("failed", "the messenger did not start"), "API-12": ("sent", "")}, []
        threadcarry.run(self.config, "api", 199, T0 + timedelta(minutes=5), found=self.found, look=self.look,
                        send=lambda config, target, text: sent.append((target["name"], text)) or answers[target["name"]],
                        review=False)
        self.assertEqual([name for name, _ in sent], ["API-7", "API-12"])
        self.assertIn("review (f2): it leaks", sent[1][1], "its send failed: the ticket's own gets it")

    def test_the_turn_starts_a_run_for_an_answer_going_back_also_with_nobody_on_the_ticket(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.reply_from("API-7", "f1", "why?", T0)
        thread.given(self.config["state_dir"], "api", 199, thread.REVIEW, 1)   # the review has it
        self.review_answers("f1", "it loops", T0 + timedelta(minutes=1))
        self.assertEqual(self.due(T0 + timedelta(minutes=2), found=[session("API-7", "/work/web")]), [("api", 199)],
                         "a send: in a process of its own, never in the turn")

    # ---------- the turn ----------

    def test_the_turn_starts_one_run_for_something_new_and_none_for_nothing(self):
        self.assertEqual(self.due(T0), [("api", 199)])
        self.assertEqual(self.due(T0), [], "claimed once: two turns side by side start one")
        thread.release(self.config["state_dir"], "api", 199)
        self.run_once()
        self.assertEqual(self.due(T0 + timedelta(minutes=1)), [], "told, and nothing new")
        threadsays.reviewed(self.config, "api", 199, self.review, T0)
        self.assertEqual(self.due(T0 + timedelta(minutes=2)), [("api", 199)], "a new message")

    def test_a_session_opened_on_the_branch_later_is_found_by_the_turn(self):
        self.found = []
        self.run_once()
        self.assertEqual(self.due(T0 + timedelta(minutes=1), found=[]), [])
        self.assertEqual(self.due(T0 + timedelta(minutes=2), found=[session("API-12")]), [("api", 199)])

    def test_a_pr_merged_or_closed_loses_its_threads_its_switch_and_its_telling(self):
        self.run_once()
        self.say(thread.YOU, ["f1"], "fixed locally", who="API-12")
        repos = [{"name": "api", "mine": [{"number": 200}]}, {"name": "web", "error": "HTTP 500", "mine": []}]
        self.assertEqual(threadcarry.forget(self.config, repos),
                         ["api#199: merged or closed, its threads with your session dropped"])
        self.assertEqual((thread.read(self.config["state_dir"]), myprs.auto_fixes(self.config), devtell.read(self.config)),
                         ({}, {}, {}))
        self.assertEqual(threadcarry.forget(self.config, repos), [], "once")

    def test_a_clean_up_while_another_is_under_way_leaves_the_lines_to_that_one(self):
        self.run_once()
        repos = [{"name": "api", "mine": [{"number": 200}]}]
        with oneturn.alone(self.config, "forget") as first:
            self.assertTrue(first)
            self.assertEqual(threadcarry.forget(self.config, repos), [], "the other one logs it")
            self.assertTrue(thread.read(self.config["state_dir"]), "and nothing is dropped twice")
        self.assertEqual(threadcarry.forget(self.config, repos),
                         ["api#199: merged or closed, its threads with your session dropped"])

    def test_a_turn_while_another_is_under_way_does_nothing(self):
        with oneturn.alone(self.config, "due") as first:
            self.assertTrue(first)
            self.assertEqual(self.due(T0), [], "something is owed, and the other turn has it")
        self.assertEqual(self.due(T0), [("api", 199)])

    # ---------- the hook ----------

    def test_the_hook_is_silent_for_a_session_told_already_and_for_another_one_on_the_pr(self):
        with mock.patch.object(threadhint.prwatch, "session_repo", return_value=self.config["repos"][0]), \
                mock.patch.object(devsession, "branch_of", return_value=BRANCH), \
                mock.patch.object(health, "messaging", return_value=True):
            self.run_once()
            self.assertEqual(threadhint.line(self.config, "id-API-12", "/work/api", T0), "", "told by its message")
            self.assertEqual(threadhint.line(self.config, "id-API-7", "/work/api-2", T0), "",
                             "API-12 is the PR's own session: another one hears nothing")
            os.remove(devtell.path(self.config))
            os.remove(ticketsession.path(self.config))
            said = threadhint.line(self.config, "id-API-9", "/work/api", T0)
            self.assertIn("2 open findings of the private review at 1111111", said)
            self.assertIn("reply api 199", said)
            self.assertTrue(said.endswith(threadhint.FROM))
            self.assertEqual(threadhint.line(self.config, "id-API-9", "/work/api", T0), "", "once per review")
            self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "prompt", "the first told: by its hook")
            self.assertEqual(ticketsession.read(self.config)["api#199"]["session"], "id-API-9", "and the PR's own")

    def test_the_hook_is_silent_for_a_session_you_stopped_telling_whose_stop_line_did_not_go(self):
        with mock.patch.object(threadhint.prwatch, "session_repo", return_value=self.config["repos"][0]), \
                mock.patch.object(devsession, "branch_of", return_value=BRANCH), \
                mock.patch.object(health, "messaging", return_value=True):
            self.run_once()
            tellcard.press(self.config, "api", 199, "stop", "id-API-12", "API-12")
            self.answer = ("failed", "the messenger did not start")
            self.run_once(T0 + timedelta(minutes=1))     # the stop's line did not go: told_it() is False
            self.assertEqual(threadhint.line(self.config, "id-API-12", "/work/api", T0 + timedelta(minutes=2)), "",
                             "stopped: not at its prompt either")

    # ---------- the messenger ----------

    def test_the_send_is_one_claude_run_in_the_state_folder_with_only_the_messaging_tools(self):
        running = [session("API-12", socket="/tmp/cc-socks/1.sock", started=1)]
        calls = os.path.join(self.tmp, "calls")
        fake = os.path.join(self.tmp, "claude-fake")
        with open(fake, "w") as out:
            out.write(f"#!/bin/sh\npwd > {calls}\nfor a in \"$@\"; do echo \"$a\" >> {calls}; done\n"
                      "echo 'Sending it now.'\necho 'HELD: the message waits for an approval in API-12'\n")
        os.chmod(fake, os.stat(fake).st_mode | stat.S_IEXEC)
        with mock.patch.dict(os.environ, {"PR_WATCH_CLAUDE": fake}):
            status = messages.send(self.config, session("API-12"), "the message", found=running)
        self.assertEqual(status, ("held", "the message waits for an approval in API-12"))
        with open(calls) as source:
            lines = source.read().split("\n")
        self.assertEqual(os.path.realpath(lines[0]), os.path.realpath(self.config["state_dir"]))
        self.assertEqual(lines[1], "-p")
        flags = lines[lines.index("--tools"):]
        self.assertEqual(flags[:8], ["--tools", "SendMessage,ToolSearch", "--allowedTools", "SendMessage", "ToolSearch",
                                     "--permission-mode", "dontAsk", "--strict-mcp-config"],
                         "those tools and nothing else: no MCP server, no CLAUDE.md")
        self.assertEqual(flags[8], "--safe-mode")
        self.assertEqual(lines[lines.index("--tools") - 2:lines.index("--tools")], ["--name", "PR Watch · to API-12"],
                         "named by the key it carries to: ListAgents and the dev board say what it is")
        prompt = "\n".join(lines[2:lines.index("--tools") - 2])
        self.assertIn('SendMessage to "uds:/tmp/cc-socks/1.sock" (the Claude session API-12, session id id-API-12, '
                      'folder /work/api)', prompt)
        self.assertIn("never a name", prompt)
        self.assertIn("-----\nthe message\n-----", prompt)
        self.assertEqual(messenger.verdict(mock.Mock(stdout="SENT\n", stderr="", returncode=0)), ("sent", ""))
        self.assertEqual(messenger.verdict(mock.Mock(stdout="", stderr="boom", returncode=1)), ("failed", "boom"))


class TicketPrsStartAsTheirTicketSays(unittest.TestCase):
    """A PR of yours first seen at a check (threadcarry.forget) starts with Auto-fix and Auto-push off, for you to read
    its findings first; on when its ticket's PR Watch session was started Fully automatic (Start's dialog), so its
    findings reach its session with nobody pressing anything. The maintainer, 2026-10-20: "if I start a ticket auto
    flow, autofix should be on by default without any delay or restriction", "I check on found bugs and decide if I
    want to enable the autofix"."""

    setUp, save_review, look, send, run_once = Carry.setUp, Carry.save_review, Carry.look, Carry.send, Carry.run_once

    def met(self, *prs):
        threadcarry.forget(self.config, [{"name": "api", "mine": [dict(number=number, branch=branch)
                                                                     for number, branch in prs]}])

    def start(self, full, branch="API-12-retry"):
        os.remove(myprs.autofix.path(self.config))           # nothing turned on by hand: the PR is new
        tickets.settle_start(self.config["state_dir"], "API-12", None, {
            "key": "API-12", "repo": "api", "state": "started", "session": "id-API-12", "full": full})
        self.met()                                            # the first check: no PR of yours open yet
        self.met((199, branch))                               # the ticket's session opened its PR

    def test_a_fully_automatic_tickets_first_pr_has_auto_fix_and_auto_push_on(self):
        self.start(True)
        self.assertTrue(myprs.auto_fix_on(self.config, "api", 199))
        self.assertTrue(fixpush.on(self.config["state_dir"], "api", 199))
        self.assertEqual(tickets.start_record(self.config["state_dir"], "API-12")["prs"], ["api#199"],
                         "its record knows the PR, for its switch")
        self.run_once()
        self.assertEqual([name for name, _ in self.sent], ["API-12"])
        self.assertIn("f1 · src/retry.py:42", self.sent[0][1])
        self.assertIn("git add", self.sent[0][1], "to fix and stage, as with Auto-fix turned on by hand")

    def test_build_it_then_i_decide_leaves_both_off(self):
        self.start(False)
        self.assertFalse(myprs.auto_fix_on(self.config, "api", 199))
        self.assertFalse(fixpush.on(self.config["state_dir"], "api", 199))
        self.run_once()
        self.assertEqual(self.sent, [], "off: nothing by itself, the findings wait for you")

    def test_a_pr_with_no_ticket_starts_with_both_off(self):
        self.start(True, branch="feature/retry")
        self.assertFalse(myprs.auto_fix_on(self.config, "api", 199))
        self.assertFalse(fixpush.on(self.config["state_dir"], "api", 199))

    def test_a_pr_turned_off_by_hand_is_not_turned_on_again(self):
        self.start(True)
        myprs.put_auto_fix(self.config, "api", 199, False, "dashboard: its My PRs card")
        self.met((199, "API-12-retry"))
        self.assertFalse(myprs.auto_fix_on(self.config, "api", 199))
        self.run_once()
        self.assertEqual(self.sent, [])


if __name__ == "__main__":
    unittest.main()
