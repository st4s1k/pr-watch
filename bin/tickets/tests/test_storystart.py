"""Start on a story (storystart.py): its one session takes the first of its To Do subtasks of yours, blockers first,
then Jira's rank, and the others wait for it; a subtask's key stands for its story; a teammate's and nobody's
subtasks are listed only; a story someone else has, or one whose subtasks are all others' or done, starts nothing and
says so; a ticket with no subtasks starts as itself; Resume goes first, and a Resume refused starts nothing. The
story's row has Start while a subtask is fresh, Resume on one whose session ended, none while each one runs or waits
or someone is on it. On the test kit, with fake acts; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import files  # noqa: E402
from tickets import api, claims, family, move, pick, read, starts, states, storystart, triage, work  # noqa: E402
from test_flow import FakeFacts  # noqa: E402
from tickets.tests.startfixtures import REPOS, TO_DO, TRANSITIONS, Setup, row  # noqa: E402

START = {"label": "Start", "act": "start", "primary": False}
CLAIM = {"claim": {"by": "a terminal", "at": "2026-10-06T09:00:00Z"}}


def sub(key, story="ABC-1", **more):
    """A To Do subtask of `story`."""
    return dict(row(key, parent=story, subtask=True), **more)


def story():
    """The story ABC-1, yours."""
    return row("ABC-1", parent="EPIC-1")


class StartAStory(Setup):

    def go(self, kit, key, full=None):
        return storystart.start(kit, self.state, lambda config: {}, self.acts, key, full=full)

    def buttons(self):
        return storystart.buttons(self.state, read.kept(self.state), {})

    def test_the_dialogs_choice_goes_to_the_subtask_that_starts(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        self.assertEqual(self.go(kit, "ABC-1", full=True), (200, {"ok": True}))
        self.assertTrue(starts.kept(self.state)["ABC-1"]["full"], "the story's record keeps Fully automatic")

    def test_a_story_start_with_an_old_version_starts_no_subtask(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        status, said = storystart.start(kit, self.state, lambda config: {}, self.acts, "ABC-1", version="9.9")
        self.assertEqual((status, said["message"]), (409, "This ticket changed: reload"))
        self.assertEqual((self.acts.launched, starts.kept(self.state)), ([], {}))

    def test_its_session_starts_on_the_first_subtask_by_blockers_then_rank_and_the_others_wait(self):
        kit = self.kit([story(), sub("ABC-11", blockedBy=["ABC-12"]), sub("ABC-12"), sub("ABC-13")], repos=REPOS[:1])
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        held = starts.kept(self.state)["ABC-1"]
        self.assertEqual((held["key"], held["state"], held["waiting"]), ("ABC-12", "starting", ["ABC-11", "ABC-13"]))
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")], "one session, the story's")
        self.assertEqual(kit.lines, [f"ABC-12: Start on My tickets: PR Watch starts its session in api ({pick.ONLY})",
                                     "ABC-11: Start on My tickets: it waits for ABC-12's PR; PR Watch's session on "
                                     "ABC-1 takes it next",
                                     "ABC-13: Start on My tickets: it waits for ABC-12's PR; PR Watch's session on "
                                     "ABC-1 takes it next"])

    def test_a_tests_subtask_ranked_first_starts_after_the_code_it_names(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        files.write_json(triage.path(self.state), {"answers": {"ABC-11": {"for": "you", "after": ["ABC-12"]}}})
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        held = starts.kept(self.state)["ABC-1"]
        self.assertEqual((held["key"], held["waiting"]), ("ABC-12", ["ABC-11"]))

    def test_with_no_need_jira_rank_holds(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        files.write_json(triage.path(self.state), {"answers": {"ABC-11": {"for": "you", "after": []}}})
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        held = starts.kept(self.state)["ABC-1"]
        self.assertEqual((held["key"], held["waiting"]), ("ABC-11", ["ABC-12"]))

    def test_a_subtask_s_key_stands_for_its_story(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        self.assertEqual(self.go(kit, "ABC-12"), (200, {"ok": True}))
        held = starts.kept(self.state)["ABC-1"]
        self.assertEqual((held["key"], held["waiting"]), ("ABC-11", ["ABC-12"]), "the story's first, by rank")

    def test_a_teammate_s_story_with_your_to_do_subtask_starts_nothing_and_writes_nothing(self):
        kit = self.kit([sub("ABC-11")], repos=REPOS[:1])
        files.write_json(read.path(self.state), dict(read.kept(self.state),
                                                     family=[dict(story(), assignee="Ana Lopes")]))
        for key in ("ABC-1", "ABC-11"):
            self.assertEqual(self.go(kit, key), (409, {"ok": False, "message": "Story is Ana Lopes's"}))
        self.assertEqual((starts.kept(self.state), self.acts.launched, self.jira.calls), ({}, [], []))
        self.assertEqual(self.buttons(), {}, "no Start: the view gives a held unit none")
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts())   # the check's moves and next ones
        self.assertEqual((starts.kept(self.state), self.jira.calls), ({}, []), "nothing moved or started")

    def test_only_your_subtask_starts_and_moves_nothing_goes_to_the_teammate_s_or_nobody_s(self):
        kit = self.kit([story(), sub("ABC-11")], repos=REPOS[:1], jira_answers={
            move.issue("ABC-11"): TO_DO, move.issue("ABC-11") + "/transitions": TRANSITIONS,
            move.issue("ABC-1"): TO_DO, move.issue("ABC-1") + "/transitions": TRANSITIONS})
        files.write_json(read.path(self.state), dict(read.kept(self.state), family=[
            dict(sub("ABC-12"), assignee="Ana Lopes"), dict(sub("ABC-13"), assignee="")]))
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        held = starts.kept(self.state)["ABC-1"]
        self.assertEqual((held["key"], "waiting" in held), ("ABC-11", False), "the others are listed only")
        files.write_json(starts.path(self.state), {"ABC-1": dict(held, state="started", session="s-11")})
        move.follow(kit, self.state)
        self.assertEqual({path.split("/")[5].split("?")[0] for _, path, _ in self.jira.calls}, {"ABC-1", "ABC-11"},
                         "only yours moves, and its story")
        self.assertEqual(self.jira.calls[-1][2], {"transition": {"id": "21"}})

    def test_a_story_whose_subtasks_are_all_others_or_done_starts_nothing_and_says_so(self):
        for others in ([dict(sub("ABC-12"), assignee="Ana Lopes")], []):
            kit = self.kit([story(), sub("ABC-11", status="Done", category="done")], repos=REPOS[:1])
            files.write_json(read.path(self.state), dict(read.kept(self.state), family=others))
            self.assertEqual(self.go(kit, "ABC-1"), (409, {"ok": False, "message": "No subtask of yours"}))
            self.assertEqual((starts.kept(self.state), self.acts.launched), ({}, []))
            self.assertEqual(self.buttons(), {}, "no Start: the view gives a held unit none")
        kit = self.kit([story()], repos=REPOS[:1])
        files.write_json(read.path(self.state), dict(read.kept(self.state), family=[
            dict(sub("ABC-12"), assignee="Ana Lopes"), dict(sub("ABC-13"), assignee="")]))
        self.assertEqual(self.go(kit, "ABC-1"), (409, {"ok": False, "message": "No subtask of yours"}))

    def test_a_ticket_with_no_subtasks_starts_as_itself(self):
        kit = self.kit([row("ABC-8", parent="EPIC-1")], repos=REPOS[:1])
        self.assertEqual(self.buttons(), {})
        self.assertEqual(self.go(kit, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["key"], "ABC-8")

    def test_while_the_subtasks_are_not_read_a_ticket_with_none_known_starts_nothing(self):
        kit = self.kit([row("ABC-8", parent="EPIC-1")], repos=REPOS[:1])
        files.write_json(read.path(self.state), dict(read.kept(self.state), familyUnread=["ABC-8"]))
        self.assertEqual(self.go(kit, "ABC-8"), (409, {"ok": False, "message": family.UNREAD}))

    def test_resume_goes_first_then_the_fresh_ones_wait_for_it(self):
        kit = self.kit([story(), sub("ABC-11", status="In Progress", category="indeterminate"), sub("ABC-12")],
                       repos=REPOS[:1])
        files.write_json(starts.path(self.state), {"ABC-1": {
            "key": "ABC-11", "title": "ABC-11's title", "repo": "api", "why": pick.ONLY, "state": "ended",
            "at": "2026-10-06T09:00:00Z", "session": "s1", "error": "exited with status 1"}})
        work.step(self.state, "ABC-11", "plan", kit.clock())
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        held = starts.kept(self.state)["ABC-1"]
        self.assertEqual((held["key"], held["state"], held["waiting"]), ("ABC-11", "starting", ["ABC-12"]))
        self.assertTrue(kit.lines[0].startswith("ABC-11: Resume on My tickets"), kit.lines)

    def test_resume_on_a_session_kept_under_the_story_s_own_key_when_every_subtask_has_its_pr(self):
        kit = self.kit([story(), sub("ABC-11", status="In Progress", category="indeterminate"),
                        sub("ABC-12", status="In Progress", category="indeterminate")], repos=REPOS[:1])
        files.write_json(starts.path(self.state), {"ABC-1": {
            "key": "ABC-1", "title": "ABC-1's title", "repo": "api", "why": pick.ONLY, "state": "ended",
            "at": "2026-10-06T09:00:00Z", "session": "s1", "error": "its window is gone"}})
        for key in ("ABC-11", "ABC-12"):
            work.step(self.state, key, "plan", kit.clock())
        self.assertEqual(self.buttons(), {"ABC-1": {"label": "Resume", "act": "start", "primary": False}})
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state)["ABC-1"]["state"], "starting")
        self.assertTrue(kit.lines[0].startswith("ABC-1: Resume on My tickets"), kit.lines)

    def test_a_resume_refused_starts_nothing_else(self):
        kit = self.kit([story(), sub("ABC-11", status="In Progress", category="indeterminate"), sub("ABC-12")],
                       repos=REPOS[:1])
        ended = {"ABC-1": {"key": "ABC-11", "repo": "api", "why": pick.ONLY, "state": "ended",
                           "at": "2026-10-06T09:00:00Z", "error": "exited with status 1"}}
        files.write_json(starts.path(self.state), ended)
        claims.claim(self.state, "ABC-11", "a terminal", kit.clock())
        self.assertEqual(self.go(kit, "ABC-1"), (409, {"ok": False, "message": "You claimed it"}))
        self.assertEqual((starts.kept(self.state), self.acts.launched), (ended, []))

    def test_a_failed_start_on_a_subtask_that_left_to_do_starts_the_next_one(self):
        kit = self.kit([story(), sub("ABC-11", status="In Progress", category="indeterminate"), sub("ABC-12")],
                       repos=REPOS[:1])
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-11", "state": "failed",
                                                             "at": "2026-10-06T09:00:00Z", "error": "no clone"}})
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")

    def test_plan_s_start_never_resumes_the_new_subtask_waits_for_the_open_draft_pr(self):
        kit = self.kit([story(), sub("ABC-11", status="In Review", category="indeterminate"), sub("ABC-12")],
                       repos=REPOS[:1])
        ended = {"key": "ABC-11", "repo": "api", "why": pick.ONLY, "state": "ended", "byYou": True,
                 "at": "2026-10-06T09:00:00Z", "error": "You stopped it"}
        files.write_json(starts.path(self.state), {"ABC-1": ended})
        work.step(self.state, "ABC-11", "pr", kit.clock())
        status, _ = storystart.start(kit, self.state, lambda config: {}, self.acts, "ABC-1", auto="plan")
        self.assertEqual((status, self.acts.launched), (200, []), "you stopped it: yours to Resume")
        self.assertEqual(starts.kept(self.state)["ABC-1"], dict(ended, waiting=["ABC-12"], byPlan=["ABC-12"]))

    def test_a_subtask_someone_else_has_never_joins_the_line(self):
        kit = self.kit([story(), sub("ABC-11")], repos=REPOS[:1])
        files.write_json(read.path(self.state), dict(read.kept(self.state),
                                                     family=[dict(sub("ABC-12"), assignee="Ana Lopes")]))
        self.assertEqual(self.go(kit, "ABC-1"), (200, {"ok": True}))
        self.assertNotIn("waiting", starts.kept(self.state)["ABC-1"])

    def test_with_each_subtask_running_or_waiting_it_says_so(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-11", "state": "started",
                                                             "waiting": ["ABC-12"]}})
        self.assertEqual(self.go(kit, "ABC-1"),
                         (409, {"ok": False, "message": "PR Watch's session is on ABC-1 already"}))


class TheStorysButton(Setup):

    def buttons(self, found=None):
        return storystart.buttons(self.state, read.kept(self.state), found or {})

    def hold(self, record):
        files.write_json(starts.path(self.state), {"ABC-1": record})

    def test_start_while_a_subtask_is_fresh_resume_on_one_that_ended_none_while_each_runs_or_waits(self):
        self.kit([story(), sub("ABC-11"), sub("ABC-12"), row("ABC-8", parent=None)], repos=REPOS[:1])
        self.assertEqual(self.buttons(), {"ABC-1": START}, "a ticket of its own has the view's Start")
        self.hold({"key": "ABC-11", "state": "started", "waiting": ["ABC-12"]})
        self.assertEqual(self.buttons(), {"ABC-1": None})
        self.hold({"key": "ABC-11", "state": "started"})
        self.assertEqual(self.buttons(), {"ABC-1": START}, "ABC-12 is fresh: Start puts it in line")
        self.hold({"key": "ABC-11", "state": "ended", "waiting": ["ABC-12"]})
        self.assertEqual(self.buttons()["ABC-1"]["label"], "Resume")
        self.hold({"key": "ABC-11", "state": "failed"})
        self.assertEqual(self.buttons()["ABC-1"]["label"], "Start")

    def test_none_while_someone_is_on_the_story_or_on_each_subtask(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        self.assertEqual(self.buttons({"ABC-1": {"session": "notes"}}), {"ABC-1": None})
        self.assertEqual(self.buttons({"ABC-11": {"pr": {"repo": "api", "number": 5}}, "ABC-12": CLAIM}),
                         {"ABC-1": None})
        work.step(self.state, "ABC-12", "plan", kit.clock())
        self.assertEqual(self.buttons({"ABC-11": CLAIM}), {"ABC-1": None},
                         "ABC-11 claimed, ABC-12 worked on before: nothing fresh")

    def test_a_teammate_s_pr_on_the_story_keeps_its_start_its_claim_does_not(self):
        self.kit([story(), sub("ABC-11")], repos=REPOS[:1])
        teammate = {"teammate": {"repo": "api", "number": 9, "author": "ana"}}
        self.assertEqual(self.buttons({"ABC-1": teammate}), {"ABC-1": START}, "only its claim, session or WORK.md hold")
        self.assertEqual(self.buttons({"ABC-1": CLAIM}), {"ABC-1": None})

    def test_a_failed_start_on_a_subtask_that_left_to_do_gives_the_next_one_start(self):
        self.kit([story(), sub("ABC-11", status="In Progress", category="indeterminate"), sub("ABC-12")],
                 repos=REPOS[:1])
        self.hold({"key": "ABC-11", "state": "failed", "error": "no clone of api here"})
        self.assertEqual(self.buttons(), {"ABC-1": START})

    def test_start_on_a_subtask_left_at_plan_with_no_session(self):
        kit = self.kit([story(), sub("ABC-11", status="Done", category="done"),
                        sub("ABC-12", status="In Progress", category="indeterminate", dependsOn=["ABC-11"])],
                       repos=REPOS[:1])
        states.seen(self.state, states.STEP, "ABC-12", "plan", states.BY_SESSION)
        self.hold({"key": "ABC-11", "state": "ended"})
        self.assertEqual(self.buttons(), {"ABC-1": START})
        self.assertEqual(self.buttons({"ABC-12": CLAIM}), {"ABC-1": None}, "you claimed it")
        status, _ = storystart.start(kit, self.state, lambda config: {}, self.acts, "ABC-1")
        self.assertEqual((status, starts.kept(self.state)["ABC-1"]["key"], self.acts.launched),
                         (200, "ABC-12", [(self.state, "ABC-1")]))


class ThePress(Setup):

    def test_start_on_the_story_row_answers_with_its_subtasks_under_it(self):
        kit = self.kit([story(), sub("ABC-11"), sub("ABC-12")], repos=REPOS[:1])
        table = api.routes(kit, lambda config: {}, self.acts)
        status, got = table["POST", api.START]({"key": "ABC-1"}, self.state)
        head = got["answer"]["groups"][0]["rows"][0]
        self.assertEqual((status, got["ok"], head["key"], head["button"]), (200, True, "ABC-1", None))
        self.assertEqual([(one["key"], one["now"]["text"], one["button"]) for one in head["subtasks"]],
                         [("ABC-11", "PR Watch starts its session in api.", None), ("ABC-12", "it waits for ABC-11's PR.", None)])


if __name__ == "__main__":
    unittest.main()
