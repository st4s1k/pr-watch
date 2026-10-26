"""bin/chatreadsctl.py: the GitHub reads behind the chat words (prs, pr-checks), on a fake gh."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import chatreadsctl  # noqa: E402
import prwatch  # noqa: E402

REPO = {"name": "api", "repo": "acme/api", "host": "github.com"}
FAILED = {"__typename": "CheckRun", "name": "unit-tests", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": True,
          "detailsUrl": "https://github.com/acme/api/actions/runs/1", "completedAt": "2026-10-26T10:00:00Z"}
PASSED = {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS", "isRequired": False,
          "detailsUrl": "https://github.com/acme/api/actions/runs/2", "completedAt": "2026-10-26T10:00:00Z"}
GRAPHQL = {"data": {"repository": {"pr7": {"commits": {"totalCount": 1, "nodes": [{"commit": {"statusCheckRollup": {
    "contexts": {"nodes": [FAILED, PASSED]}}}}]}}}}}


class Reads(unittest.TestCase):

    def gh(self, answers):
        calls = []

        def fake(host, *args, **kwargs):
            calls.append(args)
            return next(answer for words, answer in answers.items() if args[:len(words)] == words)
        patched = mock.patch.object(prwatch, "gh", fake)
        patched.start()
        self.addCleanup(patched.stop)
        return calls

    def test_the_open_prs_come_from_gh_pr_list(self):
        calls = self.gh({("pr", "list"): [{"number": 7, "title": "Fix", "author": {"login": "ana"}, "headRefName": "fix", "isDraft": False}]})
        self.assertEqual([pr["number"] for pr in chatreadsctl.Reads.open_prs(REPO)], [7])
        self.assertEqual(calls[0][:4], ("pr", "list", "-R", "acme/api"))

    def test_one_pr_and_its_failing_checks(self):
        calls = self.gh({("pr", "view"): {"number": 7, "title": "Fix", "state": "OPEN"}, ("api", "graphql"): GRAPHQL})
        self.assertEqual(chatreadsctl.Reads.pr(REPO, 7)["title"], "Fix")
        self.assertEqual(calls[0][:5], ("pr", "view", "7", "-R", "acme/api"))
        failing = chatreadsctl.Reads.failing(REPO, 7)
        self.assertEqual([(check["name"], check["required"]) for check in failing], [("unit-tests", True)])

    def test_my_tickets_own_search_the_teams_key_and_the_jql_quoting(self):
        self.assertEqual(chatreadsctl.Reads.project({"jira_team": "SHOP-Owls"}), "SHOP")
        self.assertIsNone(chatreadsctl.Reads.project({"jira_team": "Owls"}))
        self.assertEqual(chatreadsctl.Reads.quoted('a "b" \\ c'), '"a \\"b\\" \\\\ c"')
        host = mock.Mock()
        host.jira.call.return_value = {"issues": [{"key": "SHOP-1"}], "isLast": True}
        self.assertEqual([one["key"] for one in chatreadsctl.Reads.issues(host, "https://shop.example.test", "project = SHOP")], ["SHOP-1"])
        self.assertIn("assignee", host.jira.call.call_args[0][2]["fields"])


if __name__ == "__main__":
    unittest.main()
