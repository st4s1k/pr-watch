"""A ticket's session ends once its PR merged (mergedend.py, api.follow()): after the stay-open time of a review pass,
its window closes, its record is "ended" with why, and actions.log says so; while its PR is open, or merged only
minutes ago, both stay. On the test kit, with fake acts; seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, finish, groups, mergedend, pick, prs, read, start, starts, work  # noqa: E402
from test_flow import FakeFacts  # noqa: E402
from tickets.tests.startfixtures import REPOS, SITE, FakeActs, row  # noqa: E402

HELD = {"key": "ABC-11", "title": "ABC-11's title", "repo": "api", "why": pick.ONLY, "state": "started",
        "at": "2026-10-06T08:00:00Z", "session": "s-11", "tmux": "pr-watch+dev-api-ABC-11", "build": "x"}
OFF = {"tickets": {"finish_in_jira": False}}          # its session ends at the merge, as before Finish in Jira
LIST = ("pr", "list")                                  # the fake GitHub's answer to the merge look


def pr(state, merged=None):
    return {"number": 199, "state": state, "headRefName": "abc-11-void", "createdAt": "2026-10-06T08:30:00Z",
            **({"mergedAt": merged} if merged else {})}


class MergedEnds(unittest.TestCase):

    def follow(self, answer, config=None):
        kit = Kit(config={"jira_site": SITE, "repos": REPOS[:1], **OFF, **(config or {})}, answers={LIST: answer})
        self.addCleanup(kit.close)
        self.state, self.acts = kit.state_dir, FakeActs()
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE,
                                                 "rows": [row("ABC-11", "In Review", "indeterminate")]})
        files.write_json(starts.path(self.state), {"ABC-11": HELD})
        work.step(self.state, "ABC-11", "pr", kit.clock().replace(hour=8))
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts())
        return kit, starts.kept(self.state)["ABC-11"]

    def test_its_session_ends_once_its_pr_merged_past_the_stay_open_time(self):
        kit, kept = self.follow([pr("MERGED", "2026-10-06T09:00:00Z")])
        self.assertEqual(self.acts.closed, [("s-11", "its PR #199 merged")])
        self.assertEqual((kept["state"], kept["error"], kept["at"]),
                         ("ended", "its PR #199 merged", "2026-10-06T10:00:00Z"))
        self.assertNotIn(kept["state"], starts.RUNNING, "its record no longer runs")
        self.assertIn("ABC-11: PR #199 merged: PR Watch's session on it ended", kit.lines)

    def test_a_merged_session_waits_for_done_before_it_ends(self):
        kit, kept = self.follow([pr("MERGED", "2026-10-06T09:00:00Z")], {"tickets": {"finish_in_jira": True}})
        self.assertEqual((self.acts.closed, kept["state"]), ([], "started"), "it finishes the delivery first")
        self.assertEqual(len(self.acts.messages), 1, "and was told")
        work.step(self.state, "ABC-11", work.DONE, kit.clock())
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts())
        self.assertEqual(self.acts.closed, [("s-11", "its PR #199 merged")])
        self.assertEqual(starts.kept(self.state)["ABC-11"]["state"], "ended")

    def test_with_finish_off_it_ends_as_before(self):
        _, kept = self.follow([pr("MERGED", "2026-10-06T09:00:00Z")], {"tickets": {"finish_in_jira": False}})
        self.assertEqual((self.acts.closed, kept["state"]), ([("s-11", "its PR #199 merged")], "ended"))

    def test_its_pr_open_keeps_its_session_and_record(self):
        kit, kept = self.follow([pr("OPEN")])
        self.assertEqual(self.acts.closed, [])
        self.assertEqual(kept, HELD)
        self.assertFalse([line for line in kit.lines if "merged" in line])

    def test_merged_minutes_ago_it_stays_open_its_stay_open_time(self):
        _, kept = self.follow([pr("MERGED", "2026-10-06T09:45:00Z")])
        self.assertEqual((self.acts.closed, kept), ([], HELD), "30 minutes by default, as a review pass's")
        _, kept = self.follow([pr("MERGED", "2026-10-06T09:45:00Z")], {"auto_review": {"stay_open_minutes": 10}})
        self.assertEqual(kept["state"], "ended", "Settings' stay-open time")

    def test_one_with_waiting_subtasks_is_left_to_the_next_subtask(self):
        kit = Kit(config={"jira_site": SITE, "repos": REPOS[:1], **OFF},
                  answers={LIST: [pr("MERGED", "2026-10-06T09:00:00Z")]})
        self.addCleanup(kit.close)
        files.write_json(starts.path(kit.state_dir), {"ABC-1": dict(HELD, waiting=["ABC-12"])})
        work.step(kit.state_dir, "ABC-11", "pr", kit.clock().replace(hour=8))
        acts = FakeActs()
        mergedend.end(kit, kit.state_dir, acts)
        self.assertEqual(acts.closed, [], "subtasks.py ends it as the next one starts")

    def story(self, config=None, merged=("2026-10-06T09:00:00Z", "2026-10-06T09:10:00Z"), seen=True):
        """A story built as itself, its subtasks ABC-12 and ABC-13 merged (finish.json), their steps done and Done in
        Jira; with `seen`, one check of finish.py has seen the story delivered."""
        kit = Kit(config={"jira_site": SITE, "repos": REPOS[:1], **(config or {})})
        self.addCleanup(kit.close)
        self.state, self.acts = kit.state_dir, FakeActs()
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE, "rows": [
            row("ABC-1", "In Progress", "indeterminate"), row("ABC-12", "Closed", "done", subtask=True),
            row("ABC-13", "Closed", "done", subtask=True)]})
        files.write_json(starts.path(self.state), {"ABC-1": dict(HELD, key="ABC-1", subtasks=["ABC-12", "ABC-13"])})
        files.write_json(finish.path(self.state), {
            key: {"story": "ABC-1", "repo": "api", "since": "", "merged": {"number": number, "sha": "", "at": at}}
            for key, number, at in (("ABC-12", 1, merged[0]), ("ABC-13", 2, merged[1]))})
        for key in ("ABC-12", "ABC-13"):
            work.step(self.state, key, work.DONE, kit.clock().replace(hour=8))
        patch = mock.patch("core.clock.now", return_value=merged[1])   # the states' stamps are the last merge's
        patch.start()
        self.addCleanup(patch.stop)
        if seen:
            self.seen(kit)
        return kit

    def seen(self, kit):
        """One check of finish.py: a story whose subtasks are Done and merged or over is delivered."""
        finish.follow(kit, self.state, lambda config: {}, self.acts, prs.Reads(kit))

    def test_a_story_done_in_states_ends_delivered(self):
        """Its steps say it is done (finish.json "delivered"): no entry of its subtasks is needed to end it."""
        kit = self.story(seen=False)
        files.write_json(finish.path(self.state), {"ABC-1": {"story": "ABC-1", "repo": "api", "since": "", "delivered": {
            "merged": [4, 5], "closed": [6]}}})
        mergedend.end(kit, self.state, self.acts)
        self.assertEqual(self.acts.closed, [("s-11", "its PRs #4, #5 merged")])
        self.assertTrue(starts.kept(self.state)["ABC-1"]["delivered"])

    def test_a_story_whose_subtask_prs_all_merged_ends_and_leaves_my_prs(self):
        kit = self.story()
        mergedend.end(kit, self.state, self.acts)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual(self.acts.closed, [("s-11", "its PRs #1, #2 merged")])
        self.assertEqual((kept["state"], kept["error"], kept.get("delivered")), ("ended", "its PRs #1, #2 merged", True))
        self.assertIn("ABC-1: PRs #1, #2 merged: PR Watch's session on it ended", kit.lines)
        self.assertNotIn("ABC-1", api.started(self.state))
        self.assertNotIn("ABC-1", groups.groups(read.kept(self.state), api.started(self.state), [], SITE))

    def test_a_story_ends_after_follow_dropped_its_subtasks_entries_at_done(self):
        """Finish in Jira on (the default): `step <SUBTASK> done` drops its finish.json entry, so the story reads the ledger."""
        kit = self.story({"tickets": {"finish_in_jira": True}})
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts())
        self.assertEqual(list(finish.kept(self.state)), ["ABC-1"], "follow dropped both subtasks' entries")
        self.assertEqual((self.acts.closed, starts.kept(self.state)["ABC-1"]["state"]),
                         ([("s-11", "its PRs #1, #2 merged")], "ended"))

    def test_a_story_with_an_open_question_or_a_delivery_owed_keeps_its_session(self):
        kit = self.story()
        work.ask(self.state, "ABC-12", "Which one?", kit.clock())
        mergedend.end(kit, self.state, self.acts)
        self.assertEqual((self.acts.closed, starts.kept(self.state)["ABC-1"]["state"]), ([], "started"), "it asks")
        kit = self.story({"tickets": {"finish_in_jira": True}}, seen=False)
        work.step(self.state, "ABC-13", "pr", kit.clock())    # its session has not said done after the merge
        self.seen(kit)
        mergedend.end(kit, self.state, self.acts)
        self.assertEqual((self.acts.closed, starts.kept(self.state)["ABC-1"]["state"]), ([], "started"), "it owes")
        self.assertTrue(finish.owed(start.config_of(kit, self.state), self.state, "ABC-13"))


if __name__ == "__main__":
    unittest.main()
