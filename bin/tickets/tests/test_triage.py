"""A story of yours that nobody has worked on gets its open subtasks with no assignee sorted at once (triage.py): one
AI answer per subtask, once, kept; code assigns a "for you" one to you and writes nothing else. On the test kit, with
a fake Jira and a fake answer; seconds."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import files, jira  # noqa: E402
from tickets import read, search, starts, triage  # noqa: E402
from tickets.tests.startfixtures import SITE, Setup, row  # noqa: E402

ME = {search.ME: {"accountId": "me-1"}}
ASSIGN = "/rest/api/3/issue/{}/assignee"


def story():
    return row("ABC-1", parent="EPIC-1")


def other(key, **more):
    """A subtask of ABC-1 the family read has: nobody's unless `more` says."""
    return dict(row(key, parent="ABC-1", subtask=True), **{"assignee": "", **more})


class Asker:
    """triage.run() for a test: `says` its answer (None: the turn gave no text); `meanwhile` runs during the turn;
    every prompt it was given is kept."""

    def __init__(self, says, meanwhile=None):
        self.says, self.meanwhile, self.prompts = says, meanwhile, []

    def __call__(self, prompt, folder, flags):
        self.prompts.append(prompt)
        if self.meanwhile:
            self.meanwhile()
        return "" if self.says is None else json.dumps(self.says)


class Sorting(Setup):

    def story_with(self, *family, rows=None, answers=None):
        jira = {**ME, **{f"/rest/api/3/issue/{key}": {"fields": {"assignee": None}} for key in ("ABC-11", "ABC-12")},
                **{ASSIGN.format(key): {} for key in ("ABC-11", "ABC-12")}, **(answers or {})}
        kit = self.kit(rows or [story()], jira_answers=jira)
        files.write_json(read.path(self.state), dict(read.kept(self.state), family=list(family)))
        return kit

    def sort(self, kit, asker, found=None, waits=None):
        triage.sort(kit, kit.settings_now, self.state, lambda config: found or {}, [], waits, asker)

    def writes(self):
        return [call for call in self.jira.calls if len(call) > 3]

    def test_an_untouched_story_assigns_the_for_you_subtask_and_not_the_other(self):
        kit = self.story_with(other("ABC-11"), other("ABC-12"))
        asker = Asker({"ABC-11": {"for": "you"}, "ABC-12": {"for": "other", "who": "devops"}})
        self.sort(kit, asker)
        self.assertEqual(self.writes(), [(SITE, ASSIGN.format("ABC-11"), {"accountId": "me-1"}, "PUT")])
        self.assertFalse([call for call in self.jira.calls if "ABC-12" in call[1]], "nothing is read or written for it")
        words = triage.words(self.state, read.kept(self.state), {})
        self.assertEqual(words, {"ABC-12": "For devops"})
        self.assertEqual(kit.lines, ["ABC-1: sorted its subtasks: ABC-11 for you, ABC-12 for devops"])

    def test_a_pr_on_one_subtask_writes_nothing(self):
        kit = self.story_with(other("ABC-11"), other("ABC-12"))
        asker = Asker({"ABC-11": {"for": "you"}})
        self.sort(kit, asker, {"ABC-12": {"pr": "#5 in api"}})
        self.assertEqual((asker.prompts, self.jira.calls), ([], []))

    def test_a_started_subtask_makes_the_story_worked_on(self):
        kit = self.story_with(other("ABC-11"), other("ABC-12", category="indeterminate"))
        asker = Asker({"ABC-11": {"for": "you"}})
        self.sort(kit, asker)
        self.assertEqual((asker.prompts, self.jira.calls), ([], []))

    def test_a_start_of_the_story_makes_it_worked_on(self):
        kit = self.story_with(other("ABC-11"))
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-11", "state": "running"}})
        asker = Asker({"ABC-11": {"for": "you"}})
        self.sort(kit, asker)
        self.assertEqual((asker.prompts, self.jira.calls), ([], []))

    def test_each_subtask_is_asked_once(self):
        kit = self.story_with(other("ABC-11"), other("ABC-12"))
        asker = Asker({"ABC-11": {"for": "unsure"}, "ABC-12": {"for": "other", "who": "devops"}})
        self.sort(kit, asker)
        self.sort(kit, asker)
        self.assertEqual(len(asker.prompts), 1)
        self.assertEqual(triage.words(self.state, read.kept(self.state), {}),
                         {"ABC-11": triage.UNSURE, "ABC-12": "For devops"})

    def test_a_subtask_with_an_assignee_gets_no_look(self):
        kit = self.story_with(other("ABC-11"), other("ABC-12", assignee="Ana"))
        asker = Asker({"ABC-11": {"for": "you"}})
        self.sort(kit, asker)
        self.assertEqual(list(triage.kept(self.state)["answers"]), ["ABC-11"], "one look, for the nobody's only")
        self.assertFalse([call for call in self.jira.calls if "ABC-12" in call[1]])

    def test_a_subtask_someone_took_meanwhile_is_left_alone(self):
        kit = self.story_with(other("ABC-11"), answers={
            "/rest/api/3/issue/ABC-11": {"fields": {"assignee": {"accountId": "ana-2"}}}})
        self.sort(kit, Asker({"ABC-11": {"for": "you"}}))
        self.assertEqual(self.writes(), [])

    def test_a_failed_assign_is_tried_at_the_next_read(self):
        kit = self.story_with(other("ABC-11"), answers={ASSIGN.format("ABC-11"): jira.Failed(None, "down")})
        asker = Asker({"ABC-11": {"for": "you"}})
        self.sort(kit, asker)
        self.assertEqual(len(self.writes()), 1)
        self.assertTrue(kit.reported, "the Errors panel hears of it")
        self.jira.answers[ASSIGN.format("ABC-11")] = {}
        self.sort(kit, asker)
        self.assertEqual((len(self.writes()), len(asker.prompts)), (2, 1), "asked once, assigned again")
        self.sort(kit, asker)
        self.assertEqual(len(self.writes()), 2, "assigned once it works")

    def test_a_turn_with_no_answer_keeps_nothing_and_reaches_the_errors_panel(self):
        kit = self.story_with(other("ABC-11"))
        asker = Asker(None)
        self.sort(kit, asker)
        self.assertEqual((triage.kept(self.state).get("answers"), len(kit.reported)), (None, 1))

    def test_a_story_whose_subtasks_were_answered_meanwhile_is_not_asked_again(self):
        kit = self.story_with(other("ABC-11"))
        self.assertTrue(triage.claim(self.state, "ABC-1", kit.clock(), ["ABC-11"]))
        triage.keep(self.state, "ABC-1", {"ABC-11": {"for": "unsure"}}, "2026-10-28T10:00:00Z")
        self.assertFalse(triage.claim(self.state, "ABC-1", kit.clock(), ["ABC-11"]))

    def test_a_story_worked_on_during_the_turn_is_not_assigned(self):
        kit = self.story_with(other("ABC-11"))
        facts = {}
        asker = Asker({"ABC-11": {"for": "you"}}, lambda: facts.update({"ABC-1": {"claim": "a terminal"}}))
        triage.sort(kit, kit.settings_now, self.state, lambda config: dict(facts), [], None, asker)
        self.assertEqual(self.writes(), [])

    def test_the_usage_gate_asks_nothing(self):
        kit = self.story_with(other("ABC-11"))
        asker = Asker({"ABC-11": {"for": "you"}})
        self.sort(kit, asker, waits={"limit": "week", "until": "x"})
        self.assertEqual((asker.prompts, self.jira.calls), ([], []))

    def test_what_it_needs_first_is_kept_and_a_wrong_answer_is_unsure(self):
        siblings = ["ABC-11", "ABC-12"]
        got = triage.parsed('Here: {"ABC-11": {"for": "you", "after": ["ABC-12", "ABC-11", "ABC-99"]}, '
                            '"ABC-12": {"for": "maybe"}}', ["ABC-11", "ABC-12", "ABC-13"], siblings)
        self.assertEqual(got["ABC-11"]["after"], ["ABC-12"])
        self.assertEqual([got[key]["for"] for key in ("ABC-12", "ABC-13")], ["unsure", "unsure"])
        self.assertEqual(triage.parsed("no json", ["ABC-11"], siblings)["ABC-11"]["for"], "unsure")


if __name__ == "__main__":
    unittest.main()
