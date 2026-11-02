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
            (of(dict(STARTED, state="starting")), "PR Watch starts its session in api.", "Nothing for you now:", "run"),
            (of(step="read"), "it reads the ticket and writes the plan.", "Nothing for you now:", "run"),
            (of(step="plan"), "it writes the plan.", "Nothing for you now:", "run"),
            (of(step="plan", question="Voided only?"), "answer its question before it plans the build.", "You:", "you"),
            (of(step="planned", question="Voided only?"), "answer its question before the build.", "You:", "you"),
            (of(step="build", question="Which table?"), "answer its question while it builds.", "You:", "you"),
            (of(step="plan", asked="Voided only?", answer="Both"), "it has your answer and goes on.",
             "Nothing for you now:", "run"),
            (of(step="plan", asked="Voided only?", answer="Both", answerHeld="held"),
             "approve your answer in its session.", "You:", "you"),
            (of(step="planned"), "its plan is ready, 3 criteria. Build it starts the build.", "You:", "you"),
            (of(dict(STARTED, held="notice"), step="planned"), "approve Build it in its session.", "You:", "you"),
            (of(dict(STARTED, build="at"), step="planned"), "it starts the build.", "Nothing for you now:", "run"),
            (of(dict(STARTED, buildWait={"kind": "waits"}), step="planned"),
             "its plan is ready, 3 criteria; PR Watch builds it.", "Nothing for you now:", "run"),
            (of(dict(STARTED, buildWait={"kind": "asks", "text": "Build by itself has waited 42 min, longer than usual."}),
                step="planned"), "Build by itself has waited 42 min, longer than usual.", "You:", "you"),
            (of(step="build"), "it builds the change, 1 of 3 criteria.", "Nothing for you now:", "run"),
            (of(step="test"), "it runs the repo's tests.", "Nothing for you now:", "run"),
            (of(step="pr"), "it opens the PR.", "Nothing for you now:", "run"),
            (of(step="pr", pr=PR), "its draft PR #201 is open: the private review runs on My PRs.",
             "Nothing for you now:", "run"),
            (of(step="pr", pr=dict(PR, draft=False)), "PR #201 is open.", "Nothing for you now:", "run"),
            (of(step="pr", pr=PR, asked="Squash it?", answer="Yes"),
             "its draft PR #201 is open: the private review runs on My PRs.", "Nothing for you now:", "run"),
            (of(step="pr", merged=199), "#199 merged \u00b7 after-merge waits \u00b7 no session",
             "Nothing for you now:", "run"),
            (of(step="done"), "the delivery is done.", "Nothing for you now:", ""),
            (of(step="test", stopped="reassigned to Ana"),
             "it stopped before the push (reassigned to Ana). Its branch, worktree and plan stay.", "You:", "you"),
            (of(dict(STARTED, state="failed", error="tmux is not installed.")),
             "it could not start (tmux is not installed). Start tries again.", "You:", "you"),
            (of(dict(STARTED, state="ended", error="exit 1")),
             "its session ended (exit 1). Resume goes on from its plan.", "You:", "you"),
            (of(dict(STARTED, state="ended", error="you pressed Stop on My tickets", byYou=True)),
             "you stopped it. Resume goes on from its plan.", "You:", "you"),
        ]
        for got, say, owner, tone in cases:
            with self.subTest(say=say):
                self.assertEqual((got["say"], got["owner"], got["tone"]), (say, owner, tone))

    def test_every_situation_has_one_owner_line_you_or_nothing_for_you_now(self):
        """The owner line, the label and the words joined: one line, never the old "Its move."."""
        seen = set()
        for step in ("read", "plan", "planned", "build", "test", "pr", "done"):
            for extra in ({}, {"question": "Which?"}, {"stopped": "gone"}, {"merged": 199}, {"blocking": [{"role": "x"}]},
                          {"answer": "Both"}, {"answer": "Both", "answerHeld": "held"}):
                for record in (STARTED, dict(STARTED, state="starting"), dict(STARTED, state="failed", error="e"),
                               dict(STARTED, state="ended", error="e"), dict(STARTED, dialog=DIALOG),
                               dict(STARTED, held="n"), dict(STARTED, prompt=True), dict(STARTED, delivered=True)):
                    for pr in (None, PR):
                        base = dict(plan=PLAN, step=step, **extra)
                        told = card.sentence(record, base, pr)
                        seen.add(told["name"])
                        with self.subTest(name=told["name"], step=step):
                            line = f"{told['owner']} {told['say']}"
                            self.assertTrue(line.startswith(("You: ", "Nothing for you now: ")), line)
                            self.assertNotIn("Its move.", line)
                            self.assertLessEqual(len(line), 100, line)
        self.assertEqual(seen, set(situation.NAMES), "every situation was reached")

    def test_done_is_nobodys_move_and_has_no_word(self):
        """Bug (2026-10-22): a delivered story's card said "The delivery is done. Its move." and "PR Watch works"."""
        got = of(step="done")
        self.assertEqual((got["say"], got["owner"], got["tone"], got["word"]), ("the delivery is done.", "Nothing for you now:", "", ""))
        self.assertEqual([state for _, state in steps(got)], ["done"] * 5)

    def test_an_ended_session_of_a_finished_delivery_is_done_not_yours_to_resume(self):
        got = of(dict(STARTED, state="ended", error="PR #120 merged"), step="done")
        self.assertEqual((got["say"], got["owner"]), ("the delivery is done.", "Nothing for you now:"))

    def test_a_delivered_story_s_card_is_done_for_nobody_not_a_session_to_resume(self):
        got = of(dict(STARTED, state="ended", delivered=True, error="its PRs #1, #2 merged"), step="pr",
                 plan=dict(PLAN, criteria=[]), every=list(PLAN["criteria"]))
        self.assertEqual((got["say"], got["owner"], got["tone"], got["word"], got["empty"]),
                         ("the delivery is done.", "Nothing for you now:", "", "", ""))
        self.assertEqual(len(got["criteria"]), 3, "the story's own Plan")

    def test_the_word_is_said_only_when_it_waits_for_you(self):
        """2026-10-23: "PR Watch works" went; "Nothing for you now" already says it."""
        self.assertEqual(of(step="build")["word"], "")
        self.assertEqual(of(step="pr", merged=199)["word"], "", "finishing the delivery")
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
        self.assertEqual(of(step="pr", pr=bare)["say"], "PR #201 is open.")
        self.assertEqual(own.line(STARTED, {"step": "pr", "plan": PLAN}, bare)["text"], "PR #201 is open.")


class OneTable(unittest.TestCase):

    def test_the_row_and_the_card_have_words_for_every_situation(self):
        self.assertEqual(set(card.SAY), set(situation.NAMES))
        self.assertEqual(set(own.WORDS), set(situation.NAMES))

    def test_the_row_says_the_cards_owner_line_and_is_amber_exactly_when_it_is_yours(self):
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
                        told, row = of(record, pr, **one), own.line(record, dict(one, plan=PLAN), pr)
                        self.assertEqual((told["owner"], told["say"].rstrip(".")), (row["label"], row["text"].rstrip(".")))
                        self.assertEqual(told["tone"] == "you", row["tone"] == "you")


class Parts(unittest.TestCase):

    def test_a_round_shows_each_recommended_answer_its_mark_and_whats_left(self):
        asked = [{"question": "Which table?", "recommended": "void_event", "why": "the only one"},
                 {"question": "Keep the old column?", "recommended": "", "why": ""}]
        got = of(step="plan", question="1. Which table? 2. Keep the old column?", questions=asked)["questions"][0]
        self.assertEqual((got["round"], got["left"], got["acceptAll"]), (
            [{"n": 0, "text": "Which table?", "recommended": "void_event", "why": "the only one", "said": ""},
             {"n": 1, "text": "Keep the old column?", "recommended": "", "why": "", "said": ""}], 2, True))
        marked = of(step="plan", question="q", questions=asked, marks=[None, {"text": "Drop it", "accepted": False}])
        got = marked["questions"][0]
        self.assertEqual(([one["said"] for one in got["round"]], got["left"], got["acceptAll"]),
                         (["", "Your answer: Drop it"], 1, True))
        done = of(step="plan", question="q", questions=asked, marks=[{"text": "void_event", "accepted": True},
                                                                   {"text": "Drop it", "accepted": False}])
        self.assertEqual((done["questions"][0]["left"], done["questions"][0]["acceptAll"]), (0, False))
        no_rec = of(step="plan", question="q", questions=asked[1:])["questions"][0]
        self.assertEqual((no_rec["acceptAll"], no_rec["round"][0]["recommended"]), (False, ""), "no Accept to draw")
        sent = of(step="plan", asked="q", answer="1. …", answerHeld="held",
                  round=[{"question": "Which table?", "answer": "void_event", "accepted": True}])["questions"][0]
        self.assertEqual((sent["round"][0]["said"], sent["note"], "acceptAll" in sent),
                         ("Accepted: void_event", "Approve your answers in its session.", False))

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
                         ("pick an answer in its window.", "You:", "you", DIALOG))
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
        self.assertEqual(building["word"], "")
        self.assertEqual([(one["name"], one["words"]) for one in building["steps"]],
                         [("Read", "done"), ("Plan", "3 criteria"), ("Build", "working"), ("Test", ""), ("PR", "")])
        none = of(step="build", plan=dict(PLAN, criteria=[]))
        self.assertEqual(none["steps"][1]["words"], "done", "no criteria: Plan says only done")

    def test_the_repo_and_why_the_plans_first_and_what_else_it_needs(self):
        self.assertEqual(of(step="read")["repo"], {"name": "api", "why": "from the parent's PRs", "needs": ""})
        plan = dict(PLAN, repo="web", why="the ticket names the page", needs="a PR in platform: yours")
        self.assertEqual(of(step="plan", plan=plan)["repo"], {"name": "web", "why": "the ticket names the page",
                                                              "needs": "Also needs: a PR in platform: yours"})

    def test_its_prs_part_carries_the_fully_automatic_switch(self):
        self.assertEqual(of()["prs"], {"full": False})
        self.assertEqual(of(dict(STARTED, full=True))["prs"], {"full": True})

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
        got = own.lines(state, {}, live=lambda state_dir, record, stage: said)
        self.assertEqual(got["ABC-11"]["live"], said)
        self.assertNotIn("live", got["ABC-12"], "a ticket that waits has no session of its own yet")

    def test_a_ticket_with_no_choice_of_its_own_follows_the_switch_in_its_row_and_card(self):
        state = tempfile.mkdtemp(prefix="pr-watch-card-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11"),
                                              "ABC-2": dict(STARTED, key="ABC-21", full=False)})
        on, off = own.lines(state, {}, full=True), own.lines(state, {}, full=False)
        self.assertEqual([on["ABC-11"]["card"]["prs"]["full"], on["ABC-21"]["card"]["prs"]["full"],
                          off["ABC-11"]["card"]["prs"]["full"]], [True, False, False])
        self.assertTrue(on["ABC-11"]["text"].endswith("fully automatic."), on["ABC-11"]["text"])
        self.assertFalse(on["ABC-21"]["text"].endswith("fully automatic."))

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
        self.assertEqual((line["card"]["owner"], "card" in line["now"]), ("You:", False),
                         "the row's card, out of what it says now")
        self.assertIsNone(view.line(row, None, NOW)["card"], "no session of PR Watch's on it: a click opens Jira")

    def test_a_done_row_has_no_session_line_whoever_is_on_it(self):
        row = {"key": "ABC-11", "title": "t", "url": "u", "status": "Done", "category": "done", "type": "Sub-task",
               "subtask": True, "priority": "", "parent": None, "points": None, "sprint": None}
        on = ("session", {"name": "ABC-11 · Fixing #107"}, None)
        self.assertIsNone(view.line(row, on, NOW)["now"])
        self.assertIsNotNone(view.line(dict(row, status="To Do", category="new"), on, NOW)["now"])


if __name__ == "__main__":
    unittest.main()
