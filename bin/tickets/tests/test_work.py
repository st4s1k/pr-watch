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
from tickets import api, finish, plan, starts, work  # noqa: E402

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

    def test_done_is_a_step(self):
        """The session ends the delivery after the merge with `step <KEY> done` (finish.py waits for it)."""
        work.step(self.state, "ABC-7", "pr", T0)      # the file, as a session of before step 2 left it
        files.write_json(finish.path(self.state), {"ABC-7": {"story": "ABC-7", "merged": {"number": 1}}})
        api.step(self.state, "ABC-7", "done", T0 + timedelta(hours=1))
        self.assertEqual(api.work(self.state, "ABC-7")["step"], "done")
        self.assertEqual(work.STEPS[-1], work.DONE)

    def test_a_step_with_a_question_open_keeps_it(self):
        """Bug (2026-10-16): a session cleared its question, answered elsewhere, with `step <KEY> pr`, as a step
        wiped any open question. A step leaves it: it waits for your answer or the session's unask."""
        api.step(self.state, "ABC-7", "plan", T0)
        api.ask(self.state, "ABC-7", "  Which repo:\n api or web? ", T0 + timedelta(minutes=2))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept["question"], kept["askedAt"]),
                         ("plan", "Which repo: api or web?", "2026-10-09T14:43:00Z"), "one line, the step kept")
        for name in ("planned", "build", "test"):
            api.step(self.state, "ABC-7", name, T0 + timedelta(minutes=3))
        api.step(self.state, "ABC-7", "pr", T0 + timedelta(minutes=5))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept["question"], kept["askedAt"]),
                         ("pr", "Which repo: api or web?", "2026-10-09T14:43:00Z"), "the question stays open")

    def test_a_round_is_kept_with_each_recommended_answer_and_unask_takes_it_all_back(self):
        work.step(self.state, "ABC-7", "build", T0)
        api.ask(self.state, "ABC-7", [{"question": "Which repo?", "recommended": "Use api.", "why": "Named."},
                                      {"question": "Voided only?", "recommended": "Yes."}], T0)
        kept = api.work(self.state, "ABC-7")
        self.assertEqual(kept["question"], "1. Which repo? 2. Voided only?")
        self.assertEqual(kept["questions"][0], {"question": "Which repo?", "recommended": "Use api.", "why": "Named."})
        api.unask(self.state, "ABC-7", "answered", T0)
        self.assertNotIn("questions", api.work(self.state, "ABC-7"))

    def test_unask_takes_the_question_back_and_logs_its_why(self):
        work.step(self.state, "ABC-7", "build", T0)   # the file, as a session of before step 2 left it
        api.ask(self.state, "ABC-7", "Post the comment on ABC-9?", T0)
        kept = api.unask(self.state, "ABC-7", "  posted\n by your user ", T0 + timedelta(minutes=1))
        self.assertEqual(kept, {"step": "build", "stepAt": "2026-10-09T14:41:00Z"}, "the question went, the step kept")
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertTrue(log.read().rstrip("\n").endswith(" ABC-7 took back its question: posted by your user"))

    def test_unask_with_no_open_question_says_so_and_logs_nothing(self):
        work.step(self.state, "ABC-7", "build", T0)   # the file, as a session of before step 2 left it
        with self.assertRaisesRegex(ValueError, "ABC-7 has no open question to take back"):
            api.unask(self.state, "ABC-7", "answered elsewhere", T0)
        api.ask(self.state, "ABC-7", "Voided only?", T0)
        with self.assertRaisesRegex(ValueError, "why is one line"):
            api.unask(self.state, "ABC-7", "  ", T0)
        self.assertEqual(api.work(self.state, "ABC-7")["question"], "Voided only?", "kept")
        self.assertFalse(os.path.exists(os.path.join(self.state, "actions.log")))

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
        api.step(self.state, "ABC-7", "plan", T0)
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
        self.assertEqual(api.STEPS, ("read", "plan", "planned", "build", "test", "pr", "done"))
        with self.assertRaises(ValueError) as refused:
            api.step(self.state, "ABC-7", "review", T0)
        self.assertIn("read, plan, planned, build, test, pr", str(refused.exception))

    def test_a_question_is_one_line_of_at_most_500_characters(self):
        api.step(self.state, "ABC-7", "plan", T0)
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
            "also": [], "first": None, "criteria": [{"text": "A pending order is cancelled.", "test": "OrderTest.cancelsAPendingOrder",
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

    def test_also_in_and_merges_first_are_read(self):
        found = plan.read("Repo: api\nAlso in: web: the Cancel button\nAlso in: ops: a setting: max 20\n"
                          "Merges first: web\nMerges first: ops\n")
        self.assertEqual((found["also"], found["first"]), ([{"repo": "web", "change": "the Cancel button"},
                                                            {"repo": "ops", "change": "a setting: max 20"}], "web"))

    def test_also_needs_alone_starts_nothing(self):
        found = plan.read("Repo: api\nAlso needs: a PR in web: a button\nAlso in: nothing named\n")
        self.assertEqual((found["needs"], found["also"], found["first"]), ("a PR in web: a button", [], None))

    def test_the_skills_own_example_reads_whole(self):
        with open(os.path.join(REPO, "skills", "pr-implement", "SKILL.md")) as source:
            example = re.search(r"```markdown\n(.*?)```", source.read(), re.S).group(1)
        found = plan.read(example)
        self.assertTrue(all(found[name] for name in ("repo", "why", "needs", "untested", "notByCi")), found)
        self.assertEqual([(one["status"], bool(one["test"])) for one in found["criteria"]],
                         [("planned", True), ("test written", True), ("done", True)], "the shape the skill gives is the one read")

    def test_a_plan_read_from_the_folder(self):
        state = tempfile.mkdtemp(prefix="pr-watch-ticketwork-")
        self.addCleanup(shutil.rmtree, state, True)
        os.makedirs(os.path.join(state, "tickets", "ABC-7"))
        with open(os.path.join(state, "tickets", "ABC-7", "plan.md"), "w") as out:
            out.write(PLAN)
        self.assertEqual(api.work(state, "ABC-7"), {"plan": plan.read(PLAN)})


if __name__ == "__main__":
    unittest.main()
