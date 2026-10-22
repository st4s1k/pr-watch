"""Step 2 of the ticket state machine at the door (door.py, states.decide()): the session's step words, asks and
take-backs go through STEP's table, one with no row is refused with one line and keeps nothing; the other moves stay
log-only. A temporary state folder; seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, statemachine  # noqa: E402
import ticketctl  # noqa: E402
from tickets import api, door, finish, states, work  # noqa: E402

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
        code, line = ticketctl.run(self.state, ["step", KEY, "plan"], T0)
        self.assertEqual((code, line), (2, "ABC-11 is in build: plan is not a step from there"))
        self.assertEqual(work.record(self.state, KEY)["step"], "build")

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

    def test_done_is_refused_before_the_merge_and_kept_after_it(self):
        self.steps("read", "plan", "planned", "build", "test", "pr")
        with self.assertRaises(states.Refused) as refused:
            api.step(self.state, KEY, "done", T0)
        self.assertEqual(str(refused.exception), "ABC-11 is in pr: done is not a step from there")
        files.write_json(finish.path(self.state), {KEY: {"story": KEY, "merged": {"number": 1}}})
        api.step(self.state, KEY, "done", T0)
        self.assertEqual((self.kept()["state"], work.record(self.state, KEY)["step"]), ("done", "done"))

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


if __name__ == "__main__":
    unittest.main()
