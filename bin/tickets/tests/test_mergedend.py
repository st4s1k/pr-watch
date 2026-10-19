"""A ticket's session ends once its PR merged (mergedend.py, api.follow()): after the stay-open time of a review pass,
its window closes, its record is "ended" with why, and actions.log says so; while its PR is open, or merged only
minutes ago, both stay. On the test kit, with fake acts; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, mergedend, pick, read, starts, work  # noqa: E402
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


if __name__ == "__main__":
    unittest.main()
