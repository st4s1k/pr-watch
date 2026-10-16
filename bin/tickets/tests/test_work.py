"""A ticket PR Watch's own session works on (work.py, through api.py): its folder <state_dir>/tickets/<KEY>/, the step
it starts and the question it asks (session.json), and its plan.md read for the row and the card (plan.py), in the
shape the pr-implement skill writes. A temporary state folder; seconds."""
import os
import re
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from tickets import api, plan, starts, work  # noqa: E402

T0 = datetime(2026, 10, 9, 14, 41, tzinfo=timezone.utc)
PLAN = """# ABC-7 · Cancel an order

Repo: api
Why this repo: the parent's other PRs are there

## Acceptance

- [planned] A pending order is cancelled.
  Test: OrderTest.cancelsAPendingOrder
- [test written] A shipped order is refused.
  Test: OrderIT.refusesAShippedOrder
- [done] The cancel shows in the log.
"""


class Folder(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-ticketwork-")
        self.addCleanup(shutil.rmtree, self.state, True)

    def test_a_step_is_kept_with_its_time_in_the_tickets_folder(self):
        api.step(self.state, "ABC-7", "read", T0)
        self.assertEqual(api.work(self.state, "ABC-7"),
                         {"step": "read", "stepAt": "2026-10-09T14:41:00Z", "plan": plan.read("")})
        self.assertTrue(os.path.isfile(os.path.join(self.state, "tickets", "ABC-7", "session.json")))

    def test_a_question_is_kept_until_the_next_step(self):
        api.step(self.state, "ABC-7", "plan", T0)
        api.ask(self.state, "ABC-7", "  Which repo:\n api or web? ", T0 + timedelta(minutes=2))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept["question"], kept["askedAt"]),
                         ("plan", "Which repo: api or web?", "2026-10-09T14:43:00Z"), "one line, the step kept")
        api.step(self.state, "ABC-7", "planned", T0 + timedelta(minutes=5))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual(kept["step"], "planned")
        self.assertNotIn("question", kept, "it moved on: the question went")
        self.assertNotIn("askedAt", kept)

    def test_a_step_after_a_restart_keeps_the_question_asked_before_it(self):
        """Bug (2026-10-16): a question asked on a story at 17:42 (lock timeout, A or B) went when the session started
        again called `step <KEY> pr`: that run never heard it, and it still waited for the maintainer."""
        api.step(self.state, "ABC-7", "build", T0)
        api.ask(self.state, "ABC-7", "Lock timeout: A or B?", T0 + timedelta(minutes=1))
        files.write_json(starts.path(self.state), {"ABC-7": {"key": "ABC-7", "state": "started",
                                                             "at": "2026-10-09T18:00:00Z"}})   # started again
        api.step(self.state, "ABC-7", "pr", T0 + timedelta(hours=4))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept["question"], kept["askedAt"]),
                         ("pr", "Lock timeout: A or B?", "2026-10-09T14:42:00Z"), "the question stays, with its box")
        files.write_json(starts.path(self.state), {"ABC-7": {"key": "ABC-7", "state": "starting",
                                                             "at": "2026-10-09T19:00:00Z"}})   # Start pressed again
        api.step(self.state, "ABC-7", "read", T0 + timedelta(hours=4, minutes=30))
        self.assertEqual(api.work(self.state, "ABC-7")["question"], "Lock timeout: A or B?", "while it starts too")
        api.ask(self.state, "ABC-7", "And the retry?", T0 + timedelta(hours=5))
        api.step(self.state, "ABC-7", "pr", T0 + timedelta(hours=6))
        self.assertNotIn("question", api.work(self.state, "ABC-7"), "one this run asked goes at its next step")

    def test_your_answer_takes_the_questions_place_until_its_next_step_or_question(self):
        api.step(self.state, "ABC-7", "plan", T0)
        api.ask(self.state, "ABC-7", "Voided only?", T0)
        self.assertTrue(work.answered(self.state, "ABC-7", "Voided only?", "Both", T0 + timedelta(minutes=1)))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept.get("question"), kept["asked"], kept["answer"], kept["answeredAt"], kept.get("answerHeld")),
                         (None, "Voided only?", "Both", "2026-10-09T14:42:00Z", None), "the row stops asking you")
        api.ask(self.state, "ABC-7", "And Suspended?", T0 + timedelta(minutes=2))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept["question"], "answer" in kept, "asked" in kept), ("And Suspended?", False, False),
                         "a new question: the old answer went")
        work.answered(self.state, "ABC-7", "And Suspended?", "No", T0, held="it waits for your approval")
        self.assertEqual(api.work(self.state, "ABC-7")["answerHeld"], "it waits for your approval")
        api.step(self.state, "ABC-7", "planned", T0 + timedelta(minutes=3))
        self.assertFalse({"asked", "answer", "answeredAt", "answerHeld"} & set(api.work(self.state, "ABC-7")),
                         "its next step: the answer went")

    def test_an_answer_to_a_question_it_no_longer_asks_keeps_nothing(self):
        api.ask(self.state, "ABC-7", "Voided only?", T0)
        api.ask(self.state, "ABC-7", "And Suspended?", T0)   # it moved on while your answer went
        self.assertFalse(work.answered(self.state, "ABC-7", "Voided only?", "Both", T0))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept["question"], "answer" in kept), ("And Suspended?", False))

    def test_a_key_that_is_no_jira_key_names_no_folder(self):
        for key in ("", "abc-7", "ABC", "ABC-0", "../ABC-7", "ABC-7/..", "ABC-7 ", "7-ABC"):
            with self.assertRaises(ValueError, msg=repr(key)):
                api.step(self.state, key, "read", T0)
        self.assertEqual(os.listdir(self.state), [], "nothing written")
        for key in ("../ABC-7", "read.json"):
            with self.assertRaises(ValueError, msg=repr(key)):
                api.work(self.state, key)

    def test_only_its_steps_in_their_words(self):
        self.assertEqual(api.STEPS, ("read", "plan", "planned", "build", "test", "pr"))
        with self.assertRaises(ValueError) as refused:
            api.step(self.state, "ABC-7", "review", T0)
        self.assertIn("read, plan, planned, build, test, pr", str(refused.exception))

    def test_a_question_is_one_line_of_at_most_500_characters(self):
        for question in ("", "  \n ", "x" * 500 + "x"):
            with self.assertRaises(ValueError):
                api.ask(self.state, "ABC-7", question, T0)
        api.ask(self.state, "ABC-7", "x" * 500, T0)

    def test_no_record_before_the_first_word(self):
        self.assertEqual(api.work(self.state, "ABC-7"), {"plan": plan.read("")})


class Plan(unittest.TestCase):

    def test_its_lines_and_each_criterion_with_its_test_and_status(self):
        self.assertEqual(plan.read(PLAN), {
            "repo": "api", "why": "the parent's other PRs are there", "needs": None, "untested": None, "notByCi": None,
            "criteria": [{"text": "A pending order is cancelled.", "test": "OrderTest.cancelsAPendingOrder",
                          "status": "planned"},
                         {"text": "A shipped order is refused.", "test": "OrderIT.refusesAShippedOrder",
                          "status": "test written"},
                         {"text": "The cancel shows in the log.", "test": None, "status": "done"}]})

    def test_a_status_not_its_own_is_no_criterion(self):
        self.assertEqual(plan.read("- [started] A pending order is cancelled.\n  Test: OrderTest.x\n")["criteria"], [])

    def test_a_test_line_belongs_only_to_the_criterion_right_above_it(self):
        found = plan.read("- [done] A pending order is cancelled.\n- [started] B\n  Test: OrderTest.b\n"
                          "- [planned] C\n\n  Test: OrderTest.c\n")
        self.assertEqual([(one["text"], one["test"]) for one in found["criteria"]],
                         [("A pending order is cancelled.", None), ("C", None)], "none under an item not read")

    def test_the_first_of_a_line_counts(self):
        found = plan.read("Repo: api\nRepo: web\nTests not run here: no database\nAlso needs: a PR in web: a button\n"
                          "Not run by CI: OrderIT, it needs Docker\nNot run by CI: another\n")
        self.assertEqual((found["repo"], found["untested"], found["needs"], found["notByCi"]),
                         ("api", "no database", "a PR in web: a button", "OrderIT, it needs Docker"))

    def test_the_skills_own_example_reads_whole(self):
        with open(os.path.join(REPO, "skills", "pr-implement", "SKILL.md")) as source:
            example = re.search(r"```markdown\n(.*?)```", source.read(), re.S).group(1)
        found = plan.read(example)
        self.assertTrue(all(found[name] for name in ("repo", "why", "needs", "untested", "notByCi")), found)
        self.assertEqual([(one["status"], bool(one["test"])) for one in found["criteria"]],
                         [("planned", True), ("test written", True)], "the shape the skill gives is the one read")

    def test_a_plan_read_from_the_folder(self):
        state = tempfile.mkdtemp(prefix="pr-watch-ticketwork-")
        self.addCleanup(shutil.rmtree, state, True)
        os.makedirs(os.path.join(state, "tickets", "ABC-7"))
        with open(os.path.join(state, "tickets", "ABC-7", "plan.md"), "w") as out:
            out.write(PLAN)
        self.assertEqual(api.work(state, "ABC-7"), {"plan": plan.read(PLAN)})


if __name__ == "__main__":
    unittest.main()
