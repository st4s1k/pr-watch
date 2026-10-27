"""The sessions feature alone: every session PR Watch starts is named by its job, ticket, repo and PR from one table
(`fix-API-4951-team-repo-121`), a second one for the same job adds its round, and the name is read back into the job,
ticket, repo and PR; names from before stay readable until their sessions end. Seconds: no install, no tmux."""
import os
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
import typecheck  # noqa: E402
from sessions import api  # noqa: E402

REPOS = ("team-repo", "web", "team")


class Contract(unittest.TestCase):

    def test_it_gives_few_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))
                                and getattr(value, "__module__", "") == api.__name__),
                         ["for_pr", "give_back", "make", "new", "ours", "read", "reserved"],
                         "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("sessions")
        self.assertEqual(code, 0, said)


class Names(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)

    def test_two_sessions_never_share_a_name(self):
        new = lambda *args, **kept: api.new(self.state, *args, **kept)   # noqa: E731
        self.assertEqual(new("fix", "team-repo", 121, ticket="API-4951"), "fix-API-4951-team-repo-121")
        self.assertEqual(new("fix", "team-repo", 121, ticket="API-4951"), "fix-API-4951-team-repo-121-2",
                         "a fix session started again adds its round")
        self.assertEqual(new("fix", "team-repo", 121, ticket="API-4951"), "fix-API-4951-team-repo-121-3")
        self.assertEqual(new("fix", "team-repo", 120, ticket="API-4951"), "fix-API-4951-team-repo-120",
                         "another PR of the story has its own name")
        self.assertEqual(new("fix", "team-repo", 201), "fix-team-repo-201", "no ticket, no ticket part")
        self.assertEqual(new("plan", "Team.Repo", ticket="API-4951"), "plan-API-4951-team-repo",
                         "no PR, no PR part; the repo in lower case, nothing tmux refuses")
        self.assertEqual(new("plan", "team-repo", ticket="API-4951"), "plan-API-4951-team-repo-2")
        self.assertEqual(new("review", "web", 7), "review-web-7")

    def test_a_name_given_back_is_handed_out_again(self):
        new = lambda *args, **kept: api.new(self.state, *args, **kept)   # noqa: E731
        self.assertEqual(new("fix", "web", 12), "fix-web-12")
        second = new("fix", "web", 12)
        self.assertEqual(second, "fix-web-12-2")
        api.give_back(self.state, second)
        self.assertEqual(new("fix", "web", 12), "fix-web-12-2", "the start that failed gave its round back")
        api.give_back(self.state, "fix-web-99")
        self.assertEqual(new("fix", "web", 12), "fix-web-12-3", "a name never handed out is no fault")

    def test_a_name_reserved_for_a_start_that_raises_is_given_back(self):
        with api.reserved(self.state, "plan", "web", ticket="ABC-1") as name:
            self.assertEqual(name, "plan-ABC-1-web")
        with self.assertRaises(ValueError):
            with api.reserved(self.state, "plan", "web", ticket="ABC-1") as name:
                self.assertEqual(name, "plan-ABC-1-web-2")
                raise ValueError("the launch failed")
        self.assertEqual(api.new(self.state, "plan", "web", ticket="ABC-1"), "plan-ABC-1-web-2")

    def test_a_repo_ending_in_digits_never_gets_the_name_of_a_round(self):
        new = lambda *args, **kept: api.new(self.state, *args, **kept)   # noqa: E731
        self.assertEqual(new("fix", "web", 12), "fix-web-12")
        self.assertEqual(new("fix", "web", 12), "fix-web-12-2")
        self.assertEqual(new("fix", "web", 12), "fix-web-12-3")
        self.assertEqual(new("fix", "web-12", 3), "fix-web-12-3-2", "fix-web-12-3 is web's round 3")

    def test_a_name_is_made_in_one_place_from_its_parts(self):
        self.assertEqual(api.make("conflict", "Web", 5, ticket="abc-1"), "conflict-abc-1-web-5", "a key as given")
        self.assertEqual(api.make("check", "web", 5, round=2), "check-web-5-2")

    def test_read_gives_job_ticket_repo_pr_round(self):
        read = lambda name: api.read(name, REPOS)            # noqa: E731
        self.assertEqual(read("fix-API-4951-team-repo-121"), {"job": "fix", "ticket": "API-4951", "repo": "team-repo",
                                                              "pr": 121, "round": 1, "old": False})
        self.assertEqual(read("fix-API-4951-team-repo-121-2")["round"], 2)
        self.assertEqual(read("fix-team-repo-201"), {"job": "fix", "ticket": None, "repo": "team-repo", "pr": 201,
                                                     "round": 1, "old": False})
        self.assertEqual(read("fix-web-12-3")["pr"], 12)
        self.assertEqual(read("fix-web-12-3")["round"], 3)
        self.assertEqual(read("plan-API-4951-team-repo"), {"job": "plan", "ticket": "API-4951", "repo": "team-repo",
                                                           "pr": None, "round": 1, "old": False})
        self.assertEqual(read("build-API-4951-web-2")["round"], 2)
        self.assertEqual(api.read("review-API-4951-web-9"), {"job": "review", "ticket": "API-4951", "repo": None,
                                                              "pr": None, "round": 1, "old": False},
                         "without the repos only the job and the ticket")
        for name in ("fix-something", "fix", "plan-web", "build-", "other-web-3", "", None):
            self.assertIsNone(read(name), f"{name!r} is no job's name")

    def test_a_session_under_an_old_name_is_still_read(self):
        read = lambda name: api.read(name, REPOS)            # noqa: E731
        self.assertEqual(read("pr-watch+dev-team-repo-121"), {"job": "fix", "ticket": None, "repo": "team-repo",
                                                              "pr": 121, "round": 1, "old": True})
        self.assertEqual(read("pr-watch+dev-team-repo-API-4951"), {"job": "plan", "ticket": "API-4951",
                                                                   "repo": "team-repo", "pr": None, "round": 1,
                                                                   "old": True})
        self.assertEqual(read("pr-watch-web-15")["job"], "review")
        self.assertEqual(read("pr-watch-web-15")["pr"], 15)
        self.assertEqual(read("pr-watch-web-15-reopened")["pr"], 15)
        self.assertEqual(read("pr-watch+chat-abc")["job"], "chat")
        self.assertEqual(read("pr-watch-timer")["job"], "timer")
        self.assertEqual(read("pr-watch+mine-API-1")["job"], "mine")
        for name in ("pr-watch-bugs", "pr-watch-"):
            self.assertIsNone(read(name))

    def test_ours_tells_the_sessions_pr_watch_started_from_yours(self):
        for name in ("fix-API-4951-team-repo-121", "plan-API-4951-web", "review-web-7", "pr-watch+dev-web-12",
                     "pr-watch-web-12", "pr-watch+chat-x", "pr-watch-timer"):
            self.assertTrue(api.ours(name), name)
        for name in ("pr-watch-bugs", "fix-something", "pr-watch+mine-API-1", "my-session", "", None):
            self.assertFalse(api.ours(name), name)

    def test_for_pr_gives_the_newest_row_the_table_names_for_the_pr(self):
        rows = [{"tmux": "fix-API-4951-team-repo-120", "updated": 9}, {"tmux": "fix-API-4951-team-repo-121", "updated": 1},
                {"tmux": "fix-API-4951-team-repo-121-2", "updated": 5}, {"tmux": "plan-API-4951-team-repo", "updated": 8},
                {"tmux": "pr-watch+dev-team-repo-121", "updated": 3}, {"tmux": None, "updated": 99}]
        self.assertEqual(api.for_pr(rows, REPOS, "team-repo", 121), rows[2], "the newest of #121's fix sessions")
        self.assertEqual(api.for_pr(rows, REPOS, "team-repo", 120), rows[0])
        self.assertIsNone(api.for_pr(rows, REPOS, "team-repo", 122))
        self.assertEqual(api.for_pr(rows[3:], REPOS, "team-repo", 121), rows[4], "an old name is found until it ends")
        self.assertIsNone(api.for_pr(rows[3:4], REPOS, "team-repo", 121, jobs=("fix",)))


if __name__ == "__main__":
    unittest.main()
