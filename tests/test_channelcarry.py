"""pr-watch tells the Claude session on your PR's branch each new finding, and carries the channel's messages both
ways (bin/devsession.py, bin/devtell.py, bin/channelcarry.py). The maintainer: "we gotta signal a dev session from
another session that a channel needs listening to", "just find the session with the same branch, and only show the
picker if there are multiple", "if it's off no messaging, if it's on, fixing found issues automatically". Seen on a
PR: the dev session heard nothing for 4.5 h (the hook speaks only at a prompt; a watch ends after 30 min). No sandbox:
temporary folders, a fake session list and log, a fake `claude`, the clock given."""
import json
import os
import shutil
import stat
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import autofix  # noqa: E402
import channel  # noqa: E402
import channelcarry  # noqa: E402
import channelfile  # noqa: E402
import channelhint  # noqa: E402
import channeljoin  # noqa: E402
import channeltalk  # noqa: E402
import devsession  # noqa: E402
import devtell  # noqa: E402
import minechannel  # noqa: E402
import paneinput  # noqa: E402
import presence  # noqa: E402
import selfreview  # noqa: E402

T0 = datetime(2026, 10, 6, 9, 0, tzinfo=timezone.utc)
BRANCH = "feature/retry"
REVIEW_SESSION = "5e55-review"


def session(name, cwd="/work/api", messaging=True, **more):
    return dict({"pid": 1, "session": f"id-{name}", "name": name, "cwd": cwd, "busy": False, "tmux": "",
                 "pr_watch": False, "headless": False, "messaging": messaging, "since": "2026-10-06T08:00:00Z"}, **more)


class Carry(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "auto_fix": {"on": True}, "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(channel.folder(self.config))
        self.review = {"head": "1" * 40, "branch": BRANCH, "findings": [
            {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": ""}]}
        self.save_review()
        self.record = channel.open_channel(self.config, self.config["repos"][0], 199, "Retry", self.review, "/r", T0)
        autofix.put(self.config, "api", 199, True, "test")    # the PR's own Auto-fix, on its card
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
        return channelcarry.run(self.config, "api", 199, at, send=self.send, found=self.found, look=self.look, **more)

    def file(self):
        return channel.opened(self.config, "api", 199)["file"]

    # ---------- which session ----------

    def test_only_a_session_on_the_prs_branch_counts_the_newest_discussion_first_and_the_picked_one_before_it(self):
        found = [session("main", "/work/api-main"), session("web", "/work/web"), session("API-12"),
                 session("review", tmux="pr-watch-api-199", pr_watch=True), session("runner", headless=True),
                 session("API-7", "/work/api-2"), dict(session("own"), session=REVIEW_SESSION), session("nowhere", "/tmp")]
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        for name, when in (("API-12", 100), ("API-7", 200)):
            path = os.path.join(logs, f"id-{name}.jsonl")
            open(path, "w").close()
            os.utime(path, (when, when))
        there = devsession.on_branch(self.config, "api", BRANCH, found, {REVIEW_SESSION}, self.look)
        self.assertEqual([one["name"] for one in there], ["API-7", "API-12"], "the most recent discussion first")
        self.assertEqual([one["name"] for one in devsession.ordered(there, "id-API-12")], ["API-12", "API-7"])
        self.assertEqual(devsession.on_branch(self.config, "api", BRANCH, None, (), self.look), [], "no list on this Mac")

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

    def test_the_session_list_says_headless_messaging_and_since(self):
        folder = os.path.join(self.tmp, "sessions")
        os.makedirs(folder)
        for pid, more in ((os.getpid(), {"peerProtocol": 1, "messagingSocketPath": "/tmp/s", "statusUpdatedAt": 1791277200000}),
                          (os.getppid(), {"entrypoint": "sdk-cli"})):
            with open(os.path.join(folder, f"{pid}.json"), "w") as out:
                json.dump(dict({"pid": pid, "sessionId": f"s{pid}", "cwd": "/w", "status": "idle"}, **more), out)
        listed = {one["pid"]: one for one in presence.sessions(folder)}
        self.assertEqual((listed[os.getpid()]["messaging"], listed[os.getpid()]["headless"],
                          listed[os.getpid()]["since"]), (True, False, "2026-10-06T09:00:00Z"))
        self.assertEqual((listed[os.getppid()]["messaging"], listed[os.getppid()]["headless"]), (False, True))
        self.assertTrue(presence.messaging(f"s{os.getpid()}", folder))
        self.assertFalse(presence.messaging(f"s{os.getppid()}", folder))

    # ---------- what is told ----------

    def test_the_first_find_tells_the_open_findings_once_with_no_press(self):
        self.run_once()
        self.assertEqual(len(self.sent), 1)
        name, text = self.sent[0]
        self.assertEqual(name, "API-12")
        self.assertTrue(text.startswith(f"pr-watch, api #199 ({BRANCH}), channel api-199: 2 open findings of the "
                                        "private review at 1111111."), text)
        self.assertIn("f1 · src/retry.py:42\nThe retry never stops.", text)
        self.assertIn("run the repo's tests, stage what you changed (git add)", text)
        self.assertIn("never commit, never push", text)
        self.assertIn(f"Answer in the channel file {self.file()}", text)
        self.assertIn("No watch", text)
        told = devtell.of(self.config, "api", 199)["told"]
        self.assertEqual((told["session"], told["what"], told["status"]), ("id-API-12", "f1, f2", "sent"))
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "nothing new: nothing sent")

    def test_each_new_review_result_and_mark_is_told_and_acks_and_leaves_are_not(self):
        self.run_once()
        self.review["findings"].append({"id": "f3", "file": "a.py", "line": 1, "problem": "New.", "fix": "", "since": "new"})
        self.save_review()
        channeltalk.result(self.config, "api", 199, dict(self.review, findings=self.review["findings"]), T0)
        channeltalk.marked(self.config, "api", 199, "f2", "not relevant", T0)
        channeltalk.append(self.file(), T0, "review", "all", "leave")
        channeltalk.append(self.file(), T0, "review", "api", "ack")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 2)
        text = self.sent[1][1]
        self.assertIn("2 new messages for you", text)
        self.assertIn("### review → api: private review at 1111111: 1 new, 0 fixed, 2 still open", text)
        self.assertIn("f3 · a.py:1\nNew.", text)
        self.assertIn("### pr-watch → all: f2 marked not relevant on the card by the person: final", text)
        self.assertNotIn("leave", text.split("for you.")[1].split("Auto-fix")[0])

    def test_a_close_is_told_with_nothing_to_answer(self):
        self.run_once()
        channel.close(self.config, "api", 199, "all fixed at 1111111", T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertIn("### pr-watch → all: close", self.sent[1][1])
        self.assertTrue(self.sent[1][1].endswith(devtell.CLOSED))

    def test_auto_fix_off_tells_nothing_by_itself_and_a_send_press_still_goes(self):
        self.config["auto_fix"] = {"on": False}
        self.run_once()
        channeltalk.result(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, [], "off: no message by itself")
        self.assertEqual(channelhint.line(self.config, "id-API-12", "/work/api"), "", "and no hook line either")
        self.assertEqual(devtell.card(self.config, "api", 199, BRANCH, self.found)["state"], "off")
        devtell.owe(self.config, "api", 199, ["f2"])          # a Send press (dashboard/minechannel.py), f2 in the channel
        self.run_once(T0 + timedelta(minutes=2))
        self.assertEqual(len(self.sent), 1)
        text = self.sent[0][1]
        self.assertIn("sent from its My PRs card, 1 finding of the private review at 1111111", text)
        self.assertIn("f2 · src/db.py:9", text)
        self.assertNotIn("f1 · ", text)
        self.assertIn("Auto-fix is off: list these findings to your user", text)
        self.assertNotIn("git add", text)

    def test_the_prs_own_auto_fix_off_tells_nothing_by_itself_and_a_send_press_still_goes(self):
        """Item: "Auto-fix per PR": Enable Auto-fix on, the PR's own Auto-fix off (the default)."""
        autofix.put(self.config, "api", 199, False, "test")
        self.run_once()
        channeltalk.result(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, [], "its Auto-fix off: no message by itself")
        self.assertEqual(devtell.card(self.config, "api", 199, BRANCH, self.found)["state"], "off")
        with mock.patch.object(channelhint, "channel_on_branch", return_value=(channel.opened(self.config, "api", 199),
                                                                                self.review)), \
                mock.patch.object(channelhint.prwatch, "session_repo", return_value=self.config["repos"][0]), \
                mock.patch.object(devsession, "branch_of", return_value=BRANCH):
            self.assertEqual(channelhint.line(self.config, "id-API-12", "/work/api", T0), "", "and no hook line")
        devtell.owe(self.config, "api", 199, ["f1"])          # a Send press
        self.run_once(T0 + timedelta(minutes=2))
        self.assertIn("Auto-fix is off: list these findings to your user", self.sent[0][1])

    def test_turning_the_prs_auto_fix_on_sends_its_open_findings_also_to_a_session_told_before(self):
        """The card's switch on (dashboard/minechannel.py): the open findings owed to the session on the branch, to
        fix, though a Send told it before; then each new message by itself."""
        autofix.put(self.config, "api", 199, False, "test")
        devtell.owe(self.config, "api", 199, ["f2"])          # a Send press while it was off
        self.run_once()
        self.assertIn("Auto-fix is off", self.sent[0][1])
        autofix.put(self.config, "api", 199, True, "test")
        devtell.owe(self.config, "api", 199, ["f1", "f2"])    # what turning it on owes
        self.run_once(T0 + timedelta(minutes=1))
        self.assertIn("sent from its My PRs card, 2 findings of the private review at 1111111.", self.sent[1][1])
        self.assertIn("Auto-fix is on: fix each finding in this checkout", self.sent[1][1])
        channeltalk.marked(self.config, "api", 199, "f2", "not relevant", T0)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertIn("f2 marked not relevant on the card by the person: final", self.sent[2][1], "then by itself")

    def test_a_flip_of_auto_fix_changes_the_next_send(self):
        self.config["auto_fix"] = {"on": False}
        self.run_once()
        self.assertEqual(self.sent, [])
        self.config["auto_fix"] = {"on": True}
        self.run_once(T0 + timedelta(minutes=1))
        self.assertIn("2 open findings", self.sent[0][1])
        self.assertIn("Auto-fix is on", self.sent[0][1])

    def test_with_none_on_the_branch_nothing_is_sent_and_the_box_says_who_is_told_later(self):
        self.found = [session("main", "/work/api-main")]
        self.run_once()
        self.assertEqual(self.sent, [])
        card = devtell.card(self.config, "api", 199, BRANCH, [])
        self.assertEqual(card, {"state": "none", "branch": BRANCH})

    def test_a_claude_code_without_messaging_gets_no_send_the_hooks_way(self):
        self.found = [session("API-12", messaging=False)]
        self.run_once()
        self.assertEqual(self.sent, [])
        self.assertEqual(devtell.card(self.config, "api", 199, BRANCH, self.found)["state"], "no messaging")

    # ---------- several, pick, stop ----------

    def test_two_on_the_branch_picking_the_other_switches_the_sends_and_one_that_leaves_is_dropped(self):
        self.found = [session("API-12"), session("API-7", "/work/api-2")]
        self.run_once()
        self.assertEqual(self.sent[0][0], "API-12")
        card = devtell.card(self.config, "api", 199, BRANCH, self.found)
        self.assertEqual([one["name"] for one in card["sessions"]], ["API-12", "API-7"], "a picker of only those")
        self.assertEqual(devtell.press(self.config, "api", 199, "pick", "id-API-7", "API-7"),
                         (True, "API-7 is the session told from now on"))
        self.assertEqual(devtell.card(self.config, "api", 199, BRANCH, self.found)["name"], "API-7", "picked: first")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(self.sent[1][0], "API-7")
        self.assertIn("2 open findings", self.sent[1][1])
        self.found = [session("API-12"), session("API-7", "/work/api-main")]   # it left the branch
        channeltalk.result(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertEqual(self.sent[2][0], "API-12", "the one that left is dropped at the next send")

    def test_the_session_told_stays_the_one_told_while_it_is_on_the_branch(self):
        logs = os.path.join(self.tmp, "claude", "projects", "work-api")
        os.makedirs(logs)
        touch = lambda name, when: (open(os.path.join(logs, f"id-{name}.jsonl"), "a").close(),
                                    os.utime(os.path.join(logs, f"id-{name}.jsonl"), (when, when)))
        touch("API-12", 100)
        touch("API-7", 200)
        self.found = [session("API-12"), session("API-7", "/work/api-2")]
        self.run_once()
        self.assertEqual(self.sent[0][0], "API-7", "the most recent discussion is told first")
        touch("API-12", 300)                              # you type in the other one: it is the newest now
        channeltalk.result(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual([name for name, _ in self.sent], ["API-7", "API-7"], "the one told stays told")
        self.assertIn("1 new message for you", self.sent[1][1], "its result, not the findings again")
        self.assertEqual(devtell.card(self.config, "api", 199, BRANCH, self.found)["name"], "API-7")

    def test_the_session_told_stays_across_a_close_and_a_reopen(self):
        self.run_once()
        channel.close(self.config, "api", 199, "all fixed at 1111111", T0)
        self.run_once(T0 + timedelta(minutes=1))
        channel.due(self.config, T0 + timedelta(minutes=1))
        self.assertTrue(channel.opened(self.config, "api", 199).get("closed"))
        channel.open_channel(self.config, self.config["repos"][0], 199, "Retry", self.review, "/r", T0 + timedelta(hours=1))
        self.run_once(T0 + timedelta(hours=1))
        self.assertEqual([name for name, _ in self.sent], ["API-12"] * 3)
        self.assertIn("1 new message for you", self.sent[2][1], "the reopened channel's first message, once")
        self.assertIn("f1 · src/retry.py:42", self.sent[2][1])

    def test_a_carried_close_waits_for_no_ack_only_for_pr_watch_to_carry_it(self):
        channel.close(self.config, "api", 199, "all fixed at 1111111", T0)
        channel.due(self.config, T0 + timedelta(seconds=5))
        self.assertFalse(channel.opened(self.config, "api", 199).get("closed"), "not carried yet")
        self.run_once(T0 + timedelta(seconds=10))
        channel.due(self.config, T0 + timedelta(seconds=11))
        self.assertEqual(channel.opened(self.config, "api", 199).get("noAck"), [], "nobody listens to ack")

    def test_auto_fix_off_with_a_session_there_starts_no_process_for_a_message(self):
        self.config["auto_fix"] = {"on": False}
        started = []
        channelcarry.due(self.config, T0, start=lambda *pr: started.append(pr), found=self.found, look=self.look)
        channeltalk.result(self.config, "api", 199, self.review, T0)
        channelcarry.due(self.config, T0 + timedelta(minutes=1), start=lambda *pr: started.append(pr),
                         found=self.found, look=self.look)
        self.assertEqual((started, self.sent), ([], []), "nothing to send: the cursor moves in the turn")
        self.assertEqual(channel.opened(self.config, "api", 199)["carry"], len(channelfile.sent(self.file())))
        devtell.owe(self.config, "api", 199, ["f1"])
        channelcarry.due(self.config, T0 + timedelta(minutes=2), start=lambda *pr: started.append(pr),
                         found=self.found, look=self.look)
        self.assertEqual(started, [("api", 199)], "a Send press: a run that sends")

    def test_the_phone_gets_no_picker_of_your_sessions(self):
        tell = {"state": "telling", "name": "API-12", "sessions": [{"name": "API-12", "asked": "what you typed"}]}
        body = {"ok": True, "status": {"myPrs": [{"repo": "api", "channel": {"tell": tell}}, {"repo": "web"}]}}
        phone = minechannel.mac_only(body, True)
        self.assertEqual(phone["status"]["myPrs"][0]["channel"]["tell"], {"state": "telling", "name": "API-12"})
        self.assertIn("sessions", body["status"]["myPrs"][0]["channel"]["tell"], "the Mac's answer is untouched")
        self.assertIs(minechannel.mac_only(body, False), body)

    def test_stop_telling_says_so_once_then_nothing_and_tell_again_sends_the_findings(self):
        self.run_once()
        devtell.press(self.config, "api", 199, "stop", "id-API-12", "API-12")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertIn("pr-watch stops telling you about this PR", self.sent[1][1])
        self.assertEqual(devtell.card(self.config, "api", 199, BRANCH, self.found)["state"], "stopped")
        channeltalk.result(self.config, "api", 199, self.review, T0)
        self.run_once(T0 + timedelta(minutes=2))
        self.assertEqual(len(self.sent), 2, "stopped: nothing more")
        devtell.press(self.config, "api", 199, "again", "id-API-12", "API-12")
        self.run_once(T0 + timedelta(minutes=3))
        self.assertIn("2 open findings", self.sent[2][1])
        self.assertEqual(devtell.card(self.config, "api", 199, BRANCH, self.found)["state"], "telling")
        self.assertEqual(devtell.press(self.config, "api", 199, "go", "x"), (False, "which session?"))

    # ---------- delivery ----------

    def test_a_held_message_is_said_and_one_info_record_and_the_next_still_goes(self):
        self.answer = ("held", "waits for approval in API-12")
        self.run_once()
        card = devtell.card(self.config, "api", 199, BRANCH, self.found)
        self.assertEqual((card["told"]["status"], card["told"]["notice"]), ("held", "waits for approval in API-12"))
        with open(os.path.join(self.config["state_dir"], "errors.log")) as source:
            records = [json.loads(line) for line in source if line.strip()]
        self.assertEqual([(one["severity"], one["message"]) for one in records],
                         [("info", "api #199: pr-watch's message to API-12 waits for your approval there (api)")])
        self.answer = ("sent", "")
        channeltalk.result(self.config, "api", 199, self.review, T0)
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
        devtell.press(self.config, "api", 199, "again", "id-API-12")
        self.run_once(T0 + timedelta(minutes=4))
        with open(log, "a") as out:
            out.write('{"type": "user"}\n')
        devtell.settle(self.config, T0 + timedelta(minutes=7))
        self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "delivered")

    # ---------- the review's side ----------

    def test_your_message_to_the_review_is_typed_into_its_window_and_the_reviews_own_is_not(self):
        channel.joined(self.config, "api", 199, "open session", "pr-watch-api-199-channel", None, REVIEW_SESSION)
        typed = []
        channeltalk.append(self.file(), T0, "review", "api", "f1 matters", "Because the loop never ends.")
        channeltalk.append(self.file(), T0, "api", "review", "fixed locally: f1", "The loop stops after three tries.")
        channeltalk.append(self.file(), T0, "api", "review", "ack")
        with mock.patch.object(channeljoin, "answering", return_value=True):
            self.run_once(type_into=lambda name, text, log, before: typed.append((name, text)) or paneinput.SENT)
        self.assertEqual(len(typed), 1)
        name, text = typed[0]
        self.assertEqual(name, "pr-watch-api-199-channel")
        self.assertIn("### api → review: fixed locally: f1\nThe loop stops after three tries.", text)
        self.assertNotIn("f1 matters", text, "the review's own message is not typed back")
        self.assertNotIn("→ review: ack", text)
        self.assertEqual(channel.opened(self.config, "api", 199)["carry"], len(channelfile.sent(self.file())))

    def test_a_review_that_left_joins_again_once_to_read_it(self):
        channel.joined(self.config, "api", 199, "open session", "pr-watch-api-199-channel", None, REVIEW_SESSION)
        channel.left(self.config, "api", 199, REVIEW_SESSION, T0)
        joins = []
        channeltalk.append(self.file(), T0, "api", "review", "why f2?")
        self.run_once(join=lambda *pr: joins.append(pr))
        channeltalk.append(self.file(), T0, "api", "review", "and f1?")
        self.run_once(T0 + timedelta(minutes=1), join=lambda *pr: joins.append(pr))
        self.assertEqual(joins, [("api", 199)], "asked to join once")

    # ---------- the turn ----------

    def test_the_turn_starts_one_run_for_something_new_and_none_for_nothing(self):
        started = []
        channelcarry.due(self.config, T0, start=lambda *pr: started.append(pr), found=self.found, look=self.look)
        channelcarry.due(self.config, T0, start=lambda *pr: started.append(pr), found=self.found, look=self.look)
        self.assertEqual(started, [("api", 199)], "claimed once: two turns side by side start one")
        self.run_once()
        channelcarry.due(self.config, T0 + timedelta(minutes=1), start=lambda *pr: started.append(pr), found=self.found,
                         look=self.look)
        self.assertEqual(len(started), 1, "told, and nothing new")
        channeltalk.result(self.config, "api", 199, self.review, T0)
        channelcarry.due(self.config, T0 + timedelta(minutes=2), start=lambda *pr: started.append(pr), found=self.found,
                         look=self.look)
        self.assertEqual(len(started), 2, "a new message")

    def test_a_session_opened_on_the_branch_later_is_found_by_the_turn(self):
        self.found = []
        self.run_once()
        started = []
        channelcarry.due(self.config, T0 + timedelta(minutes=1), start=lambda *pr: started.append(pr), found=[],
                         look=self.look)
        self.assertEqual(started, [])
        channelcarry.due(self.config, T0 + timedelta(minutes=2), start=lambda *pr: started.append(pr),
                         found=[session("API-12")], look=self.look)
        self.assertEqual(started, [("api", 199)])

    def test_a_channel_from_before_is_not_carried(self):
        with channel.locked(self.config):
            data = channel.records(self.config)
            data["api#199"].pop("carried")
            channel.save(self.config, data)
        started = []
        channelcarry.due(self.config, T0, start=lambda *pr: started.append(pr), found=self.found, look=self.look)
        self.assertEqual((started, self.run_once()), ([], []))
        self.assertIn("Watch the channel with Monitor running", channeljoin.join_text(self.config, channel.opened(
            self.config, "api", 199)))

    def test_the_file_and_the_reviews_join_say_no_watch(self):
        with open(self.file()) as source:
            self.assertIn("**No watch:** pr-watch carries this channel", source.read())
        text = channeljoin.join_text(self.config, channel.opened(self.config, "api", 199))
        self.assertIn("No watch: pr-watch types each new message to you into this window", text)
        self.assertNotIn("Monitor", text)

    # ---------- the hook ----------

    def test_the_hook_is_silent_for_a_session_told_already_and_says_no_watch_to_one_with_messaging(self):
        with mock.patch.object(channelhint, "channel_on_branch", return_value=(channel.opened(self.config, "api", 199),
                                                                                self.review)), \
                mock.patch.object(channelhint.prwatch, "session_repo", return_value=self.config["repos"][0]), \
                mock.patch.object(devsession, "branch_of", return_value=BRANCH), \
                mock.patch.object(presence, "messaging", return_value=True):
            self.run_once()
            self.assertEqual(channelhint.line(self.config, "id-API-12", "/work/api", T0), "", "told by its message")
            self.found = [session("API-9")]
            said = channelhint.line(self.config, "id-API-7", "/work/api-2", T0)
            self.assertIn("join it with /open-channel join api-199 api", said)
            self.assertIn("auto-fix on: fix, test, stage; never commit or push; no watch: pr-watch brings each new "
                          "message", said)
            self.assertEqual(devtell.of(self.config, "api", 199)["told"]["session"], "id-API-12",
                             "a message it took is kept over a hook's line to another")
            os.remove(devtell.path(self.config))
            channelhint.line(self.config, "id-API-9", "/work/api", T0)
            self.assertEqual(devtell.of(self.config, "api", 199)["told"]["status"], "prompt", "the first told: by its hook")
        self.run_once(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "the findings are not told again to the session that heard them")

    # ---------- the messenger ----------

    def test_the_send_is_one_claude_run_in_the_state_folder_with_only_the_messaging_tools(self):
        calls = os.path.join(self.tmp, "calls")
        fake = os.path.join(self.tmp, "claude-fake")
        with open(fake, "w") as out:
            out.write(f"#!/bin/sh\npwd > {calls}\nfor a in \"$@\"; do echo \"$a\" >> {calls}; done\n"
                      "echo 'Sending it now.'\necho 'HELD: the message waits for an approval in API-12'\n")
        os.chmod(fake, os.stat(fake).st_mode | stat.S_IEXEC)
        with mock.patch.dict(os.environ, {"PR_WATCH_CLAUDE": fake}):
            status = devtell.send(self.config, session("API-12"), "the message")
        self.assertEqual(status, ("held", "the message waits for an approval in API-12"))
        with open(calls) as source:
            lines = source.read().split("\n")
        self.assertEqual(os.path.realpath(lines[0]), os.path.realpath(self.config["state_dir"]))
        self.assertEqual(lines[1], "-p")
        flags = lines[lines.index("--tools"):]
        self.assertEqual(flags[:10], ["--tools", "SendMessage,ListAgents,ToolSearch", "--allowedTools", "SendMessage",
                                      "ListAgents", "ToolSearch", "--permission-mode", "dontAsk", "--strict-mcp-config",
                                      "--safe-mode"], "those tools and nothing else: no MCP server, no CLAUDE.md")
        prompt = "\n".join(lines[2:lines.index("--tools")])
        self.assertIn('SendMessage to the Claude session named "API-12" (session id id-API-12, folder /work/api)', prompt)
        self.assertIn("-----\nthe message\n-----", prompt)
        self.assertEqual(devtell.verdict(mock.Mock(stdout="SENT\n", stderr="", returncode=0)), ("sent", ""))
        self.assertEqual(devtell.verdict(mock.Mock(stdout="", stderr="boom", returncode=1)), ("failed", "boom"))


if __name__ == "__main__":
    unittest.main()
