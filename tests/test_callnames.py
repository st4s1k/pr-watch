"""Every gh call is named and timed (bin/core/callnames.py, core/github.py): the check's Read GitHub step draws them."""
import os
import subprocess
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import callnames, github  # noqa: E402

DONE = subprocess.CompletedProcess([], 0, "{}", "")
RESET = subprocess.CompletedProcess([], 1, "", "read tcp: connection reset by peer")


class Names(unittest.TestCase):
    def test_each_call_gets_the_name_the_panel_shows(self):
        for args, name in ((["api", "graphql", "-f", "query=query { x }"], "GraphQL"),
                           (["pr", "list", "-R", "acme/api"], "PR list"),
                           (["api", "repos/acme/api/commits/main/check-runs?per_page=100"], "main branch CI"),
                           (["api", "repos/acme/api/branches/main", "--jq", "{sha: .commit.sha}"], "main branch"),
                           (["api", "repos/acme/api/compare/main...abc"], "compare"),
                           (["api", "users/lena"], "authors' names"),
                           (["api", "repos/acme/api/pulls/7/reviews?per_page=100"], "reviews"),
                           (["api", "repos/acme/api/issues/7/comments?per_page=100"], "comments"),
                           (["api", "repos/acme/api", "--jq", "{b: .default_branch}"], "repo"),
                           (["pr", "view", "7", "-R", "acme/api"], "PR"),
                           (["release", "list"], "release list"),
                           (["api", "repos/acme/api/pulls/7/comments?since=2026-10-20T09:00:00Z"], "api repos/acme/api/pulls/N/comments"),
                           (["api", "repos/acme/api/actions/runs/123/jobs"], "api repos/acme/api/actions/runs/N/jobs")):
            self.assertEqual(callnames.of(args), name, args)


class Recorded(unittest.TestCase):
    def setUp(self):
        for patch in (mock.patch.object(github, "sleep", lambda seconds: None),
                      mock.patch.object(github, "UNREACHED", {}), mock.patch.object(github, "KEPT", None),
                      mock.patch.object(github, "CALLS", None)):
            patch.start()
            self.addCleanup(patch.stop)
        self.addCleanup(lambda: setattr(github.RECORD, "calls", None))

    def test_a_call_is_logged_with_its_name_its_times_and_its_tries(self):
        mine = []
        github.record_into(mine)
        with mock.patch.object(github, "started", side_effect=[RESET, DONE]):
            github.gh_run("github.com", ["api", "repos/acme/api/commits/main/check-runs"])
        self.assertEqual([(call["name"], call["tries"]) for call in mine], [("main branch CI", 2)])
        self.assertLessEqual(mine[0]["start"], mine[0]["end"])
        self.assertRegex(mine[0]["start"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}\+00:00$")

    def test_a_call_that_fails_is_logged_too_and_a_thread_logs_into_its_own_list(self):
        mine, process = [], []
        github.record_into(mine)
        github.CALLS = process
        with mock.patch.object(github, "started", return_value=subprocess.CompletedProcess([], 1, "", "HTTP 404")):
            self.assertRaises(RuntimeError, github.gh_run, "github.com", ["pr", "list"])
        self.assertEqual(([call["tries"] for call in mine], process), ([1], []), "the thread's list, not the process's")
        github.record_into(None)
        with mock.patch.object(github, "started", return_value=DONE):
            github.gh_run("github.com", ["pr", "list"])
        self.assertEqual([call["name"] for call in process], ["PR list"])


if __name__ == "__main__":
    unittest.main()
