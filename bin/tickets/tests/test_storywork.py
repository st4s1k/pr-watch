"""A story built as itself, its session working its subtasks one after another (storywork.py): a step on a subtask
shows in the story's row hover ("ABC-12 · Plan"); a question on a subtask shows on the story's card under its key with a
box, the row "You: answer its N questions." in amber, and its answer reaches the story's session; a running session with no
question stays blue; a session on a subtask says only its own, and an answer to another subtask does not reach it;
Build it on a subtask's plan names the subtask, also on the next subtask's plan and by itself; the row shows the PR
of the ticket whose step it shows; an answer Claude Code holds on any of them asks you to approve it. On the test kit,
with the fake acts of startfixtures; seconds."""
import os
import sys
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from tickets import answer, api, autobuild, own, start, starts, storywork, work  # noqa: E402
from tickets.tests.startfixtures import Setup, row  # noqa: E402

T0 = datetime(2026, 10, 6, 9, 0, tzinfo=timezone.utc)
STORY = {"key": "ABC-1", "repo": "api", "why": "the only repo", "state": "started", "at": "2026-10-06T08:00:00Z",
         "session": "s1", "name": "ABC-1 · Implementing", "tmux": "pr-watch+dev-api-ABC-1", "where": "/w",
         "subtasks": ["ABC-12", "ABC-13"]}
LOCK = "Lock timeout: keep 30 s (A) or make it a setting (B)?"


class StoryRow(Setup):

    def held(self, record=STORY):
        self.kit_ = self.kit([row("ABC-1", status="In Progress", category="indeterminate", parent=None)])
        files.write_json(starts.path(self.state), {"ABC-1": record})
        work.step(self.state, "ABC-1", "pr", T0)          # the story's own step, the day before

    def shown(self):
        return api.answer(self.kit_, self.state, lambda config: {}, self.acts)["groups"][0]["rows"][0]

    def test_a_step_on_a_subtask_shows_on_the_storys_row(self):
        """Bug (2026-10-16): the story's row said "Building · opening the PR" from 18:18 to the next morning,
        while its session worked a subtask."""
        self.held()
        work.step(self.state, "ABC-12", "plan", T0 + timedelta(hours=4))
        shown = self.shown()
        self.assertEqual((shown["key"], shown["now"]["text"], shown["now"]["tone"]),
                         ("ABC-1", "it writes the plan.", "run"))
        self.assertTrue(shown["now"]["title"].startswith("ABC-12 · Plan"), "the hover names the subtask")
        self.assertEqual([(one["name"], one["state"]) for one in shown["card"]["steps"]][:2],
                         [("Read", "done"), ("Plan", "run")], "the card's steps are the subtask's")
        work.step(self.state, "ABC-1", "pr", T0 + timedelta(hours=5))
        self.assertEqual(self.shown()["now"]["text"], "it opens the PR.", "the newest step wins")

    def test_every_gives_the_criteria_of_the_story_and_each_subtask_together(self):
        """Bug (2026-10-22): a finished story's Plan read only the newest subtask's plan."""
        self.held()
        for key, text in (("ABC-1", "one"), ("ABC-12", "two"), ("ABC-13", "three")):
            os.makedirs(os.path.join(self.state, "tickets", key), exist_ok=True)
            with open(os.path.join(self.state, "tickets", key, "plan.md"), "w") as out:
                out.write(f"Repo: api\n- [done] {text}\n")
        work.step(self.state, "ABC-13", "build", T0 + timedelta(hours=4))
        got = storywork.said(self.state, "ABC-1", STORY)
        self.assertEqual([one["text"] for one in got["every"]], ["one", "two", "three"])

    def test_a_question_on_a_subtask_shows_on_the_storys_card_with_a_box(self):
        """Bug (2026-10-16): the session asked under the subtask's key at 22:42 and waited; the story's card had no
        box."""
        self.held()
        work.step(self.state, "ABC-12", "plan", T0 + timedelta(hours=4))
        work.ask(self.state, "ABC-12", "Does the retry count the first try?", T0 + timedelta(hours=5))
        shown = self.shown()
        self.assertEqual((shown["now"]["text"], shown["now"]["tone"], shown["now"]["title"]),
                         ("answer its question before it plans the build.", "you",
                          "ABC-12: Does the retry count the first try?"))
        self.assertEqual((shown["card"]["say"], shown["card"]["owner"], shown["card"]["questions"]),
                         ("answer its question before it plans the build.", "You:",
                          [{"key": "ABC-12", "text": "Does the retry count the first try?", "answer": None}]),
                         "under its key, None: the page draws the box")

    def test_a_subtasks_round_and_marks_reach_the_story(self):
        self.held()
        work.step(self.state, "ABC-12", "plan", T0 + timedelta(hours=4))
        work.ask(self.state, "ABC-12", [{"question": "Which table?", "recommended": "void_event", "why": "the only one"}],
                 T0 + timedelta(hours=5))
        work.keep_marks(self.state, "ABC-12", "Which table?", [{"text": "void_event", "accepted": True}])
        asked = self.shown()["card"]["questions"][0]
        self.assertEqual((asked["key"], asked["round"], asked["left"]),
                         ("ABC-12", [{"n": 0, "text": "Which table?", "recommended": "void_event", "why": "the only one",
                                      "said": "Accepted: void_event"}], 0), "under its key, with its mark")

    def test_each_open_question_under_its_key_the_row_counts_them(self):
        self.held()
        work.ask(self.state, "ABC-1", LOCK, T0 + timedelta(minutes=1))
        work.step(self.state, "ABC-13", "build", T0 + timedelta(hours=4))
        work.ask(self.state, "ABC-13", "Does the retry count the first try?", T0 + timedelta(hours=5))
        shown = self.shown()
        self.assertEqual((shown["now"]["text"], shown["now"]["tone"], shown["card"]["say"]),
                         ("answer its 2 questions.", "you", "answer its 2 questions."))
        self.assertEqual([(one["key"], one["text"]) for one in shown["card"]["questions"]],
                         [("ABC-1", LOCK), ("ABC-13", "Does the retry count the first try?")])

    def test_its_answer_reaches_the_storys_session_and_takes_the_questions_place(self):
        self.held()
        work.ask(self.state, "ABC-12", "Does the retry count the first try?", T0 + timedelta(hours=5))
        self.assertEqual(answer.answer(self.kit_, self.state, self.acts, "ABC-12", "Yes"), (200, {"ok": True}))
        self.assertEqual(self.acts.messages, [("s1", answer.ANSWER.format(
            mark=answer.mark("ABC-12", "Does the retry count the first try?", "Yes"),
            question="Does the retry count the first try?", text="Yes", key="ABC-12"))])
        self.assertEqual(work.record(self.state, "ABC-12")["answer"], "Yes")
        shown = self.shown()
        self.assertEqual((shown["now"]["tone"], shown["card"]["questions"]),
                         ("run", [{"key": "ABC-12", "text": "Does the retry count the first try?",
                                   "answer": "Your answer: Yes"}]), "it asks nothing now: blue")

    def test_a_running_session_with_no_question_stays_blue(self):
        self.held()
        work.step(self.state, "ABC-13", "test", T0 + timedelta(hours=4))
        shown = self.shown()
        self.assertEqual((shown["now"]["kind"], shown["now"]["tone"], shown["now"]["text"], shown["card"]["tone"]),
                         ("running", "run", "it runs the repo's tests.", "run"))
        self.assertTrue(shown["now"]["title"].startswith("ABC-13 · Test"))
        self.assertEqual(shown["card"]["questions"], [])

    def test_a_subtask_the_kept_read_names_counts_without_the_starts_list(self):
        """A session started before its start kept "subtasks": the kept read's family says whose subtask it is."""
        self.held(dict(STORY, subtasks=None))
        data = files.read_json(os.path.join(self.state, "tickets", "read.json"))
        files.write_json(os.path.join(self.state, "tickets", "read.json"),
                         dict(data, family=[row("ABC-12", parent="ABC-1", subtask=True)]))
        work.ask(self.state, "ABC-12", "Does the retry count the first try?", T0 + timedelta(hours=5))
        self.assertEqual(self.shown()["now"]["text"], "answer its question while it builds.")

    def test_a_session_on_a_subtask_says_only_its_own(self):
        self.kit_ = self.kit([row("ABC-11", parent="ABC-1", subtask=True), row("ABC-12", parent="ABC-1", subtask=True)])
        files.write_json(starts.path(self.state), {"ABC-1": dict(STORY, key="ABC-11", subtasks=None)})
        work.step(self.state, "ABC-11", "build", T0)
        work.step(self.state, "ABC-12", "plan", T0 + timedelta(hours=4))
        work.ask(self.state, "ABC-12", "Left from an earlier session?", T0 + timedelta(hours=5))
        shown = own.lines(self.state, {})
        self.assertEqual((shown["ABC-11"]["text"], shown["ABC-11"]["card"]["questions"]),
                         ("it builds the change.", []), "the story's other subtasks get sessions of their own")

    def test_build_it_on_a_subtasks_plan_names_the_subtask(self):
        self.held()
        work.step(self.state, "ABC-12", "planned", T0 + timedelta(hours=4))
        shown = self.shown()
        self.assertEqual((shown["now"]["text"], shown["button"]), ("its plan is ready, 0 criteria. Build it starts the build.", None),
                         "Build it is on its My PRs card")
        self.assertEqual(start.build(self.kit_, self.state, self.acts, "ABC-1"), (200, {"ok": True}))
        self.assertEqual(self.acts.messages, [("s1", start.BUILD_IT.format(key="ABC-12"))])
        work.step(self.state, "ABC-12", "pr", T0 + timedelta(hours=6))
        work.step(self.state, "ABC-13", "planned", T0 + timedelta(hours=27))   # the next subtask's plan, later
        self.assertEqual(self.shown()["now"]["text"], "its plan is ready, 0 criteria. Build it starts the build.",
                         "a Build it said before is for the plan before")
        self.kit_.clock.move(hours=30)
        self.assertEqual(start.build(self.kit_, self.state, self.acts, "ABC-1"), (200, {"ok": True}))
        self.assertEqual(self.acts.messages[-1], ("s1", start.BUILD_IT.format(key="ABC-13")))
        self.assertEqual(start.build(self.kit_, self.state, self.acts, "ABC-1")[0], 409, "once per plan")

    def test_build_by_itself_builds_a_subtasks_plan(self):
        self.held()
        self.kit_.settings_now["tickets"] = {"auto_build": True}
        work.step(self.state, "ABC-12", "planned", T0 + timedelta(hours=4))
        autobuild.build(self.kit_, self.state, self.acts, True)
        self.assertEqual(len(self.acts.messages), 1)
        self.assertIn("ABC-12", self.acts.messages[0][1])

    def test_the_row_shows_the_pr_of_the_ticket_whose_step_it_shows(self):
        self.held()
        work.step(self.state, "ABC-12", "pr", T0 + timedelta(hours=4))
        shown = own.lines(self.state, {"ABC-1": {"pr": {"repo": "api", "number": 201, "draft": True}}})["ABC-1"]
        self.assertTrue(shown["title"].startswith("ABC-12 · PR"), "not the story's PR #201")
        self.assertNotIn("href", shown)
        shown = own.lines(self.state, {"ABC-12": {"pr": {"repo": "api", "number": 202, "draft": True}}})["ABC-1"]
        self.assertEqual((shown["text"], shown["href"]),
                         ("its draft PR #202 is open: the private review runs on My PRs.", "#my-prs/api/202"))

    def test_an_answer_claude_code_holds_on_a_subtask_asks_you_to_approve_it(self):
        self.held()
        work.ask(self.state, "ABC-12", "Does the retry count the first try?", T0 + timedelta(hours=1))
        work.answered(self.state, "ABC-12", "Does the retry count the first try?", "Yes", T0 + timedelta(hours=2),
                      "Approve the message")
        work.step(self.state, "ABC-13", "build", T0 + timedelta(hours=3))   # newer than the held answer's ticket
        shown = self.shown()
        self.assertEqual((shown["now"]["text"], shown["now"]["tone"]), ("approve your answer in its session.", "you"))

    def test_an_answer_to_another_subtask_never_reaches_a_subtasks_session(self):
        self.kit_ = self.kit([row("ABC-11", parent="ABC-1", subtask=True), row("ABC-12", parent="ABC-1", subtask=True)])
        files.write_json(starts.path(self.state), {"ABC-1": dict(STORY, key="ABC-11", subtasks=None)})
        work.ask(self.state, "ABC-12", "Left from an earlier session?", T0)
        self.assertEqual(answer.answer(self.kit_, self.state, self.acts, "ABC-12", "Yes")[0], 409)
        self.assertEqual(self.acts.messages, [])


class KeptStep(unittest.TestCase):

    def test_a_story_says_the_step_the_check_kept_not_the_newest_session_word(self):
        kept = storywork.kept_step
        steps = {"ABC-11": {"state": "pr", "at": "2026-10-09T10:00:00Z"}, "ABC-12": {"state": "left", "at": "2026-10-09T12:00:00Z"},
                 "ABC-13": {"state": "build", "at": "2026-10-09T11:00:00Z"}}
        tickets = ["ABC-1", "ABC-11", "ABC-12", "ABC-13"]
        story = {"key": "ABC-1"}
        self.assertEqual(kept("ABC-1", story, tickets, steps), ("ABC-13", "build"), "the newest working one, not a left one")
        self.assertEqual(kept("ABC-1", story, tickets, dict(steps, **{"ABC-1": {"state": "done"}})), ("ABC-1", "done"))
        self.assertIsNone(kept("ABC-1", {"key": "ABC-11"}, tickets, steps), "a session on a subtask says its own")
        self.assertIsNone(kept("ABC-1", story, tickets, {}))


if __name__ == "__main__":
    unittest.main()
