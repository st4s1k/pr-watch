"""After its PR merges, PR Watch's session on the ticket finishes the delivery (finish.py, api.follow()): it is told
"merged" once, a session that ended is started again for it, the next subtask's session is told of the one before,
the switch Finish in Jira ends it all, `step <KEY> done` drops it, and two hours without it is one error. On the test
kit, with fake acts; seconds."""
import json
import os
import shutil
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, finish, flow, movepoints, pick, prs, read, start, starts, work  # noqa: E402
from test_flow import FakeFacts  # noqa: E402
from tickets.tests.startfixtures import REPOS, SITE, FakeActs, refs, row  # noqa: E402

HELD = {"key": "ABC-11", "title": "ABC-11's title", "repo": "api", "why": pick.ONLY, "state": "started",
        "at": "2026-10-06T08:00:00Z", "session": "s-11", "tmux": "pr-watch+dev-api-ABC-11", "build": "x"}
LIST = ("pr", "list")                                  # the fake GitHub's answer to the merge look


def pr(state, number=199, branch="abc-11-void", merged=None):
    return {"number": number, "state": state, "headRefName": branch, "createdAt": "2026-10-06T08:30:00Z",
            **({"mergedAt": merged} if merged else {})}


MERGED = pr("MERGED", merged="2026-10-06T09:59:00Z")   # merged a minute ago: the session still stays open


class Finish(unittest.TestCase):

    def setup(self, answer, record=HELD, config=None, step="pr", rows=None, story="ABC-11"):
        """A kit with the story's `record` and ticket ABC-11 at `step`; GitHub answers `answer` to the PR look."""
        self.kit = Kit(config={"jira_site": SITE, "repos": REPOS[:1], **(config or {})}, answers={LIST: answer, ("api", "graphql"): refs()})
        self.addCleanup(self.kit.close)
        self.state, self.acts = self.kit.state_dir, FakeActs()
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE,
                                                 "rows": rows or [row("ABC-11", "In Review", "indeterminate")]})
        files.write_json(starts.path(self.state), {story: record})
        work.step(self.state, "ABC-11", step, self.kit.clock().replace(hour=8))

    def check(self, answer=None):
        """One check of the watcher, GitHub now answering `answer`."""
        if answer is not None:
            self.kit.github.answers[LIST] = answer
        api.follow(self.kit, self.state, lambda config: {}, self.acts, FakeFacts())

    def owed(self):
        return finish.owed(self.kit.config(), self.state, "ABC-11")

    def test_a_merge_tells_the_running_session_once(self):
        self.setup([MERGED])
        self.check()
        self.assertEqual(len(self.acts.messages), 1)
        session, text = self.acts.messages[0]
        self.assertEqual(session, "s-11")
        self.assertIn("ABC-11's PR #199 merged", text)
        self.assertIn("After the merge", text)
        self.assertIn("step ABC-11 done", text)
        self.assertEqual(self.acts.marks, ["merged-ABC-11"])
        self.assertIn("ABC-11: PR #199 merged: its session was told to finish the delivery", self.kit.lines)
        self.assertTrue(self.owed(), "the session owes `done`")
        self.check()
        self.assertEqual(len(self.acts.messages), 1, "told once, not at each check")
        self.assertEqual(self.acts.closed, [], "its window stays while the delivery is not done")
        self.assertEqual(starts.kept(self.state)["ABC-11"]["state"], "started")

    def test_an_ended_session_is_started_again_once_then_told(self):
        self.setup([pr("OPEN")], record=dict(HELD, state="started"))
        self.check()
        self.assertFalse(self.owed(), "open: nothing owed yet")
        files.write_json(starts.path(self.state), {"ABC-11": dict(HELD, state="ended", error="its window ended")})
        self.check([MERGED])
        again = starts.kept(self.state)["ABC-11"]
        self.assertEqual((again["state"], again.get("auto")), ("starting", start.FINISH))
        self.assertEqual(self.acts.launched, [(self.state, "ABC-11")])
        self.assertIn("ABC-11: Finish after the merge on My tickets: PR Watch starts its session in api (%s)"
                      % pick.ONLY, self.kit.lines)
        self.assertEqual(self.acts.messages, [], "told once it runs")
        files.write_json(starts.path(self.state), {"ABC-11": dict(again, state="started", session="s-new")})
        self.check()
        self.assertEqual([one[0] for one in self.acts.messages], ["s-new"])
        files.write_json(starts.path(self.state), {"ABC-11": dict(again, state="ended", error="crashed")})
        self.check()
        self.assertEqual(len(self.acts.launched), 1, "started again once")

    def test_a_session_on_the_next_subtask_is_told_of_the_one_before(self):
        """The story's session moved on to ABC-12 (its record's key): it is told that ABC-11's PR merged."""
        rows = [row("ABC-11", "In Review", "indeterminate", subtask=True),
                row("ABC-12", "In Progress", "indeterminate", subtask=True)]
        self.setup([pr("OPEN")], rows=rows, story="ABC-1")
        self.check()
        files.write_json(starts.path(self.state), {"ABC-1": dict(HELD, key="ABC-12", session="s-12")})
        self.check([MERGED])
        self.assertEqual([one[0] for one in self.acts.messages], ["s-12"], self.kit.lines)
        self.assertIn("ABC-11's PR #199 merged", self.acts.messages[0][1])

    def test_the_ticket_that_merged_is_kept_when_the_story_moves_on_to_the_next(self):
        """Seen open, then the next subtask takes the story's session: its delivery is still owed and told."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Review", "indeterminate", subtask=True),
                row("ABC-12", subtask=True)]
        self.setup([pr("OPEN")], dict(HELD, waiting=["ABC-12"]), rows=rows, story="ABC-1")
        self.check()
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")
        self.assertIn("ABC-11", finish.kept(self.state), "owed without any hand-written file")
        self.check([MERGED])
        files.write_json(starts.path(self.state), {"ABC-1": dict(HELD, key="ABC-12", session="s-12")})
        self.check()
        self.assertEqual([one[0] for one in self.acts.messages], ["s-12"])

    def test_a_merge_first_seen_holds_the_next_subtask_back_till_done(self):
        self.setup([MERGED], dict(HELD, waiting=["ABC-12"]), rows=[
            row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Review", "indeterminate", subtask=True),
            row("ABC-12", subtask=True)], story="ABC-1")
        self.check()
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-11")
        self.assertEqual(self.acts.closed, [])
        work.step(self.state, "ABC-11", work.DONE, self.kit.clock())
        self.check()
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")

    def test_a_story_built_as_itself_owes_each_subtask_at_step_pr(self):
        """One session builds ABC-1 and its subtasks: a merged subtask PR tells that session, the story owes nothing."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Review", "indeterminate", subtask=True),
                row("ABC-12", subtask=True)]
        self.setup([MERGED], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11", "ABC-12"]), rows=rows,
                   story="ABC-1")
        self.check()
        self.assertEqual(list(finish.kept(self.state)), ["ABC-11"], "the story's own key owes nothing")
        self.assertEqual(finish.kept(self.state)["ABC-11"]["story"], "ABC-1")
        self.assertEqual([one[0] for one in self.acts.messages], ["s-1"])
        self.assertIn("ABC-11's PR #199 merged", self.acts.messages[0][1])
        self.assertEqual(self.acts.marks, ["merged-ABC-11"])
        self.check()
        self.assertEqual(len(self.acts.messages), 1, "told once")

    def test_a_session_that_cannot_be_reached_is_one_error_two_hours_after_the_merge(self):
        self.setup([MERGED], dict(HELD, state="ended", byYou=True, error="you pressed Stop"))
        self.check()
        self.assertEqual((self.acts.messages, self.acts.launched), ([], []))
        self.assertTrue(self.owed())
        self.kit.clock.move(minutes=125)
        self.check()
        self.assertFalse(self.owed())
        self.assertEqual(len([one for one in self.kit.reported if "did not finish the delivery" in str(one)]), 1)

    def test_a_closed_pr_is_given_up_with_no_further_look(self):
        self.setup([pr("CLOSED")])
        self.check()
        self.assertFalse(finish.kept(self.state)["ABC-11"].get("merged"))
        self.assertTrue(finish.kept(self.state)["ABC-11"]["over"])
        before = len(self.kit.github.calls)
        finish.follow(self.kit, self.state, lambda config: {}, self.acts, prs.Reads(self.kit))
        self.assertEqual(len(self.kit.github.calls), before, "not asked again")

    def test_switch_off_tells_nothing(self):
        quiet = {"jira_moves": {point: {"status": "—"} for point in ("start", "pr", "merge", "story")}}   # Jira moves are test_move.py's
        self.setup([MERGED], config={"tickets": {flow.FINISH: False, **quiet}})
        self.check()
        self.assertEqual((self.acts.messages, self.acts.launched), ([], []))
        self.assertFalse(self.owed())
        self.assertEqual(finish.kept(self.state)["ABC-11"]["merged"]["number"], 199, "the merge is seen: Jira moves follow it")
        self.assertTrue(finish.kept(self.state)["ABC-11"]["over"], "seen, never finished: not told when the switch comes on")
        self.kit.settings_now["tickets"] = quiet
        self.check()
        reports = [one[1][2] for one in self.kit.reported if one[0] == "report"]
        self.assertEqual((self.acts.messages, reports), ([], []), "no late word for a merge before the switch")

    def test_a_subtask_with_no_steps_of_its_own_is_owed_and_done_is_accepted_after_its_merge(self):
        """Seen on API-4814: the story's session said its steps under the story's key; the subtask's PR merged, and
        `step <SUBTASK> done` was refused for want of a first step."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Review", "indeterminate", subtask=True)]
        self.setup([MERGED], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11"]), rows=rows, story="ABC-1")
        shutil.rmtree(work.folder(self.state, "ABC-11"))
        work.step(self.state, "ABC-1", "pr", self.kit.clock().replace(hour=8))
        self.check()
        self.assertEqual(finish.kept(self.state)["ABC-11"]["story"], "ABC-1")
        self.assertTrue(self.owed(), "owed with no step of its own")
        self.assertEqual([one[0] for one in self.acts.messages], ["s-1"])
        said = api.step(self.state, "ABC-11", work.DONE, self.kit.clock())
        self.assertEqual(said["step"], work.DONE)

    def test_a_story_whose_subtasks_all_merged_is_finished_too_and_done_is_accepted(self):
        """Seen on API-4664: every subtask PR merged, the story key stayed in "pr" and `step <STORY> done` was refused."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Review", "indeterminate", subtask=True),
                row("ABC-12", "In Review", "indeterminate", subtask=True)]
        self.setup([MERGED], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11", "ABC-12"]), rows=rows,
                   story="ABC-1")
        work.step(self.state, "ABC-1", "pr", self.kit.clock().replace(hour=8))
        work.step(self.state, "ABC-12", "pr", self.kit.clock().replace(hour=8))
        self.check()
        self.assertNotIn("ABC-1", finish.kept(self.state), "ABC-12's PR is not merged yet: the story stays in pr")
        self.kit.github.answers[LIST] = [MERGED, pr("MERGED", 200, "abc-12-x", "2026-10-06T09:59:00Z")]
        self.check()
        self.check()
        entry = finish.kept(self.state)["ABC-1"]
        self.assertEqual((entry["story"], entry["merged"]["number"]), ("ABC-1", 200))
        self.assertEqual(api.step(self.state, "ABC-1", work.DONE, self.kit.clock())["step"], work.DONE)

    def test_a_story_with_its_own_pr_entry_gets_the_merge_of_its_last_subtask(self):
        """Seen on API-4664: the story's own PR step gave it an entry (no merge), so its last-subtask move never came."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Review", "indeterminate", subtask=True),
                row("ABC-12", "In Review", "indeterminate", subtask=True)]
        self.setup([MERGED], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11", "ABC-12"]), rows=rows,
                   story="ABC-1")
        work.step(self.state, "ABC-1", "pr", self.kit.clock().replace(hour=8))
        work.step(self.state, "ABC-12", "pr", self.kit.clock().replace(hour=8))
        files.write_json(finish.path(self.state), {"ABC-1": {"story": "ABC-1", "repo": "api", "since": "2026-10-06T07:00:00Z"}})
        self.kit.github.answers[LIST] = [MERGED, pr("MERGED", 200, "abc-12-x", "2026-10-06T09:59:00Z")]
        self.check()
        self.check()
        entry = finish.kept(self.state)["ABC-1"]
        self.assertEqual((entry["merged"]["number"], entry["since"]), (200, "2026-10-06T07:00:00Z"))
        self.assertIn(("ABC-1", "story", movepoints.OWN), movepoints.found(self.state, set()))

    def test_a_subtask_with_no_step_whose_pr_opened_before_the_storys_last_pr_step_is_found_merged(self):
        """Seen on API-4814: its steps ran under the story's key, the story said `step pr` again after the PR opened."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Review", "indeterminate", subtask=True)]
        self.setup([MERGED], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11"]), rows=rows, story="ABC-1")
        shutil.rmtree(work.folder(self.state, "ABC-11"))
        work.step(self.state, "ABC-1", "pr", self.kit.clock().replace(hour=9, minute=50))   # the PR opened at 08:30
        self.check()
        self.assertEqual(finish.kept(self.state)["ABC-11"]["merged"]["number"], 199)

    def test_a_left_subtask_whose_pr_merged_gets_an_entry_with_its_number_and_is_never_told(self):
        """Seen on API-4819: stopped as reassigned, its PR merged that night; the story's count and end need the merge."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Progress", "indeterminate", subtask=True)]
        self.setup([MERGED], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11"]), rows=rows, story="ABC-1",
                   step="build")
        work.stop(self.state, "ABC-11", "reassigned", self.kit.clock())
        self.check()
        entry = finish.kept(self.state)["ABC-11"]
        self.assertEqual((entry["pr"], entry["over"], entry.get("merged")), (199, True, None))
        self.assertEqual((self.acts.messages, self.acts.marks), ([], []), "the story's session owes nothing for it")
        self.assertEqual(finish.number(entry), 199)
        self.assertEqual([one for one in movepoints.found(self.state, set()) if one[0] == "ABC-11"], [],
                         "a read back moves nothing in Jira")

    def test_a_subtask_that_opens_its_own_pr_after_a_read_back_is_followed_again(self):
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "In Progress", "indeterminate", subtask=True)]
        self.setup([], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11"]), rows=rows, story="ABC-1",
                   step="build")
        work.stop(self.state, "ABC-11", "reassigned", self.kit.clock())
        self.check()
        self.assertTrue(finish.kept(self.state)["ABC-11"]["over"], "read back: no PR")
        work.step(self.state, "ABC-11", "pr", self.kit.clock().replace(hour=8))
        self.check([MERGED])
        self.assertEqual(finish.kept(self.state)["ABC-11"]["merged"]["number"], 199)

    def test_a_subtask_done_in_jira_with_no_pr_is_over(self):
        """Seen on API-4820: closed in Jira as covered by another ticket, no PR; its step stayed `plan`."""
        rows = [row("ABC-1", parent="EPIC-1"), row("ABC-11", "Closed", "done", subtask=True)]
        self.setup([], dict(HELD, key="ABC-1", session="s-1", subtasks=["ABC-11"]), rows=rows, story="ABC-1",
                   step="plan")
        self.check()
        entry = finish.kept(self.state)["ABC-11"]
        self.assertEqual((entry["over"], entry.get("pr"), entry.get("merged")), (True, None, None))
        self.assertEqual(self.acts.messages, [])
        self.assertEqual([one for one in movepoints.found(self.state, set()) if one[1] == "pr"], [], "no PR opened")

    def test_done_drops_the_entry(self):
        self.setup([MERGED])
        self.check()
        work.step(self.state, "ABC-11", work.DONE, self.kit.clock())
        self.check()
        self.assertFalse(self.owed())
        self.assertEqual(len(self.acts.messages), 1)
        self.assertNotIn("ABC-11", files.read_json(finish.path(self.state)))

    def test_no_done_after_two_hours_is_one_error(self):
        self.setup([MERGED])
        self.check()
        self.kit.clock.move(minutes=125)
        self.check()
        self.check()
        errors = [one for one in self.kit.reported if "did not finish the delivery" in json.dumps(one, default=str)]
        self.assertEqual(len(errors), 1, self.kit.reported)
        self.assertIn("ABC-11: its session did not finish the delivery after PR #199 merged", errors[0][1][2])
        self.assertFalse(self.owed(), "given up: the session ends as before")
        self.assertTrue(finish.kept(self.state)["ABC-11"]["over"])
        self.assertEqual(starts.kept(self.state)["ABC-11"]["state"], "ended")

    def test_a_merge_from_before_it_was_on_is_not_finished(self):
        old = pr("MERGED", merged="2026-10-03T09:00:00Z")
        self.setup([old])
        self.check()
        self.assertEqual((self.acts.messages, self.acts.launched, self.owed()), ([], [], False))


if __name__ == "__main__":
    unittest.main()
