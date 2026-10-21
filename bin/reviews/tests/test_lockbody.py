"""The lock's body (bin/reviews/lockbody.py) and the loop's file beside a pass's status (bin/reviews/stepsfile.py), as
review-status.py pushes and keeps them: the running body with its steps and rows, the finished one folded to one line,
within GitHub's size limit, the step starts kept only for this session's log, and what the card reads. Plain
functions, a temporary folder, a session log written here. Seconds. The loop itself, run: tests/test_decisions.py."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from reviews import actions, api, lockbody, stepsfile  # noqa: E402
from reviews.steps import REVIEW_STEPS  # noqa: E402

BOOK, BOOK_WHY = actions.BOOK, actions.BOOK_WHY
NO_TICKET = {2: {"short": "no ticket", "why": "no ticket named in the branch, title or description"}}


class Case(unittest.TestCase):
    def setUp(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-lockbody-")
        self.addCleanup(shutil.rmtree, folder, True)
        self.folder = folder
        self.status = os.path.join(folder, "status")
        self.transcript = os.path.join(folder, "s1.jsonl")


class Body(Case):

    def test_the_running_lock_has_its_line_its_stepper_and_the_questions(self):
        plan = {"questions": [{"q": "Does it lock?", "source": "AC 1", "ok": True, "answer": "Yes."}]}
        body = api.running_body(3, "reading the code, 1 of 2 files", "", NO_TICKET, plan, "", 4)
        self.assertTrue(body.startswith("**Reviewing** · step 3 of 6 · reading the code, 1 of 2 files · 4 min · "
                                        "Ticket skipped: no ticket\n\n$`\\begin{array}{llllll}"), body)
        self.assertEqual(body.count("\\color{#8c959f}{\\rule{72px}{6px}}"), 4, "Ticket skipped and three to come")
        self.assertNotIn("| Step |", body, "the steps table goes: the stepper says it")
        self.assertNotIn("What the review did", body, "the actions stay on the card")
        self.assertIn("<b>What the review is checking</b> \u00b7 1 question so far", body)
        self.assertRegex(body, r"\n\nUpdated \d\d:\d\d UTC", "the time the dashboard reads back")
        waiting = api.running_body(None, "starting", "the ticket", {}, {}, "**a workflow**")
        self.assertTrue(waiting.startswith("**Reviewing** \u00b7 starting  \n\u23F3 **Waiting for:** the ticket\n\n#### "),
                        waiting)
        self.assertNotIn("$`", waiting, "no stepper before the status names a step")
        self.assertIn("#### Current step, in detail\n\n**a workflow**", waiting)

    def test_its_times_say_utc_first(self):
        moment = datetime(2026, 10, 6, 8, 57, tzinfo=timezone.utc)
        said = lockbody.utc_time(moment)
        self.assertTrue(said.startswith("08:57 UTC"), said)
        self.assertTrue(said == "08:57 UTC" or said.startswith("08:57 UTC (") and " GMT" in said, said)


class Questions(Case):
    URL = "https://github.example/o/r/pull/97#discussion_r14751"

    def plan(self):
        self.status = os.path.join(self.folder, "status")
        for argv in (["ask", self.status, "AC 1", "Does it keep the months ahead?"],
                     ["ask", self.status, "ticket, Logs", "Does the line say how many it made?"]):
            self.assertEqual(api.review_plan(argv)[0], 0)
        return api.review_plan

    def test_ask_answer_searched_limit_round_trip_into_the_fold(self):
        run = self.plan()
        self.assertEqual(run(["answer", self.status, "1", "yes", "Yes: 2 months ahead."]), (0, "question 1 answered"))
        self.assertEqual(run(["answer", self.status, "2", "no", "No: it logs `duration_ms` only.", self.URL])[0], 0)
        self.assertEqual(run(["searched", self.status, "16", "503", "0", "No earlier comment touches these."])[0], 0)
        self.assertEqual(run(["limit", self.status, "The `test` check was still running."])[0], 0)
        moment = datetime(2026, 10, 6, 8, 57, tzinfo=timezone.utc)
        body = api.final_body(self.status, moment, {}, {}, "4600d2e" + "0" * 33, 1)
        top, fold = body.split("\n\n<details>", 1)
        self.assertIn("\\textsf{Verdict}", top, "the line and the stepper stay above the fold")
        self.assertTrue(fold.startswith("<summary><b>What the review checked</b> \u00b7 2 questions, 16 files, its limits"
                                        "</summary>"), fold)
        self.assertEqual(body.count("<details>"), 2, "the fold and How this review works")
        order = [fold.index(part) for part in ("#### Checked on purpose", "#### Searched broadly",
                                               "#### Not checked", "How this review works")]
        self.assertEqual(order, sorted(order))
        self.assertIn("\u2705 **Does it keep the months ahead?** \u00b7 AC 1\nYes: 2 months ahead.", fold)
        self.assertIn(f"\u274C **Does the line say how many it made?** \u00b7 ticket, Logs\nNo: it logs `duration_ms` only. "
                      f"[See the comment]({self.URL}).", fold)
        self.assertIn("\u2705 Read all 16 changed files, 503 lines, for anything else: found nothing new.\n"
                      "No earlier comment touches these.", fold)
        self.assertIn("\u26AA The `test` check was still running.", fold)
        self.assertNotIn("actions", body)
        self.assertNotIn("bookkeeping", body)

    def test_the_ticket_step_names_each_repo_with_its_commit_a_failed_fetch_and_none_set(self):
        self.plan()
        moment = datetime.now(timezone.utc)
        repos = [{"name": "architecture", "sha": "a1b2c3d" + "0" * 33, "error": None},
                 {"name": "platform library", "sha": "4e5f6a7" + "0" * 33, "error": None}]
        body = api.final_body(self.status, moment, {}, {}, sources=repos)
        self.assertIn("2. **Ticket** \u00b7 reads the story and its acceptance criteria, and writes the questions this "
                      "change must answer. Reads the reference repos at their latest main (architecture at a1b2c3d, "
                      "platform library at 4e5f6a7): decision records, contracts and library code wherever the change "
                      "touches them; sibling services for house style.", body)
        failed = [dict(repos[0], error="no access to origin"), {"name": "platform library", "sha": None, "error": "x"}]
        said = api.final_body(self.status, moment, {}, {}, sources=failed)
        self.assertIn("architecture: not fetched, no access to origin (reads a1b2c3d)", said)
        self.assertIn("platform library: not fetched, x", said)
        self.assertIn("No reference repos set; reads sibling services for house style.",
                      api.final_body(self.status, moment, {}, {}))
        running = api.running_body(3, "x", "", {}, api.load_plan(self.status), "", 1, sources=repos)
        self.assertIn("architecture at a1b2c3d", running)

    def test_how_this_review_works_has_one_numbered_step_per_review_step_and_no_sources(self):
        self.plan()
        body = api.final_body(self.status, datetime.now(timezone.utc), {}, {})
        how = body.split("How this review works", 1)[1]
        items = [line for line in how.splitlines() if line[:1].isdigit()]
        names = [name for name, _ in REVIEW_STEPS]
        self.assertEqual([item.split("**")[1] for item in items], names)
        self.assertEqual([item.split(".")[0] for item in items], [str(n) for n in range(1, len(names) + 1)])
        self.assertNotIn("Sources", how)

    def test_running_at_step_2_all_open_and_the_first_is_checking_now(self):
        run = self.plan()
        body = api.running_body(2, "reading the ticket", "", {}, api.load_plan(self.status), "", 1)
        self.assertIn("<summary><b>What the review is checking</b> \u00b7 2 questions so far</summary>", body)
        self.assertIn("\u23F3 **Checking now: Does it keep the months ahead?** \u00b7 AC 1", body)
        self.assertIn("\u23F3 **Does the line say how many it made?** \u00b7 ticket, Logs", body)
        run(["answer", self.status, "1", "yes", "Yes."])
        body = api.running_body(3, "x", "", {}, api.load_plan(self.status), "", 1)
        self.assertIn("\u23F3 **Checking now: Does the line say how many it made?**", body, "the next open one")
        self.assertIn("\u2705 **Does it keep the months ahead?** \u00b7 AC 1\nYes.", body)

    def test_a_search_that_found_something_is_a_cross_and_a_plan_with_no_step_shows_no_fold(self):
        run = self.plan()
        run(["searched", self.status, "3", "40", "2"])
        body = api.final_body(self.status, datetime.now(timezone.utc), {}, {})
        self.assertIn("\u274C Read all 3 changed files, 40 lines, for anything else: found 2: see the comments.", body)
        self.assertNotIn("<details>", api.running_body(None, "starting", "", {}, api.load_plan(self.status), "", 1),
                         "before the status names a step")

    def test_a_bare_number_is_not_the_earlier_comments_line(self):
        run = api.review_plan
        code, line = run(["searched", self.status, "3", "32", "2", "1"])
        self.assertEqual(code, 2)
        self.assertIn("review-plan.py searched", line)
        self.assertFalse(os.path.exists(self.status + ".plan.json"), "nothing written")
        self.assertEqual(run(["searched", self.status, "3", "32", "2", "both earlier comments fixed"])[0], 0)
        body = api.final_body(self.status, datetime.now(timezone.utc), {}, {})
        self.assertIn("found 2: see the comments.\nboth earlier comments fixed", body)
        run(["searched", self.status, "3", "32", "0"])
        body = api.final_body(self.status, datetime.now(timezone.utc), {}, {})
        self.assertNotIn("both earlier", body, "with 4 arguments no second line")

    def test_no_plan_no_fold(self):
        moment = datetime(2026, 10, 6, 8, 57, tzinfo=timezone.utc)
        body = api.final_body(os.path.join(self.folder, "none"), moment, {}, {}, None, None)
        self.assertTrue(body.startswith("**Reviewed** \u00b7 "), body)
        self.assertNotIn("<details>", body)
        self.assertEqual(body.count("\n\n"), 1, "the line and the stepper only")

    def test_texts_have_no_mentions_or_math_and_bad_arguments_exit_2(self):
        run = self.plan()
        run(["answer", self.status, "1", "yes", "Uses @Transactional for $5."])
        self.assertNotIn("@Transactional", api.final_body(self.status, datetime.now(timezone.utc), {}, {}))
        run(["ask", self.status, "the change", "Does it return List<Order>?"])
        self.assertIn("List&lt;Order&gt;", api.running_body(2, "x", "", {}, api.load_plan(self.status), "", 1))
        self.assertIn("&#36;5", api.final_body(self.status, datetime.now(timezone.utc), {}, {}))
        self.assertEqual(run(["answer", self.status, "9", "yes", "x"])[0], 2)
        self.assertEqual(run(["answer", self.status, "1", "maybe", "x"])[0], 2)
        self.assertEqual(run(["nonsense"])[0], 2)
        self.assertEqual(run([])[0], 2)


class Finished(Case):
    def log(self, *calls):
        with open(self.transcript, "w") as out:
            for index, (name, given) in enumerate(calls):
                out.write(json.dumps({"message": {"content": [{"type": "tool_use", "id": f"t{index}", "name": name,
                                                               "input": given}]}}) + "\n")

    def test_the_finished_lock_is_one_line_and_the_card_keeps_every_row(self):
        self.log(("Bash", {"command": "'/x/bin/watch-prs.py' claim api 7 s1"}),
                 ("Bash", {"command": "gh pr diff 7", "description": "Read the diff — to see what changed"}),
                 ("Bash", {"command": "gh pr checks 7"}))
        with open(self.status, "w") as out:
            out.write("6 posting the verdict\n")
        stepsfile.save_starts(self.status, self.transcript, {3: 1})
        steps, began = api.final_steps(self.status, self.transcript)
        self.assertEqual(began, {3: 1, 6: 3}, "the step it is on now, even if the loop missed it")
        self.assertEqual(steps, {1: [(BOOK, "claim", BOOK_WHY)], 3: [("check", "read the diff", "to see what changed"),
                                                                    ("check", "read the CI checks", "")], 6: []})
        moment = datetime(2026, 10, 6, 8, 57, tzinfo=timezone.utc)
        body = api.final_body(self.status, moment, steps, began, "4600d2e" + "0" * 33, 1)
        self.assertTrue(body.startswith("**Reviewed** 4600d2e · 1 comment · 2 steps skipped · finished 08:57 UTC"),
                        body)
        self.assertIn("\\color{#8c959f}{\\textsf{Find}} & \\color{#8c959f}{\\textsf{Comments}}", body,
                      "never entered: grey in the stepper")
        self.assertNotIn("What the review did", body, "the actions stay on the card")
        self.assertNotIn("<details>", body, "no questions: no fold")
        self.assertTrue(api.final_body(self.status, moment, {}, began).startswith("**Reviewed** · 2 steps skipped · "
                                                                                   "finished 08:57 UTC"))
        self.assertNotIn("<details>", api.final_body(self.status, moment, {}, began), "no actions: no fold")
        card = api.finished_steps(self.status, steps, began)
        self.assertEqual((card["title"], [step["state"] for step in card["steps"]]),
                         ("4 steps done, 2 skipped", ["done", "done", "done", "skipped", "skipped", "done"]),
                         "Ticket ran before the loop began: done; Find and Comments were never entered")
        self.assertEqual([row[:4] for row in card["did"]], [["Lock", "pr-watch bookkeeping: claim", BOOK_WHY, 1],
                                                            ["Code", "read the diff", "to see what changed", 1],
                                                            ["Code", "read the CI checks", "", 1]])

    def test_without_saved_step_starts_no_action_is_put_in_a_step(self):
        self.log(("Bash", {"command": "gh pr checks 7"}))
        with open(self.status, "w") as out:
            out.write("4 looking for problems\n")
        self.assertEqual(api.final_steps(self.status, self.transcript), ({}, {4: 1}))
        self.assertEqual(api.final_steps(self.status, None), ({}, {4: 0}), "no log of the session: no counts")


class StepsFile(Case):

    def test_the_step_starts_are_kept_only_for_this_session_s_log(self):
        self.assertEqual(api.load_starts(self.status, self.transcript), {})
        api.save_starts(self.status, self.transcript, {2: 4, 3: 9})
        self.assertEqual(api.load_starts(self.status, self.transcript), {2: 4, 3: 9})
        self.assertEqual(api.load_starts(self.status, os.path.join(self.folder, "s2.jsonl")), {},
                         "a new pass on the same PR: its counts start again from 0")
        self.assertFalse(os.path.exists(self.status + stepsfile.SUFFIX + ".tmp"), "written whole")

    def test_what_the_lock_shows_goes_beside_the_starts_for_the_card(self):
        steps = {1: [(BOOK, "claim", BOOK_WHY)], 3: [("read", "read `a.py`", "")]}
        shown = api.lock_shows(3, steps)
        self.assertEqual(shown, {"step": 3, "actions": 1, "counts": {1: 1, 3: 1},
                                 "did": [["Lock", "pr-watch bookkeeping (claim)", BOOK_WHY, 1],
                                         ["Code", "read `a.py`", "", 1]]})
        self.assertIsNone(api.lock_shows(3, {}), "nothing of the pass in the log yet")
        api.save_starts(self.status, self.transcript, {3: 0}, shown)
        with open(self.status, "w") as out:
            out.write("3 reading the code\n")
        card = api.pass_progress(self.status)
        self.assertEqual((card["actions"], card["did"][1]), (1, ["Code", "read `a.py`", "", 1]))


class Workflows(Case):

    def journal(self, run, *events):
        folder = os.path.join(self.folder, "workflows", run)
        os.makedirs(folder)
        with open(os.path.join(folder, "journal.jsonl"), "w") as out:
            out.write("".join(json.dumps(event) + "\n" for event in events))

    def test_only_the_runs_attached_to_this_review_show_one_table_per_phase(self):
        self.journal("wf_1", {"type": "started", "key": "a", "label": "find:security", "phase": "Find", "agentId": 1},
                     {"type": "started", "key": "b", "label": "verify:security:1", "phase": "Verify", "agentId": 2},
                     {"type": "started", "key": "c", "label": "verify:security:2", "phase": "Verify", "agentId": 3},
                     {"type": "done", "key": "a"})
        self.journal("wf_2", {"type": "started", "key": "z", "label": "build", "phase": "Work", "agentId": 9})
        wf_dir = os.path.join(self.folder, "workflows")
        self.assertEqual(api.workflow_tables(self.status, wf_dir), ("", 0, ()), "nothing attached: nothing shown")
        with open(self.status + ".workflows", "w") as out:
            out.write("wf_1\n")
        with open(self.status + ".agents.json", "w") as out:
            json.dump({"find:security": ["security", "Looks for security problems"]}, out)
        tables, running, milestone = api.workflow_tables(self.status, wf_dir)
        self.assertEqual((running, milestone), (2, (("Find", 1, 1), ("Verify", 0, 2))))
        self.assertIn("**\U0001F7E1 Checking each finding: 0 of 2 done**", tables)
        self.assertIn("| security | Tries to disprove the 2 findings of the security check |", tables)
        self.assertIn("<details><summary>\U0001F7E2 Looking for problems: 1 of 1 done</summary>", tables)
        self.assertNotIn("build", tables, "a run of the same session not attached to this review never shows")
        self.assertEqual(api.workflow_tables(self.status, None), ("", 0, ()), "no session folder: none")


if __name__ == "__main__":
    unittest.main()
