"""Before the push, whether the ticket is still yours (left.py, api.before_push()): reassigned, unassigned, moved to
Done, or out of the active sprint it was in at its start stop PR Watch's session, with why kept for the row and one
line in actions.log; still yours, a sprint it was never in, or a sprint that rolled over to the next active one go
on. A subtask that was not yours when its story's session began on it (its start's "theirs") is not reassigned: the
story's assignee is asked; Done still stops it. A Jira that does not answer, or no login: the kept read decides. On
the test kit, with a fake Jira; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files, jira  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, fields, left, move, read, search, starts, work  # noqa: E402

SITE = "https://acme.atlassian.net"
SPRINT = "customfield_10020"
ME = {"accountId": "me-1", "displayName": "Me"}
S42 = {"id": 42, "name": "Sprint 42", "state": "active"}
S43 = {"id": 43, "name": "Sprint 43", "state": "active"}


def issue(assignee=ME, category="indeterminate", status="In Progress", sprints=(S42,)):
    return {"fields": {"assignee": assignee, "status": {"name": status, "statusCategory": {"key": category}},
                       SPRINT: list(sprints)}}


class Setup(unittest.TestCase):

    def kit(self, answer, record=None):
        answers = {fields.FIELDS: [{"id": SPRINT, "schema": {"custom": fields.SPRINT}}], move.issue("ABC-8"): answer,
                   left.ME: ME}
        self.jira = fakes.Jira(answers)
        kit = Kit(config={"jira_site": SITE}, jira=self.jira)
        self.addCleanup(kit.close)
        self.state = kit.state_dir
        files.write_json(starts.path(self.state), {"ABC-8": dict({"key": "ABC-8", "state": "started"}, **(record or {}))})
        return kit

    def why(self, kit):
        return left.why(kit, dict(kit.config(), state_dir=self.state), self.state, "ABC-8",
                        starts.kept(self.state)["ABC-8"])


class Jira(Setup):

    def test_still_yours_goes_on(self):
        self.assertEqual(self.why(self.kit(issue(), {"sprint": "Sprint 42"})), "")
        self.assertEqual(self.why(self.kit(issue(sprints=(dict(S42, state="closed"), S43)), {"sprint": "Sprint 42"})),
                         "", "its sprint ended and it rolled over to the next active one")
        self.assertEqual(self.why(self.kit(issue(sprints=()))), "", "it was in no active sprint at its start")

    def test_reassigned_unassigned_done_or_out_of_its_sprint_left_you(self):
        cases = [(issue({"accountId": "ana-2", "displayName": "Ana Lee"}), "reassigned to Ana Lee"),
                 (issue({"accountId": "ana-2"}), "reassigned"), (issue(None), "unassigned"),
                 (issue(category="done", status="Closed"), "moved to Closed"),
                 (issue(sprints=(dict(S43, state="future"),)), "out of Sprint 42"),
                 (issue(sprints=()), "out of Sprint 42")]
        for answer, said in cases:
            self.assertEqual(self.why(self.kit(answer, {"sprint": "Sprint 42"})), said, said)

    def test_in_testing_with_a_tester_it_is_still_yours_in_to_do_with_a_teammate_it_is_theirs(self):
        tester = {"accountId": "tom-3", "displayName": "Tom Tester"}
        self.assertEqual(self.why(self.kit(issue(tester, status="In Testing"))), "", "a tester has it: still yours")
        self.assertEqual(self.why(self.kit(issue(tester, status="Ready for QA"))), "")
        self.assertEqual(self.why(self.kit(issue(tester, category="new", status="To Do"))),
                         "reassigned to Tom Tester")
        kit = self.kit(issue(tester, status="Verify"))
        self.assertEqual(self.why(kit), "reassigned to Tom Tester")
        kit.settings_now["tickets"] = {"testing_statuses": "Verify"}
        self.assertEqual(self.why(kit), "", "a status named in Settings counts as testing")

    def test_it_asks_jira_for_the_ticket_and_who_you_are(self):
        kit = self.kit(issue())
        self.why(kit)
        asked = [path for _, path, _ in self.jira.calls]
        self.assertIn(f"{move.issue('ABC-8')}?fields=assignee,status,{SPRINT}", asked)
        self.assertIn(left.ME, asked)


class KeptRead(Setup):

    def test_jira_down_or_no_login_the_kept_read_decides(self):
        kit = self.kit(jira.Failed(502, "bad gateway"), {"sprint": "Sprint 42"})
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "sprints": True, "rows": [
            {"key": "ABC-8", "sprint": {"name": "Sprint 43", "state": "future"}}]})
        self.assertEqual(self.why(kit), "out of Sprint 42")
        self.jira.signed = None
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "rows": []})
        self.assertEqual(self.why(kit), left.GONE, "no longer among your open tickets")
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "failedAt": "y", "rows": []})
        self.assertEqual(self.why(kit), "", "a read that failed tells nothing: it goes on")

    def test_a_done_ticket_in_the_kept_read_left_you(self):
        kit = self.kit(jira.Failed(502, "bad gateway"), {"sprint": "Sprint 42"})
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "sprints": True, "rows": [
            {"key": "ABC-8", "status": "Closed", "category": "done",
             "sprint": {"name": "Sprint 42", "state": "active"}}]})
        self.assertEqual(self.why(kit), "moved to Closed", "the read holds Done tickets: one is left, not yours")


class BeforePush(Setup):

    def test_a_ticket_that_left_you_raises_left_keeps_why_and_logs_it(self):
        kit = self.kit(issue(category="done", status="Done"))
        work.step(self.state, "ABC-8", "test", kit.clock())
        with self.assertRaises(api.Left) as raised:
            api.before_push(kit, self.state, "ABC-8")
        self.assertEqual((raised.exception.key, raised.exception.why), ("ABC-8", "moved to Done"))
        kept = work.record(self.state, "ABC-8")
        self.assertEqual((kept["step"], kept["stopped"], kept["stoppedAt"]), ("test", "moved to Done", kit.clock.stamp()))
        self.assertEqual(kit.lines, ["ABC-8: PR Watch's session stopped before the push: moved to Done. Its branch, "
                                     "worktree and plan stay"])
        work.step(self.state, "ABC-8", "pr", kit.clock())
        self.assertNotIn("stopped", work.record(self.state, "ABC-8"), "a next step clears it")

    def test_a_subtask_is_checked_against_its_story_s_start(self):
        kit = self.kit(issue(sprints=()))
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-8", "state": "started", "sprint": "Sprint 42"}})
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "rows": [
            {"key": "ABC-8", "subtask": True, "parent": {"key": "ABC-1"}}]})
        with self.assertRaises(api.Left) as raised:
            api.before_push(kit, self.state, "ABC-8")
        self.assertEqual(raised.exception.why, "out of Sprint 42", "the start kept under its story")

    def test_still_yours_raises_nothing_and_a_wrong_key_is_refused(self):
        kit = self.kit(issue())
        api.before_push(kit, self.state, "ABC-8")
        self.assertEqual(kit.lines, [])
        with self.assertRaises(ValueError):
            api.before_push(kit, self.state, "../ABC-8")


class Theirs(unittest.TestCase):
    """A subtask an infra owner keeps (the start's "theirs"), pushed by its story's session built as itself."""

    def kit(self, subtask, story, theirs=("ABC-8",)):
        answers = {fields.FIELDS: [{"id": SPRINT, "schema": {"custom": fields.SPRINT}}], left.ME: ME,
                   search.SEARCH: {"issues": [dict(subtask, key="ABC-8"), dict(story, key="ABC-1")]},
                   move.issue("ABC-8"): subtask}
        self.jira = fakes.Jira(answers)
        kit = Kit(config={"jira_site": SITE}, jira=self.jira)
        self.addCleanup(kit.close)
        self.state = kit.state_dir
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-1", "state": "started", "subtasks": ["ABC-8"],
                                                             "theirs": list(theirs)}})
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "rows": [{"key": "ABC-1"}], "family": [
            {"key": "ABC-8", "subtask": True, "parent": {"key": "ABC-1"}}]})
        return kit

    def test_its_owner_keeps_it_and_the_story_is_yours_it_goes_on_in_two_reads(self):
        kit = self.kit(issue({"accountId": "ops-3", "displayName": "Ops Owner"}), issue())
        api.before_push(kit, self.state, "ABC-8")
        self.assertEqual(kit.lines, [])
        self.assertEqual([path for _, path, _ in self.jira.calls if path != fields.FIELDS], [search.SEARCH, left.ME])
        self.assertEqual(self.jira.calls[-2][2]["jql"], "key in (ABC-8, ABC-1)")

    def test_done_or_its_story_reassigned_still_stops_it(self):
        owner = {"accountId": "ops-3", "displayName": "Ops Owner"}
        for subtask, story, said in [(issue(owner, category="done", status="Done"), issue(), "moved to Done"),
                                     (issue(owner), issue({"accountId": "ana-2", "displayName": "Ana Lee"}),
                                      "reassigned to Ana Lee")]:
            kit = self.kit(subtask, story)
            with self.assertRaises(api.Left) as raised:
                api.before_push(kit, self.state, "ABC-8")
            self.assertEqual(raised.exception.why, said, said)

    def test_one_yours_at_the_start_and_reassigned_since_still_stops(self):
        kit = self.kit(issue({"accountId": "ana-2", "displayName": "Ana Lee"}), issue(), theirs=())
        with self.assertRaises(api.Left) as raised:
            api.before_push(kit, self.state, "ABC-8")
        self.assertEqual(raised.exception.why, "reassigned to Ana Lee")

    def test_jira_down_the_kept_read_asks_for_the_story(self):
        kit = self.kit(issue(), issue())
        self.jira.signed = None
        self.assertEqual(left.why(kit, dict(kit.config(), state_dir=self.state), self.state, "ABC-8", {}, "ABC-1"), "")
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "rows": [], "family": [
            {"key": "ABC-8", "subtask": True, "parent": {"key": "ABC-1"}}]})
        self.assertEqual(left.why(kit, dict(kit.config(), state_dir=self.state), self.state, "ABC-8", {}, "ABC-1"),
                         left.GONE, "the story is no longer yours")
        files.write_json(read.path(self.state), {"at": "x", "site": SITE, "rows": [{"key": "ABC-1"}], "family": [
            {"key": "ABC-8", "status": "Done", "category": "done"}]})
        self.assertEqual(left.why(kit, dict(kit.config(), state_dir=self.state), self.state, "ABC-8", {}, "ABC-1"),
                         "moved to Done")

    def test_the_subtasks_not_yours_by_the_kept_read(self):
        self.kit(issue(), issue())
        self.assertEqual(left.not_yours(self.state, ["ABC-1", "ABC-8"]), ["ABC-8"])
        files.write_json(read.path(self.state), {"at": "x", "failedAt": "y", "rows": []})
        self.assertIsNone(left.not_yours(self.state, ["ABC-8"]), "a failed read tells nothing")


if __name__ == "__main__":
    unittest.main()
