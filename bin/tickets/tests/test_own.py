"""The row while PR Watch's own session is on a ticket (own.py) and the row's one button (view.py): each state's owner
line (label and words: card.py's) and tone, its hover, Build it on a plan that is ready, the draft PR as a link, Start or Resume on one that could not start or
ended; a ticket that left you stopped before the push; a story's other subtask that waits, only while the story is
held; Start on a To Do ticket nobody is on, none on one someone is on or not in To Do; a row that asks you first in
its group. Pure words, and a temporary state folder for lines(); seconds."""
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
from tickets import finish, own, questions, read, starts, states, view, work  # noqa: E402

NOW = datetime(2026, 10, 9, 12, 41, tzinfo=timezone.utc)
STARTED = {"key": "ABC-8", "repo": "api", "why": "from the parent's PRs", "state": "started"}
PLAN = {"criteria": [{"text": "a", "test": "T.a", "status": "done"}, {"text": "b", "test": None, "status": "planned"},
                     {"text": "c", "test": "T.c", "status": "test written"}], "untested": None}
PR = {"repo": "api", "number": 201, "draft": True}


def said(record, step=None, question=None, plan=None, pr=None, **more):
    return own.line(record, {"step": step, "question": question, "plan": plan or PLAN, **more}, pr)


def kept(state, key, to, **extra):
    """`key` is in step `to` in states.json, as the check keeps it (shadow.py), with `extra` in its entry."""
    states.seen(state, states.STEP, key, to, "check", extra=extra)


def lined(got):
    """The owner line in one piece: its label and its words."""
    return f"{got['label']} {got['text']}"


class Words(unittest.TestCase):

    def test_each_state_in_the_order_the_session_goes(self):
        about = "In api · from the parent's PRs"
        cases = [
            (said(dict(STARTED, state="starting")),
             ("running", "run", "Nothing for you now: PR Watch starts its session in api.", about, None)),
            (said(STARTED, "read"), ("running", "run", "Nothing for you now: it reads the ticket and writes the plan.",
                                     "Planning · reading the ticket · " + about, None)),
            (said(STARTED, "plan"), ("running", "run", "Nothing for you now: it writes the plan.",
                                     "Planning · writing the plan · " + about, None)),
            (said(STARTED, "plan", "Voided only, or Cancelled too?"),
             ("asks", "you", "You: answer its question before it plans the build.", "Voided only, or Cancelled too?",
              None)),
            (said(STARTED, "planned"), ("asks", "you", "You: its plan is ready, 3 criteria. Build it starts the build.",
                                        about, {"label": "Build it", "act": "build", "primary": True})),
            (said(dict(STARTED, build="t", held="waits for approval", tmux="pr-watch+dev-api-ABC-1"), "planned"),
             ("asks", "you", "You: approve Build it in its session.",
              "waits for approval · its window: pr-watch+dev-api-ABC-1", None)),
            (said(dict(STARTED, build="t", moved="Moved to In Progress"), "planned"),
             ("running", "run", "Nothing for you now: it starts the build.",
              "Building · starting · " + about + " · Moved to In Progress", None)),
            (said(STARTED, "build"), ("running", "run", "Nothing for you now: it builds the change, 1 of 3 criteria.",
                                      "Building · the change, 1 of 3 criteria · " + about, None)),
            (said(STARTED, "test"), ("running", "run", "Nothing for you now: it runs the repo's tests.",
                                     "Building · tests, 1 of 3 criteria · " + about, None)),
            (said(STARTED, "pr"), ("running", "run", "Nothing for you now: it opens the PR.",
                                   "Building · opening the PR · " + about, None)),
            (said(dict(STARTED, state="failed", error="Claude Code or tmux is not installed")),
             ("stopped", "you", "You: it could not start (Claude Code or tmux is not installed). Start tries again.",
              "Claude Code or tmux is not installed", {"label": "Start", "act": "start", "primary": False})),
            (said(dict(STARTED, state="ended", error="exited with status 1")),
             ("stopped", "you", "You: its session ended (exited with status 1). Resume goes on from its plan.",
              "exited with status 1", {"label": "Resume", "act": "start", "primary": False})),
        ]
        for got, (kind, tone, line, title, button) in cases:
            self.assertEqual((got["kind"], got["tone"], lined(got), got.get("title"), got.get("button")),
                             (kind, tone, line, title, button), line)
            self.assertNotIn("Its move.", lined(got))

    def test_a_fully_automatic_start_says_so_while_its_session_starts_or_runs(self):
        auto = dict(STARTED, full=True)
        self.assertEqual(said(dict(auto, state="starting"))["text"],
                         "PR Watch starts its session in api \u00b7 fully automatic.")
        self.assertEqual(said(auto, "build")["text"], "it builds the change, 1 of 3 criteria \u00b7 fully automatic.")
        self.assertEqual(said(dict(auto, state="ended", error="exit 1"))["text"],
                         "its session ended (exit 1). Resume goes on from its plan.", "over: no word")
        self.assertEqual(said(dict(STARTED, full=False), "build")["text"], "it builds the change, 1 of 3 criteria.")

    def test_your_answer_held_for_approval_asks_you_and_one_told_goes_back_to_its_step(self):
        got = own.line(dict(STARTED, tmux="pr-watch+dev-api-ABC-8"), {"step": "plan", "asked": "Voided only?",
                                                                      "answer": "Both", "answerHeld": "Approve it there",
                                                                      "plan": PLAN}, None)
        self.assertEqual((got["kind"], got["tone"], lined(got), got["title"]),
                         ("asks", "you", "You: approve your answer in its session.",
                          "Approve it there \u00b7 its window: pr-watch+dev-api-ABC-8"), "first in its group, amber")
        told = own.line(STARTED, {"step": "plan", "asked": "Voided only?", "answer": "Both", "plan": PLAN}, None)
        self.assertEqual((told["kind"], lined(told)), ("running", "Nothing for you now: it has your answer and goes on."))
        at_pr = own.line(STARTED, {"step": "pr", "asked": "Squash it?", "answer": "Yes", "plan": PLAN}, PR)
        self.assertEqual((lined(at_pr), at_pr["href"]),
                         ("Nothing for you now: its draft PR #201 is open: the private review runs on My PRs.",
                          "#my-prs/api/201"),
                         "an answer at its PR keeps the PR's link")

    def test_the_draft_pr_is_a_link_to_its_card_and_says_tests_not_run_here(self):
        got = said(STARTED, "pr", pr=PR)
        self.assertEqual((got["kind"], got["tone"], lined(got), got["href"]),
                         ("pr", "", "Nothing for you now: its draft PR #201 is open: the private review runs on My PRs.",
                          "#my-prs/api/201"))
        ready = said(STARTED, "pr", pr=dict(PR, draft=False), plan=dict(PLAN, untested="no database"))
        self.assertEqual((ready["text"], ready["title"]), ("PR #201 is open.", "Tests not run here: no database"),
                         "marked ready")

    def test_a_pr_opened_ready_says_it_is_on_my_prs_and_before_the_pr_the_row_says_it_opens_it(self):
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11")})
        work.step(state, "ABC-11", "pr", NOW)
        self.assertEqual(own.lines(state, {"ABC-11": {"pr": dict(PR, draft=False, checks="none")}})["ABC-11"]["text"],
                         "PR #201 is open.", "nothing waits for it: no Ready")
        self.assertEqual(own.lines(state, {})["ABC-11"]["text"], "it opens the PR.")

    def test_a_running_session_s_row_points_to_my_prs_and_has_no_button(self):
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-8": STARTED, "ABC-2": dict(STARTED, key="ABC-2", state="ended"),
                                              "ABC-1": dict(STARTED, key="ABC-11")})
        work.step(state, "ABC-8", "planned", NOW)
        work.step(state, "ABC-11", "pr", NOW)
        got = own.lines(state, {"ABC-11": {"pr": dict(PR, draft=False)}})
        self.assertNotIn("button", got["ABC-8"], "Build it is on its My PRs card")
        self.assertEqual(got["ABC-8"]["onPrs"], "#my-prs/ticket/ABC-8")
        self.assertIn("card", got["ABC-8"], "My PRs' card reads it from these rows")
        self.assertEqual(got["ABC-2"]["button"]["label"], "Resume", "an ended session keeps Resume")
        self.assertNotIn("onPrs", got["ABC-2"])
        self.assertEqual((got["ABC-11"]["text"], got["ABC-11"]["onPrs"]),
                         ("PR #201 is open.", "#my-prs/ticket/ABC-1"), "a subtask's row points to its story's group")

    def test_the_drawn_row_of_a_running_session_has_the_link_and_no_button(self):
        """The row the tab draws (view.line()) carries "onPrs" at its top, not inside "now", and keeps its card."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-8": STARTED})
        work.step(state, "ABC-8", "planned", NOW)
        drawn = view.line(row("ABC-8"), None, NOW, own.lines(state, {})["ABC-8"])
        self.assertEqual((drawn["onPrs"], drawn["button"], "onPrs" in drawn["now"]), ("#my-prs/ticket/ABC-8", None, False))
        self.assertIn("steps", drawn["card"], "a click on the row still opens its card")
        self.assertNotIn("onPrs", view.line(row("ABC-9"), None, NOW), "a row with no session of PR Watch's: no link")

    def test_one_criterion_and_no_plan(self):
        self.assertEqual(said(STARTED, "planned", plan={"criteria": PLAN["criteria"][:1]})["text"],
                         "its plan is ready, 1 criterion. Build it starts the build.")
        self.assertEqual(said(STARTED, "build", plan={"criteria": []})["text"], "it builds the change.")

    def test_a_done_row_says_the_delivery_is_done_whatever_jira_says(self):
        for jira in ({"status": "Closed", "category": "done", "subtask": False},
                     {"status": "Ready to Test", "category": "indeterminate", "subtask": False}):
            got = said(STARTED, "done", jira=jira)
            self.assertEqual((got["kind"], lined(got)), ("waits", "Nothing for you now: the delivery is done."))
            self.assertTrue(got["delivered"], "the tab puts it in the Done fold")

    def test_an_ended_session_of_a_finished_delivery_says_done_with_no_resume(self):
        """Bug (2026-10-22): PR Watch ends the session when the PR merges; the row then said "Its session ended"."""
        ended = dict(STARTED, state="ended", error="PR #120 merged")
        got = said(ended, "done", jira={"status": "Ready to Test", "category": "indeterminate", "subtask": False})
        self.assertEqual((got["kind"], got["tone"], lined(got), got.get("button")),
                         ("waits", "", "Nothing for you now: the delivery is done.", None))
        got = said(ended, "finishing")
        self.assertEqual((got["kind"], got.get("button", {}).get("label")), ("stopped", "Resume"))

    def test_a_merged_pr_says_what_waits_and_in_which_session(self):
        self.assertEqual(lined(said(dict(STARTED, name="abc-8-api"), "pr", merged=199)),
                         "Nothing for you now: #199 merged \u00b7 after-merge waits \u00b7 abc-8-api")

    def test_a_ticket_whose_pr_merged_leaves_my_prs_and_one_with_no_pr_ever_stays(self):
        """Bug (2026-10-27): API-4951's #121 merged; its card on My PRs read "No PR yet" until `step done`."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-8": dict(STARTED, name="abc-8-api")})
        work.step(state, "ABC-8", "build", NOW)
        got = own.lines(state, {})["ABC-8"]
        self.assertEqual((got["card"].get("over"), got["onPrs"]), (None, "#my-prs/ticket/ABC-8"), "no PR ever")
        work.step(state, "ABC-8", "pr", NOW)
        files.write_json(finish.path(state), {"ABC-8": {"merged": {"number": 121}}})
        got = own.lines(state, {})["ABC-8"]
        self.assertEqual((got["card"]["over"], "onPrs" in got, got["text"]),
                         (True, False, "#121 merged \u00b7 after-merge waits \u00b7 abc-8-api"))

    def test_lines_reads_the_merge_and_the_done_step(self):
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-8": STARTED})
        files.write_json(read.path(state), {"rows": [{"key": "ABC-8", "status": "Closed", "category": "done",
                                                      "subtask": False}]})
        work.step(state, "ABC-8", "pr", NOW)
        files.write_json(finish.path(state), {"ABC-8": {"merged": {"number": 199}}})
        self.assertEqual(own.lines(state, {})["ABC-8"]["text"], "#199 merged \u00b7 after-merge waits \u00b7 no session")
        work.step(state, "ABC-8", "done", NOW)
        self.assertEqual(own.lines(state, {})["ABC-8"]["text"], "the delivery is done.")

    def test_a_delivered_story_whose_subtask_is_closed_says_its_own_words_not_closed_in_jira(self):
        """Seen on API-4664: the story's row at done read the Jira status of its last subtask (Closed). The row now says
        the delivery is done; its own status in Jira is the row's status line."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-1", subtasks=["ABC-11"])})
        story = {"key": "ABC-1", "status": "Pending", "category": "indeterminate", "subtask": False, "parent": None}
        subtask = {"key": "ABC-11", "status": "Closed", "category": "done", "subtask": True, "parent": {"key": "ABC-1"}}
        files.write_json(read.path(state), {"rows": [story, subtask], "family": []})
        work.step(state, "ABC-1", "pr", NOW)
        work.step(state, "ABC-11", "done", NOW.replace(minute=42))
        got = own.lines(state, {})["ABC-1"]
        self.assertEqual((got["label"], got["text"]), ("Nothing for you now:", "the delivery is done."))
        self.assertNotIn("Closed", lined(got))

    def test_lines_reads_each_start_with_its_steps_and_your_pr(self):
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11"), "ABC-9": {"state": "failed"}})
        work.step(state, "ABC-11", "pr", NOW)
        got = own.lines(state, {"ABC-11": {"pr": PR}})
        self.assertEqual(list(got), ["ABC-11"], "keyed by the ticket it works on, not its story; one with no key: none")
        self.assertEqual(lined(got["ABC-11"]),
                         "Nothing for you now: its draft PR #201 is open: the private review runs on My PRs.")

    def test_a_blocking_question_for_others_waits_for_a_decision_in_amber(self):
        """Questions for others (questions.py): one that blocks the ticket makes its row wait for its decider; one that
        blocks nothing leaves the row on its step."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11")})
        work.step(state, "ABC-11", "build", NOW)
        parts = {"title": "Refund the price, or keep the fee?", "why": "Two rules differ.", "case": "Booking 4471.",
                 "rules": [{"name": "ADR-012", "link": "https://example.org/a", "says": "A cancel refunds."}],
                 "today": "It refunds.", "choices": ["Refund.", "Keep."], "pick": "a", "pickWhy": "it is simpler.",
                 "checked": "The notes."}
        questions.ask(state, "ABC-11", "architect", "", parts, NOW)
        self.assertEqual(own.lines(state, {})["ABC-11"]["text"], "it builds the change.", "one that blocks nothing")
        questions.ask(state, "ABC-11", "architect", "AC 3", parts, NOW)
        got = own.lines(state, {})["ABC-11"]
        self.assertEqual((got["kind"], got["tone"], lined(got), got["title"]),
                         ("asks", "you", "You: ask the architect: copy the question from Questions for others, at the "
                          "top of My tickets.", "Refund the price, or keep the fee?"))
        work.step(state, "ABC-11", "planned", NOW)
        self.assertEqual(own.lines(state, {})["ABC-11"]["text"], "its plan is ready, 0 criteria. Build it starts the build.",
                         "your own step first: Build it builds what the question does not block")

    def test_a_prompt_in_its_window_asks_you_to_approve_it_there_and_its_card_has_open_terminal(self):
        """Bug (2026-10-13): PR Watch's session on a ticket runs in auto mode, which still falls back to a prompt
        after 3 blocks in a row or 20 in all, and starts as Manual where it is off. While Claude Code's list shows it
        waiting (prompted()), its row says so, amber; asked only of a session that runs."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {
            "ABC-1": dict(STARTED, key="ABC-11", session="s1", tmux="pr-watch+dev-api-ABC-1"),
            "ABC-2": dict(STARTED, key="ABC-21", session="s2", state="ended")})
        work.step(state, "ABC-11", "build", NOW)
        asked = []
        got = own.lines(state, {}, lambda record: asked.append(record["session"]) or True)
        shown, card = got["ABC-11"], got["ABC-11"]["card"]
        self.assertEqual((shown["kind"], shown["tone"], lined(shown), shown["title"]),
                         ("asks", "you", "You: approve what waits in its session.", own.PROMPT + "pr-watch+dev-api-ABC-1"))
        self.assertEqual((card["say"], card["owner"], card["tone"], card["term"]),
                         ("approve what waits in its session.", "You:", "you", True),
                         "its card has Open terminal")
        self.assertEqual(asked, ["s1"], "not the ended one")
        self.assertEqual(own.lines(state, {}, lambda record: False)["ABC-11"]["text"], "it builds the change.",
                         "the prompt answered: its step again")
        self.assertEqual(own.lines(state, {})["ABC-11"]["text"], "it builds the change.", "none asked: no prompt")

    def test_a_prompt_wins_over_its_step_its_plan_and_its_pr_and_a_message_held_keeps_its_own_words(self):
        prompted = dict(STARTED, prompt=True, tmux="pr-watch+dev-api-ABC-8")
        self.assertEqual(said(prompted, "planned")["text"], "approve what waits in its session.",
                         "no Build it while it waits")
        self.assertEqual(said(prompted, "pr", pr=PR)["text"], "approve what waits in its session.")
        self.assertEqual(said(prompted, "test")["text"], "approve what waits in its session.")
        held = own.line(prompted, {"step": "plan", "asked": "Voided only?", "answer": "Both", "answerHeld": "x",
                                   "plan": PLAN}, None)
        self.assertEqual(held["text"], "approve your answer in its session.", "Claude Code holds your answer")
        self.assertEqual(said(dict(prompted, build="t", held="x"), "planned")["text"],
                         "approve Build it in its session.")

    def test_a_ticket_that_left_you_says_why_it_stopped_before_the_push(self):
        got = own.line(STARTED, {"step": "test", "stopped": "reassigned to Ana", "plan": PLAN}, None)
        self.assertEqual((got["kind"], got["tone"], lined(got), got["title"], "button" in got),
                         ("stopped", "you", "You: it stopped before the push (reassigned to Ana). Its branch, worktree "
                          "and plan stay.", "Its branch, worktree and plan stay", False))
        self.assertEqual(own.line(dict(STARTED, state="ended"), {"stopped": "moved to Done"}, None)["text"],
                         "its session ended (it stopped). Resume goes on from its plan.",
                         "an ended one has Resume, which checks again before the push")

    def test_the_story_s_other_subtasks_wait_dim_only_while_its_ticket_holds_the_story(self):
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11", waiting=["ABC-12", "ABC-13"])})
        work.step(state, "ABC-11", "build", NOW)
        got = own.lines(state, {})
        self.assertEqual(sorted(got), ["ABC-11", "ABC-12", "ABC-13"])
        self.assertEqual((got["ABC-12"]["kind"], got["ABC-12"]["tone"], lined(got["ABC-12"]), "button" in got["ABC-12"]),
                         ("waits", "", "Nothing for you now: it waits for ABC-11's PR.", False), "dim: no tone, no button")
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-11", state="ended", waiting=["ABC-12"])})
        self.assertEqual(list(own.lines(state, {})), ["ABC-11"], "ended before its PR: the others have Start again")
        work.step(state, "ABC-11", "pr", NOW)
        self.assertIn("ABC-12", own.lines(state, {}), "ended with its draft PR open: they still wait for it")
        work.stop(state, "ABC-11", "out of Sprint 42", NOW)
        self.assertEqual(list(own.lines(state, {})), ["ABC-11"], "stopped: it holds nothing")

    def test_a_story_at_its_pr_step_says_where_its_prs_stand(self):
        """Bug (2026-10-20): API-4664's row said "Building · opening the PR" with #107 and #108 merged and #109 to #111
        open."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        subtasks = [f"ABC-{n}" for n in range(11, 16)]
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-1", subtasks=subtasks)})
        work.step(state, "ABC-1", "pr", NOW)
        for at, key in enumerate(subtasks[:2]):
            kept(state, key, "done", pr=107 + at)
        found = {key: {"pr": dict(PR, number=109 + at)} for at, key in enumerate(subtasks[2:])}
        got = own.lines(state, found, wait=lambda pr: f"#{pr['number']} waits for a review")["ABC-1"]
        self.assertEqual((got["kind"], got["label"], got["text"]),
                         ("pr", "Nothing for you now:", "PRs open \u00b7 2 of 5 merged \u00b7 #109 waits for a review"))
        self.assertEqual(own.lines(state, found)["ABC-1"]["text"], "PRs open \u00b7 2 of 5 merged", "no reader: no wait")
        files.write_json(states.path(state), {})
        self.assertEqual(own.lines(state, {})["ABC-1"]["text"], "it opens the PR.", "no PR yet")

    def test_a_delivered_story_row_says_its_prs_merged(self):
        """Bug (2026-10-22): a story whose #109 to #111 merged kept a card on My PRs with "No PR yet"."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        subtasks = ["ABC-11", "ABC-12", "ABC-13"]
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-1", subtasks=subtasks, state="ended",
                                                            delivered=True, error="its PRs #1, #2, #3 merged")})
        kept(state, "ABC-1", "done", delivered={"merged": [1, 2, 3], "closed": []})
        got = own.lines(state, {})["ABC-1"]
        self.assertEqual((got["kind"], lined(got), got["title"], got.get("button")),
                         ("waits", "Nothing for you now: the delivery is done.", "3 PRs merged", None))
        files.write_json(states.path(state), {})
        kept(state, "ABC-1", "done", delivered={"merged": [1], "closed": []})
        self.assertEqual(own.lines(state, {})["ABC-1"]["title"], "1 PR merged")

    def test_a_done_story_reads_its_count_and_steps_from_states(self):
        """Bug (2026-10-23): API-4664's card said "No PR yet" and read the newest subtask's step, with its 6 PRs merged."""
        state = tempfile.mkdtemp(prefix="pr-watch-own-")
        self.addCleanup(shutil.rmtree, state, True)
        subtasks = [f"ABC-{n}" for n in range(11, 17)]
        files.write_json(starts.path(state), {"ABC-1": dict(STARTED, key="ABC-1", subtasks=subtasks, state="ended",
                                                            delivered=True, error="its PRs #1 to #6 merged")})
        work.step(state, "ABC-1", "pr", NOW)
        work.step(state, "ABC-16", "plan", NOW.replace(hour=14))          # the newest step in session.json
        kept(state, "ABC-1", "done", delivered={"merged": [1, 2, 3, 4, 5, 6], "closed": []})
        got = own.lines(state, {})["ABC-1"]
        self.assertEqual((lined(got), got["title"]), ("Nothing for you now: the delivery is done.", "6 PRs merged"))
        self.assertEqual(got["card"]["merged"], 6)
        self.assertEqual({one["state"] for one in got["card"]["steps"]}, {"done"}, got["card"]["steps"])


def row(key, category="new", status="To Do"):
    return {"key": key, "title": key, "url": "u", "status": status, "category": category, "type": "Story",
            "subtask": False, "priority": "", "parent": None, "points": None, "sprint": None}


class TheRowsButton(unittest.TestCase):

    def test_start_on_a_to_do_ticket_nobody_is_on_and_the_sessions_button_otherwise(self):
        rows = [row("ABC-1"), row("ABC-2"), row("ABC-3", "indeterminate", "In Progress"), row("ABC-4")]
        mine = {"ABC-4": said(STARTED, "planned")}
        got = view.view({"rows": rows}, True, {"ABC-2": {"claim": {"by": "a terminal", "at": "2026-10-09T11:52:00Z"}}},
                        NOW, mine)
        lines = {one["key"]: one for one in got["groups"][0]["rows"]}
        self.assertEqual(lines["ABC-1"]["button"], {"label": "Start", "act": "start", "primary": False})
        self.assertIsNone(lines["ABC-2"]["button"], "you claimed it")
        self.assertIsNone(lines["ABC-3"]["button"], "not in To Do")
        self.assertEqual((lines["ABC-4"]["button"]["label"], lines["ABC-4"]["now"]["text"], "button" in lines["ABC-4"]["now"]),
                         ("Build it", "its plan is ready, 3 criteria. Build it starts the build.", False),
                         "the session's button is the row's")
        self.assertEqual([one["key"] for one in got["groups"][0]["rows"]], ["ABC-4", "ABC-1", "ABC-2", "ABC-3"],
                         "it asks you: first")
        self.assertEqual(view.view({"rows": rows}, False, {}, NOW, mine)["groups"], [], "no login: no rows")

    def test_a_story_whose_session_works_a_subtask_says_so_on_its_row_and_a_move_asked_ranks_first(self):
        """Review (2026-10-22): with no subtask rows, a story whose session is on one subtask read "No session on it"."""
        story = row("ABC-1")
        sub = dict(row("ABC-11"), subtask=True, parent={"key": "ABC-1", "title": "The story"})
        quiet = row("ABC-2")
        mine = {"ABC-11": said(dict(STARTED, key="ABC-11"), "plan", "Voided only?")}
        got = view.view({"rows": [quiet, story, sub]}, True, {}, NOW, mine)["groups"][0]["rows"]
        head = got[0]
        self.assertEqual((head["key"], head["now"]["label"], head["now"]["text"], head["now"]["title"].split(" \u00b7 ")[0]),
                         ("ABC-1", "You:", "answer its question before it plans the build.", "ABC-11"))
        self.assertEqual([one["key"] for one in got], ["ABC-1", "ABC-2"], "it asks you: first")
        asked = view.view({"rows": [quiet, row("ABC-3")]}, True, {}, NOW, {}, jira={"ABC-3": {"text": "x", "ask": {"point": "pr"},
                                                                                              "failed": False}})["groups"][0]["rows"]
        self.assertEqual([one["key"] for one in asked], ["ABC-3", "ABC-2"], "a move asked of you ranks with the rows that ask")


if __name__ == "__main__":
    unittest.main()
