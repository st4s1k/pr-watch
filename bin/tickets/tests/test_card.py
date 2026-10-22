"""A ticket's card (card.py), the words a click on its row opens: the state sentence and whose move it is for each
state; each question with your answer box, or your answer once sent; Claude Code's dialog in its window; the steps done,
current (amber yours, blue its) and to come; the repo and why, the plan's first; the criteria with their status; Open
terminal and Stop only while its session runs; and the row's card from own.lines() through view.line(). Pure words, and
a temporary state folder for lines(); seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from tickets import card, own, situation, starts, view, work  # noqa: E402

NOW = datetime(2026, 10, 9, 12, 41, tzinfo=timezone.utc)
STARTED = {"key": "ABC-8", "repo": "api", "why": "from the parent's PRs", "state": "started", "tmux": "w"}
PLAN = {"repo": None, "why": None, "needs": None, "untested": None,
        "criteria": [{"text": "A cancelled order is refunded its gifts", "test": "T.a", "status": "done"},
                     {"text": "A cancelled order closes its orders", "test": None, "status": "planned"},
                     {"text": "Gifts are never settled twice", "test": "T.c", "status": "test written"}]}
PR = {"repo": "api", "number": 201, "draft": True}
DIALOG = {"id": "toolu_1", "n": 0, "of": 1, "text": "Which base?", "header": "Base", "choices": ["main", "dev"],
          "multi": False}


def of(record=STARTED, pr=None, plan=PLAN, **said):
    return card.card(record, dict(said, plan=plan), pr)


def steps(got):
    return [(one["name"], one["state"]) for one in got["steps"]]


class Sentence(unittest.TestCase):

    def test_each_state_says_where_it_is_and_whose_move_it_is(self):
        cases = [
            (of(dict(STARTED, state="starting")), "PR Watch starts its session in api.", "Its move.", "run"),
            (of(step="read"), "It reads the ticket and writes the plan.", "Its move.", "run"),
            (of(step="plan"), "It writes the plan.", "Its move.", "run"),
            (of(step="plan", question="Voided only?"), "It asks you one question before it plans the build.",
             "Yours to answer.", "you"),
            (of(step="build", question="Which table?"), "It asks you one question while it builds.", "Yours to answer.",
             "you"),
            (of(step="plan", asked="Voided only?", answer="Both"), "It has your answer and goes on.", "Its move.", "run"),
            (of(step="plan", asked="Voided only?", answer="Both", answerHeld="held"),
             "Your answer waits for your approval in its session.", "Yours to approve.", "you"),
            (of(step="planned"), "Its plan is ready: 3 criteria. Build it starts the build.", "Yours to decide.", "you"),
            (of(dict(STARTED, held="notice"), step="planned"), "Build it waits for your approval in its session.",
             "Yours to approve.", "you"),
            (of(dict(STARTED, build="at"), step="planned"), "It starts the build.", "Its move.", "run"),
            (of(step="build"), "It builds the change, 1 of 3 criteria.", "Its move.", "run"),
            (of(step="test"), "It runs the repo's tests.", "Its move.", "run"),
            (of(step="pr"), "It opens the PR.", "Its move.", "run"),
            (of(step="pr", pr=PR), "Its draft PR #201 is open: the private review runs on My PRs.", "Its move.", "run"),
            (of(step="pr", pr=dict(PR, draft=False)), "PR #201 is open, on My PRs.", "Its move.", "run"),
            (of(step="pr", pr=PR, asked="Squash it?", answer="Yes"),
             "Its draft PR #201 is open: the private review runs on My PRs.", "Its move.", "run"),
            (of(step="pr", merged=199), "PR #199 merged: its session finishes the delivery in Jira.", "Its move.", "run"),
            (of(step="done"), "The delivery is done.", "", ""),
            (of(step="test", stopped="reassigned to Ana"),
             "It stopped before the push: reassigned to Ana. Its branch, worktree and plan stay.", "Yours to decide.", "you"),
            (of(dict(STARTED, state="failed", error="tmux is not installed.")), "It could not start: tmux is not installed.",
             "Yours to start again.", "you"),
            (of(dict(STARTED, state="ended", error="exit 1")),
             "Its session ended: exit 1. Its branch, worktree and plan stay.", "Yours to resume.", "you"),
            (of(dict(STARTED, state="ended", error="you pressed Stop on My tickets", byYou=True)),
             "You stopped it. Its branch, worktree and plan stay.", "Yours to resume.", "you"),
        ]
        for got, say, owner, tone in cases:
            with self.subTest(say=say):
                self.assertEqual((got["say"], got["owner"], got["tone"]), (say, owner, tone))

    def test_done_is_nobodys_move_and_has_no_word(self):
        """Bug (2026-10-22): a delivered story's card said "The delivery is done. Its move." and "PR Watch works"."""
        got = of(step="done")
        self.assertEqual((got["say"], got["owner"], got["tone"], got["word"]), ("The delivery is done.", "", "", ""))
        self.assertEqual([state for _, state in steps(got)], ["done"] * 5)

    def test_a_delivered_story_s_card_is_done_for_nobody_not_a_session_to_resume(self):
        got = of(dict(STARTED, state="ended", delivered=True, error="its PRs #1, #2 merged"), step="pr",
                 plan=dict(PLAN, criteria=[]), every=list(PLAN["criteria"]))
        self.assertEqual((got["say"], got["owner"], got["tone"], got["word"], got["empty"]),
                         ("The delivery is done.", "", "", "", ""))
        self.assertEqual(len(got["criteria"]), 3, "the story's own Plan")

    def test_the_word_is_said_only_while_its_session_works(self):
        self.assertEqual(of(step="build")["word"], "PR Watch works")
        self.assertEqual(of(step="pr", merged=199)["word"], "PR Watch works", "finishing the delivery")
        self.assertEqual(of(step="pr", pr=PR)["word"], "", "its PR is open: the PR rows say whose move it is")
        self.assertEqual(of(step="plan", question="q")["word"], "Waits for you")

    def test_a_finished_story_never_says_no_criterion_yet(self):
        """Bug (2026-10-22): the newest subtask's plan listed none, so the story's Plan said "no criterion yet"."""
        empty = dict(PLAN, criteria=[])
        every = list(PLAN["criteria"])
        got = of(step="done", plan=empty, every=every)
        self.assertEqual([one["text"] for one in got["criteria"]], [one["text"] for one in every])
        self.assertEqual(got["empty"], "")
        self.assertEqual(of(step="done", plan=empty)["empty"], "", "no plan at all: none said, not a complaint")
        self.assertEqual(of(step="build", plan=empty)["empty"], card.NO_CRITERIA, "a session at work still owes it")

    def test_a_pr_without_draft_in_its_facts_is_not_a_draft(self):
        bare = {"repo": "api", "number": 201}
        self.assertEqual(of(step="pr", pr=bare)["say"], "PR #201 is open, on My PRs.")
        self.assertEqual(own.line(STARTED, {"step": "pr", "plan": PLAN}, bare)["text"], "PR #201 \u00b7 on My PRs")


class OneTable(unittest.TestCase):

    def test_the_row_and_the_card_have_words_for_every_situation(self):
        self.assertEqual(set(card.SAY), set(situation.NAMES))
        self.assertEqual(set(own.WORDS), set(situation.NAMES))

    def test_the_row_and_the_card_agree_on_whose_move_it_is(self):
        said = [{"step": step} for step in (None, "read", "plan", "planned", "build", "test", "pr")] + [
            {"step": "plan", "question": "q"}, {"step": "plan", "answer": "a"}, {"step": "plan", "answer": "a",
                                                                               "answerHeld": "h"},
            {"step": "test", "stopped": "reassigned"}]
        records = [STARTED, dict(STARTED, build="t"), dict(STARTED, build="t", held="h"), dict(STARTED, dialog=DIALOG),
                   *(dict(STARTED, state=state) for state in ("starting", "failed", "ended"))]
        for record in records:
            for one in said:
                for pr in (None, PR):
                    with self.subTest(record=record, said=one, pr=pr):
                        self.assertEqual(of(record, pr, **one)["tone"], own.line(record, dict(one, plan=PLAN), pr)["tone"])


class Parts(unittest.TestCase):

    def test_the_question_with_its_box_then_your_answer_in_its_place(self):
        self.assertEqual(of(step="plan", question="Voided only?")["questions"],
                         [{"key": "ABC-8", "text": "Voided only?", "answer": None}],
                         "None: the page draws the box and Send")
        self.assertEqual(of(step="plan", asked="Voided only?", answer="Both")["questions"],
                         [{"key": "ABC-8", "text": "Voided only?", "answer": "Your answer: Both"}])
        held = of(step="plan", asked="Voided only?", answer="Both", answerHeld="held")["questions"][0]["answer"]
        self.assertEqual(held, "Your answer: Both · approve it in its session", "the card's words while Claude Code holds it")
        self.assertEqual(of(step="plan")["questions"], [])
        for state in ("ended", "starting"):
            self.assertEqual(of(dict(STARTED, state=state), step="plan", question="Voided only?")["questions"], [],
                             f"{state}: no session hears an answer now, so no box")

    def test_claude_codes_dialog_in_its_window_with_its_choices_while_it_runs(self):
        got = of(dict(STARTED, dialog=DIALOG), step="build")
        self.assertEqual((got["say"], got["owner"], got["tone"], got["dialog"]),
                         ("It asks you in its window: pick an answer.", "Yours to answer.", "you", DIALOG))
        self.assertIsNone(of(step="build")["dialog"])
        self.assertIsNone(of(dict(STARTED, state="ended", dialog=DIALOG), step="build")["dialog"], "no window: none")

    def test_the_steps_done_green_the_current_one_amber_when_yours_blue_while_it_runs(self):
        self.assertEqual(steps(of(step="plan", question="Voided only?")),
                         [("Read", "done"), ("Plan", "you"), ("Build", ""), ("Test", ""), ("PR", "")])
        self.assertEqual(steps(of(step="read")), [("Read", "run"), ("Plan", ""), ("Build", ""), ("Test", ""), ("PR", "")])
        self.assertEqual(steps(of(step="planned"))[1:3], [("Plan", "done"), ("Build", "you")], "Build it is yours")
        self.assertEqual(steps(of(step="test"))[2:4], [("Build", "done"), ("Test", "run")])
        self.assertEqual(steps(of(step="pr"))[4], ("PR", "run"))
        self.assertEqual({state for _, state in steps(of(step="pr", pr=PR))}, {"done"}, "its draft PR is open: all done")
        self.assertEqual(steps(of(dict(STARTED, state="ended"), step="build"))[2], ("Build", "you"), "Resume is yours")

    def test_the_card_says_its_word_and_each_step_its_words(self):
        asking = of(step="plan", question="Voided only?")
        self.assertEqual(asking["word"], "Waits for you")
        self.assertEqual([(one["name"], one["words"]) for one in asking["steps"]],
                         [("Read", "done"), ("Plan", "yours"), ("Build", ""), ("Test", ""), ("PR", "")])
        building = of(step="build")
        self.assertEqual(building["word"], "PR Watch works")
        self.assertEqual([(one["name"], one["words"]) for one in building["steps"]],
                         [("Read", "done"), ("Plan", "3 criteria"), ("Build", "working"), ("Test", ""), ("PR", "")])
        none = of(step="build", plan=dict(PLAN, criteria=[]))
        self.assertEqual(none["steps"][1]["words"], "done", "no criteria: Plan says only done")

    def test_the_repo_and_why_the_plans_first_and_what_else_it_needs(self):
        self.assertEqual(of(step="read")["repo"], {"name": "api", "why": "from the parent's PRs", "needs": ""})
        plan = dict(PLAN, repo="web", why="the ticket names the page", needs="a PR in platform: yours")
        self.assertEqual(of(step="plan", plan=plan)["repo"], {"name": "web", "why": "the ticket names the page",
                                                              "needs": "Also needs: a PR in platform: yours"})

    def test_its_prs_part_carries_the_fully_automatic_switch_and_what_it_means(self):
        words = "From the dialog at Start. Off: its PRs wait for you in My PRs."
        self.assertEqual(of()["prs"], {"full": False, "line": words})
        self.assertEqual(of(dict(STARTED, full=True))["prs"], {"full": True, "line": words})

    def test_the_criteria_with_their_status_and_none_said_in_words(self):
        got = of(step="build")
        self.assertEqual(got["criteria"], [{"text": "A cancelled order is refunded its gifts", "status": "done"},
                                           {"text": "A cancelled order closes its orders", "status": ""},
                                           {"text": "Gifts are never settled twice", "status": "test written"}])
        self.assertEqual(got["empty"], "")
        self.assertEqual(of(step="read", plan=dict(PLAN, criteria=[]))["empty"], card.NO_PLAN)
        self.assertEqual(of(step="build", plan=dict(PLAN, criteria=[]))["empty"], card.NO_CRITERIA)
        self.assertEqual(of(step="pr", plan=dict(PLAN, untested="no database here"))["untested"],
                         "Tests not run here: no database here")

    def test_open_terminal_while_it_runs_and_stop_while_it_starts_or_runs(self):
        self.assertEqual([(of(dict(STARTED, state=state))["term"], of(dict(STARTED, state=state))["stop"])
                          for state in ("starting", "started", "ended", "failed")],
                         [(False, True), (True, True), (False, False), (False, False)])


class TheRowsCard(unittest.TestCase):

    def test_a_started_ticket_row_carries_its_live_line(self):
        state = tempfile.mkdtemp(prefix="pr-watch-card-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11", waiting=["ABC-12"])})
        said = {"text": "Implementing \u00b7 idle", "title": ""}
        got = own.lines(state, {}, live=lambda state_dir, record: said)
        self.assertEqual(got["ABC-11"]["live"], said)
        self.assertNotIn("live", got["ABC-12"], "a ticket that waits has no session of its own yet")

    def test_lines_give_each_held_ticket_its_card_and_the_row_carries_it_a_waiting_one_none(self):
        state = tempfile.mkdtemp(prefix="pr-watch-card-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11", waiting=["ABC-12"])})
        work.step(state, "ABC-11", "plan", NOW)
        work.ask(state, "ABC-11", "Voided only?", NOW)
        got = own.lines(state, {})
        self.assertEqual(got["ABC-11"]["card"]["questions"],
                         [{"key": "ABC-11", "text": "Voided only?", "answer": None}])
        self.assertNotIn("card", got["ABC-12"], "a ticket that waits has no session of its own yet")
        row = {"key": "ABC-11", "title": "t", "url": "u", "status": "To Do", "category": "new", "type": "Sub-task",
               "subtask": True, "priority": "", "parent": None, "points": None, "sprint": None}
        line = view.line(row, None, NOW, got["ABC-11"])
        self.assertEqual((line["card"]["owner"], "card" in line["now"]), ("Yours to answer.", False),
                         "the row's card, out of what it says now")
        self.assertIsNone(view.line(row, None, NOW)["card"], "no session of PR Watch's on it: a click opens Jira")


if __name__ == "__main__":
    unittest.main()
