"""Steps 2 and 3 of the ticket state machine at the door (door.py, states.decide()): the session's step words, asks and
take-backs go through STEP's table, one with no row is refused with one line and keeps nothing; the clicks (Start,
Resume, Stop, Build it) are one move by "you" through the table, refused with one line when it has no row; the other
moves stay log-only. A temporary state folder; seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, statemachine  # noqa: E402
from tickets import api, claims, door, finish, pick, shadow, states, starts, work  # noqa: E402
from tickets.tests.startfixtures import REPOS, FakeActs, Setup, row  # noqa: E402

T0 = datetime(2026, 10, 9, 14, 41, tzinfo=timezone.utc)
KEY = "ABC-11"


class Door(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-door-")
        self.addCleanup(shutil.rmtree, self.state, True)

    def log(self):
        try:
            with open(os.path.join(self.state, statemachine.LOG)) as source:
                return source.read().splitlines()
        except OSError:
            return []

    def steps(self, *names):
        for number, name in enumerate(names):
            api.step(self.state, KEY, name, T0 + timedelta(minutes=number))

    def kept(self):
        return files.read_json(states.path(self.state)).get("step", {}).get(KEY, {})

    def test_each_step_word_from_its_allowed_state_moves_and_logs_once(self):
        for number, name in enumerate(("read", "plan", "planned", "build", "test", "pr")):
            before = len(self.log())
            api.step(self.state, KEY, name, T0 + timedelta(minutes=number))
            added = self.log()[before:]
            self.assertEqual(len(added), 1, added)
            self.assertNotIn("refused", added[0])
            self.assertEqual(self.kept()["state"], name)

    def test_a_step_word_from_a_wrong_state_is_refused_with_its_line_and_leaves_the_state(self):
        self.steps("read", "plan", "planned", "build")
        with self.assertRaises(states.Refused) as refused:
            api.step(self.state, KEY, "plan", T0)
        self.assertEqual(str(refused.exception), "ABC-11 is in build: plan is not a step from there")
        self.assertEqual(work.record(self.state, KEY)["step"], "build")
        self.assertEqual(self.kept()["state"], "build")
        said = [line for line in self.log() if "refused" in line]
        self.assertEqual(len(said), 1, said)
        self.assertIn("refused step ABC-11: build → plan by session", said[0])

    def test_a_first_step_that_is_no_first_step_is_refused(self):
        with self.assertRaises(states.Refused) as refused:
            api.step(self.state, KEY, "build", T0)
        self.assertEqual(str(refused.exception), "ABC-11 has no step yet: build is not a first step")
        self.assertEqual((self.kept(), work.record(self.state, KEY).get("step")), ({}, None))

    def test_a_ticket_kept_before_the_table_goes_on_from_its_file(self):
        work.step(self.state, KEY, "test", T0)         # a session of before step 1 left it so: no states.json
        self.assertEqual(self.kept(), {})
        api.step(self.state, KEY, "pr", T0)
        self.assertEqual(self.kept()["state"], "pr")

    def test_done_from_pr_goes_through_finishing_before_the_merge(self):
        """30f76d6b7: a session's done at pr is no longer refused; it moves pr -> finishing -> done."""
        self.done_from_pr(merged=False)

    def test_done_from_pr_goes_through_finishing_after_the_merge(self):
        self.done_from_pr(merged=True)

    def done_from_pr(self, merged):
        self.steps("read", "plan", "planned", "build", "test", "pr")
        if merged:
            files.write_json(finish.path(self.state), {KEY: {"story": KEY, "merged": {"number": 1}}})
        api.step(self.state, KEY, "done", T0)
        self.assertEqual((self.kept()["state"], work.record(self.state, KEY)["step"]), ("done", "done"))
        self.assertEqual([(one["from"], one["to"]) for one in self.kept()["moves"][-2:]],
                         [("pr", "finishing"), ("finishing", "done")])

    def test_ask_in_a_working_step_counts_a_version_and_in_done_is_refused(self):
        self.steps("read", "plan")
        was = self.kept()["version"]
        api.ask(self.state, KEY, "Which repo?", T0)
        self.assertEqual((self.kept()["state"], self.kept()["version"]), ("plan", was + 1))
        self.assertEqual(work.record(self.state, KEY)["question"], "Which repo?")
        self.steps("planned", "build", "test", "pr")
        files.write_json(finish.path(self.state), {KEY: {"story": KEY, "merged": {"number": 1}}})
        self.steps("done")
        with self.assertRaises(states.Refused) as refused:
            api.ask(self.state, KEY, "Anything else?", T0)
        self.assertEqual(str(refused.exception), "ABC-11 is in done: ask is not a word from there")
        self.assertEqual(work.record(self.state, KEY)["question"], "Which repo?", "the first question stays")
        with self.assertRaises(states.Refused) as refused:
            api.ask(self.state, "ABC-12", "Which repo?", T0)
        self.assertEqual(str(refused.exception), "ABC-12 has no step yet: ask is not a word from there")
        self.assertIsNone(work.record(self.state, "ABC-12").get("question"))

    def test_unask_is_never_refused_by_the_table(self):
        self.steps("read")
        api.ask(self.state, KEY, "Which repo?", T0)
        files.write_json(finish.path(self.state), {KEY: {"story": KEY, "merged": {"number": 1}}})
        api.unask(self.state, KEY, "answered elsewhere", T0)
        self.assertIsNone(work.record(self.state, KEY).get("question"))
        self.assertFalse([line for line in self.log() if "refused" in line], self.log())

    def test_an_ask_in_pr_and_its_unask_are_question_lines(self):
        self.steps("read", "plan", "planned", "build", "test", "pr")
        api.ask(self.state, KEY, "Which repo?", T0)
        self.assertTrue(self.log()[-1].endswith(f"question {KEY}: none → asked in pr by session v1"), self.log()[-1])
        api.unask(self.state, KEY, "answered elsewhere", T0)
        self.assertTrue(self.log()[-1].endswith(f"question {KEY}: asked in pr → answered by session v2"), self.log()[-1])
        self.assertEqual(files.read_json(states.path(self.state))["question"][KEY]["state"], "answered")


class Clicks(Setup):

    def started(self, kit, step="planned", **more):
        files.write_json(starts.path(self.state), {"ABC-8": dict({
            "key": "ABC-8", "repo": "api", "why": pick.ONLY, "state": "started", "at": "2026-10-06T09:00:00Z", "session": "s1", "name": "ABC-8 · "
            "Implementing", "tmux": "pr-watch+dev-api-ABC-8", "where": "/w"}, **more)})
        work.step(self.state, "ABC-8", step, kit.clock())
        shadow.follow(kit, self.state)

    def press(self, kit, path, **asked):
        return api.routes(kit, lambda config: {}, self.acts)["POST", path]({"key": "ABC-8", **asked}, self.state)

    def log(self):
        try:
            with open(os.path.join(self.state, statemachine.LOG)) as source:
                return source.read().splitlines()
        except OSError:
            return []

    def kept(self, table, key="ABC-8"):
        return files.read_json(states.path(self.state)).get(table, {}).get(key, {})

    def bytes(self):
        return [Path(path).read_bytes() for path in (starts.path(self.state), states.path(self.state))]

    def test_a_start_on_a_running_session_is_refused_with_its_line_and_starts_nothing(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit)
        before = len(self.log())
        status, got = self.press(kit, api.START)
        self.assertEqual((status, got["message"]), (409, "ABC-8's session runs: Stop it first"))
        self.assertEqual(self.acts.launched, [])
        added = self.log()[before:]
        self.assertEqual(len(added), 1, added)
        self.assertIn("refused session ABC-8: running → starting by you", added[0])

    def test_a_subtasks_start_while_its_parent_runs_moves_its_own_entry(self):
        kit = self.kit([row("ABC-11", parent="ABC-1", subtask=True)], repos=REPOS[:1])
        states.seen(self.state, states.SESSION, "ABC-1", "running", statemachine.CHECK)
        version = self.kept("session", "ABC-1")["version"]
        self.assertEqual(self.start(kit, "ABC-11"), (200, {"ok": True}))
        own = self.kept("session", "ABC-11")
        self.assertEqual((own["state"], own["moves"][-1]["by"]), ("starting", "you"))
        parent = self.kept("session", "ABC-1")
        self.assertEqual((parent["state"], parent["version"]), ("running", version))

    def test_a_resume_on_a_stopped_session_moves_to_starting_and_starts_it(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit, state="failed", error="exit 1")
        self.assertEqual(self.kept("session")["state"], "stopped")
        self.assertEqual(self.press(kit, api.START)[0], 200)
        moved = self.kept("session")
        self.assertEqual((moved["state"], moved["moves"][-1]["by"]), ("starting", "you"))
        self.assertEqual(len(self.acts.launched), 1)

    def test_build_it_in_plan_ready_moves_to_building_and_in_building_is_refused(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit)
        self.assertEqual(self.press(kit, api.BUILD)[0], 200)
        moved = self.kept("step")
        self.assertEqual((moved["state"], moved["moves"][-1]["by"]), ("build", "you"))
        self.assertEqual(len(self.acts.messages), 1)
        status, got = self.press(kit, api.BUILD)
        self.assertEqual((status, got["message"]), (409, "ABC-8 is in build: Build it is not a step from there"))
        self.assertEqual(len(self.acts.messages), 1, "told once")

    def test_build_it_its_session_did_not_get_goes_back_to_plan_ready(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.acts = FakeActs(told=("failed", "x"))
        self.started(kit)
        self.assertEqual(self.press(kit, api.BUILD)[0], 409)
        self.assertEqual(self.kept("step")["state"], "planned")

    def test_an_answer_with_an_old_version_is_refused_and_moves_nothing(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit)
        before = self.bytes()
        status, got = self.press(kit, api.ANSWER, text="yes", version="9.9")
        self.assertEqual((status, got["message"]), (409, door.STALE))
        self.assertEqual((self.bytes(), self.acts.messages), (before, []))

    def test_a_click_with_an_old_version_is_refused_in_the_same_call_with_one_log_line(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit, state="ended", error="exit 1")
        before = len(self.log())
        status, got = self.press(kit, api.START, version="9.9")
        self.assertEqual((status, got["message"]), (409, door.STALE))
        added = self.log()[before:]
        self.assertEqual(len(added), 1, added)
        self.assertIn("refused click Start on ABC-8", added[0])
        self.assertEqual(self.acts.launched, [])

    def test_a_double_start_starts_one_session(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.assertEqual(self.press(kit, api.START)[0], 200)
        status, got = self.press(kit, api.START)
        self.assertEqual((status, got["message"]), (409, "ABC-8's session runs: Stop it first"))
        self.assertEqual(len(self.acts.launched), 1)

    def test_a_refused_click_writes_nothing(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit)
        before = self.bytes()
        self.assertEqual(self.press(kit, api.START)[0], 409)
        self.assertEqual(self.bytes(), before)
        self.assertEqual(self.press(kit, api.STOP)[0], 200)
        before = self.bytes()
        status, got = self.press(kit, api.STOP)
        self.assertEqual((status, got["message"]), (409, "ABC-8's session has ended: there is nothing to stop"))
        self.assertEqual(self.bytes(), before)

    def test_a_start_refused_after_the_door_takes_its_move_back(self):
        kit = self.kit([row("ABC-8", "In Progress", "indeterminate")], repos=REPOS[:1])
        status, got = self.press(kit, api.START)
        self.assertEqual((status, got["message"]), (409, "ABC-8 is not in To Do: it is In Progress"))
        self.assertNotIn("state", self.kept("session"))
        self.assertEqual(self.acts.launched, [])

    def test_a_start_that_breaks_takes_its_move_back(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.acts.launch = lambda config, story: 1 / 0
        with self.assertRaises(ZeroDivisionError):
            self.press(kit, api.START)
        self.assertNotIn("state", self.kept("session"))

    def test_a_build_it_that_breaks_goes_back_to_plan_ready(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit)
        kit.log = lambda *said: 1 / 0                           # after the session was told
        with self.assertRaises(ZeroDivisionError):
            self.press(kit, api.BUILD)
        self.assertEqual(self.kept("step")["state"], "planned")

    def test_a_resume_the_start_refuses_goes_back_to_ended(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit, state="ended", error="exit 1")
        claims.claim(self.state, "ABC-8", "a terminal", kit.clock())
        status, got = self.press(kit, api.START)
        self.assertEqual((status, got["message"]), (409, "You claimed it"))
        self.assertEqual(self.kept("session")["state"], "ended")


if __name__ == "__main__":
    unittest.main()
