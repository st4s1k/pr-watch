"""PR Watch's own sessions may always run its own command, and one held by a prompt in its window says so on its card
(bin/promptwait.py, bin/health/sessionlist.py's waiting; the launch's allowed command: tests/test_devstart.py's
Guard). On 2026-10-09 an Auto-fix
session sat 49 min on a permission prompt for `pr-watch-ctl.sh ack`, though the user's settings allowed it, and three
cards said "Stuck 49 min: … has not answered · nudged at 23:10". The maintainer: "maybe PR watch should allow
sessions to use it's own commands?". No sandbox: tests/test_sessionprotocol.py's temporary folders and fake session
list."""
import json
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
import test_sessionprotocol as protocol_tests  # noqa: E402  (the module, not its classes: their tests run there only)
from test_sessionprotocol import answerclock, devtell, myprs, sessionlist, thread  # noqa: E402
import needsyou  # noqa: E402
import promptwait  # noqa: E402
import takeover  # noqa: E402
import ticketstart  # noqa: E402

T0, MIN = protocol_tests.T0, protocol_tests.MIN
CALL = "API-12 waits for your approval in its window"


class PromptHolds(protocol_tests.Setup):

    def setUp(self):
        super().setUp()
        myprs.put_auto_fix(self.config, "api", 199, False, "test")   # on, PR Watch's own takes it: test_takeover

    def listed(self, name="API-12", status="waiting", waits_for="permission prompt", at=T0):
        """Claude Code's file of one session that runs (this test's own pid), its status since `at`."""
        os.makedirs(sessionlist.FOLDER, exist_ok=True)
        with open(os.path.join(sessionlist.FOLDER, f"{name}.json"), "w") as out:
            json.dump({"pid": os.getpid(), "sessionId": f"id-{name}", "name": name, "cwd": "/work/api",
                       "status": status, "waitingFor": waits_for if status == "waiting" else None,
                       "statusUpdatedAt": int(at.timestamp() * 1000), "updatedAt": int(at.timestamp() * 1000)}, out)

    def nudges(self):
        log = thread.of(self.config["state_dir"], "api", 199).get("log") or []
        return [m for m in log if m["kind"] == thread.NUDGE]

    def test_the_session_list_says_what_a_session_waits_on_in_its_window(self):
        self.listed()
        self.assertEqual([one["waiting"] for one in sessionlist.sessions()], ["permission prompt"])
        self.listed(status="busy")
        self.assertEqual([one["waiting"] for one in sessionlist.sessions()], [""], "busy: it waits on nothing")
        self.listed(waits_for=None)
        self.assertEqual([one["waiting"] for one in sessionlist.sessions()], ["a prompt"], "waits, what for not said")

    def test_pr_watchs_session_on_a_ticket_waits_on_its_prompt_too(self):
        """Its auto mode falls back to a prompt after 3 blocks in a row or 20 in all (bin/devhands.py's
        ticket_rules()): My tickets asks its start's session (ticketstart.ACTS.prompted(), bin/tickets/own.py)."""
        self.listed()
        self.assertTrue(ticketstart.ACTS.prompted({"session": "id-API-12"}))
        self.assertFalse(ticketstart.ACTS.prompted({"session": "id-other"}), "another session's prompt")
        self.assertFalse(ticketstart.ACTS.prompted({}), "no session yet")
        self.listed(status="busy")
        self.assertFalse(ticketstart.ACTS.prompted({"session": "id-API-12"}), "approved: it goes on")

    def test_while_its_prompt_holds_it_no_nudge_no_red_and_one_call_notified_once(self):
        self.told(["f1", "f2"])
        self.listed(at=T0 + 5 * MIN)
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            for minutes in (10, 20, 25, 49):
                answerclock.due(self.config, T0 + minutes * MIN)
            self.assertEqual(self.nudges(), [], "no reminder: it cannot answer before you do")
            self.assertNotIn("stuck", answerclock.of(self.config, "api", 199).get("you") or {}, "nobody red")
            self.assertEqual(notify.call_count, 1, "its call, notified once")
            self.assertEqual(notify.call_args[0][1], f"api #199 needs your call: {CALL}")
        self.assertEqual([call["text"] for call in needsyou.of(self.config, "api", 199)], [CALL])
        self.assertEqual([call["text"] for call in needsyou.of(self.config, "api", 199, current=False)], [CALL],
                         "whatever review the card shows")
        shown = self.owners(prompted=promptwait.waiting(self.config, "api", 199))
        self.assertEqual((shown["f1"]["kind"], shown["f1"]["who"], shown["f1"]["acts"], shown["f1"]["ids"]),
                         ("approval", "API-12", "approval", ["f1", "f2"]))
        self.assertEqual(shown["f2"]["kind"], "approval")

        self.listed(status="busy", at=T0 + 50 * MIN)        # you answered its prompt: its clock counts from then
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 51 * MIN)
            self.assertEqual((self.nudges(), notify.call_count), ([], 0), "the time it waited for you does not count")
            self.assertEqual(needsyou.of(self.config, "api", 199), [], "the call is gone")
            answerclock.due(self.config, T0 + 59 * MIN)
            self.assertEqual(len(self.nudges()), 1, "10 min after the prompt was last seen")
            notify.assert_not_called()
            answerclock.due(self.config, T0 + 69 * MIN)
            self.assertIn("API-12 has not answered f1 and f2 for 69 min.", notify.call_args[0][1])
        self.assertEqual(self.owners()["f1"]["kind"], "stuck")

    def test_a_prompt_that_holds_items_it_took_is_notified_too(self):
        self.told(["f1", "f2"])
        thread.answer(self.config["state_dir"], "api", 199, ["f1", "f2"], thread.ACK, "API-12", "id-API-12", T0 + MIN)
        self.listed(at=T0 + 5 * MIN)                       # on it, then a prompt for its push: nothing owed
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + 6 * MIN)
            answerclock.due(self.config, T0 + 7 * MIN)
        self.assertEqual([one[0][1] for one in notify.call_args_list], [f"api #199 needs your call: {CALL}"])

    def test_auto_fix_does_not_take_the_pr_while_its_prompt_holds_it(self):
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        self.told(["f1", "f2"])
        own = {"session": "id-API-12", "at": "2026-10-08T14:00:00Z"}
        self.listed(at=T0 + 5 * MIN)
        self.assertFalse(takeover.owes(self.config, "api", 199, own, T0 + 15 * MIN), "it waits for you")
        answerclock.due(self.config, T0 + 15 * MIN)          # seen held at 15:07
        self.listed(status="busy", at=T0 + 16 * MIN)
        self.assertFalse(takeover.owes(self.config, "api", 199, own, T0 + 20 * MIN), "5 min since the prompt")
        self.assertTrue(takeover.owes(self.config, "api", 199, own, T0 + 25 * MIN), "10 min since the prompt")

    def test_one_prompt_on_several_prs_is_notified_once(self):
        shared = [{"key": "approval:id-API-12:2026-10-08T14:57:00Z", "id": "", "shared": True, "text": CALL}]
        with mock.patch.object(needsyou, "of", return_value=shared), \
                mock.patch.object(needsyou.prwatch, "notify_by_rule") as notify:
            needsyou.announce(self.config, "api", 199)
            needsyou.announce(self.config, "api", 200)
        self.assertEqual(notify.call_count, 1)

    def test_a_new_prompt_is_a_new_call(self):
        self.told(["f1"])
        self.listed(at=T0 + MIN)
        first = needsyou.of(self.config, "api", 199)
        self.listed(at=T0 + 9 * MIN)
        self.assertNotEqual(needsyou.of(self.config, "api", 199)[0]["key"], first[0]["key"])

    def test_only_the_session_told_and_only_while_it_holds_an_open_item(self):
        self.told(["f1", "f2"])
        self.listed("API-7")                               # another session waits: not the one told
        self.listed(status="idle")
        self.assertIsNone(promptwait.waiting(self.config, "api", 199))
        self.assertEqual(needsyou.of(self.config, "api", 199), [])
        self.listed()
        thread.answer(self.config["state_dir"], "api", 199, ["f1"], thread.ACK, "API-12", "id-API-12", T0 + MIN)
        thread.answer(self.config["state_dir"], "api", 199, ["f2"], thread.NOT_MINE, "API-12", "id-API-12",
                      T0 + MIN, "#199 is API-7's PR")
        shown = self.owners(prompted=promptwait.waiting(self.config, "api", 199))
        self.assertEqual((shown["f1"]["kind"], shown["f2"]["kind"]), ("approval", "not mine"), "taken: still its")
        thread.say(self.config["state_dir"], "api", 199, thread.YOU, thread.REVIEW, ["f1"], "why does it leak?",
                   T0 + 2 * MIN)
        self.assertEqual(needsyou.of(self.config, "api", 199), [], "it asked the review: f1 waits on the review now")
        self.assertNotEqual(self.owners(prompted=promptwait.waiting(self.config, "api", 199))["f1"]["kind"],
                            "approval")
        devtell.change(self.config, "api", 199, {"told": None})
        self.assertIsNone(promptwait.waiting(self.config, "api", 199, found=lambda: self.fail("nobody was told")),
                          "nobody told: the session list is not read")


if __name__ == "__main__":
    unittest.main()
