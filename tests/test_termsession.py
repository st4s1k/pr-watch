"""Which session Open terminal opens (dashboard/termsession.py), the part a ticket's card adds: a request names a PR or
a ticket, in words for its messages; a ticket whose session PR Watch does not run has nothing to open, and says how to
start it again; one whose window runs opens it, under its story. With "mine", the session Start in my session opened,
while its window runs. A key that is no Jira key is refused. A temporary state folder, tmux swapped out; seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "dashboard"))
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
from core import files  # noqa: E402
import termsession  # noqa: E402
from tickets import mysession, starts  # noqa: E402


class TicketsSession(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-termsession-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": []}

    def test_a_request_names_a_pr_or_a_ticket(self):
        self.assertEqual(termsession.label({"repo": "api", "pr": 12}), "api #12")
        self.assertEqual(termsession.label({"repo": "API-7", "pr": None, "ticket": "API-7"}), "API-7",
                         "a ticket's card sends its key as both")
        for request in ({"repo": "api"}, {"repo": "api", "pr": "x"}, {}):
            with self.subTest(request=request), self.assertRaisesRegex(ValueError, "^which PR\\?$"):
                termsession.label(request)
        with self.assertRaises(ValueError):
            termsession.label({"ticket": "../API-7"})

    def test_a_ticket_whose_window_runs_opens_it_never_reopened(self):
        window = "pr-watch+dev-api-ABC-1"
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-7", "state": "started", "tmux": window,
                                                              "session": "s1"}})
        files.write_json(os.path.join(self.state, "tickets", "read.json"), {"rows": [
            {"key": "ABC-7", "subtask": True, "parent": {"key": "ABC-1", "title": "The story"}}]})
        with mock.patch.object(background, "alive", lambda name: name == window), \
                mock.patch.object(background, "attach_command", lambda name: f"attach {name}"):
            got = termsession.chosen(self.config, {"ticket": "ABC-7", "repo": "ABC-7", "pr": None}, None, None)
        self.assertEqual(got, ({"name": window, "session": "s1", "attach": f"attach {window}"}, False,
                               {"name": window, "session": "s1", "attach": f"attach {window}"}, ""),
                         "the subtask's session, under its story; no note: no PR head to compare")

    def test_a_ticket_whose_session_does_not_run_has_nothing_to_open(self):
        for kept in ({}, {"API-7": {"key": "API-7", "state": "ended", "tmux": "pr-watch+dev-api-API-7", "session": "s1"}},
                     {"API-7": {"key": "API-8", "state": "started", "tmux": "pr-watch+dev-api-API-7", "session": "s1"}}):
            files.write_json(starts.path(self.state), kept)
            with self.subTest(kept=kept), self.assertRaises(background.Nothing) as said:
                termsession.chosen(self.config, {"ticket": "API-7"}, None, None)
            self.assertEqual(str(said.exception), termsession.TICKET_GONE)

    def test_mine_opens_your_session_start_in_my_session_opened_while_it_runs(self):
        window = "pr-watch+mine-API-7"
        opened = {"session": "s2", "name": "API-7 · ticket-workflow", "tmux": window}
        files.write_json(mysession.opened_path(self.state), {"API-7": opened})
        request = {"ticket": "API-7", "repo": "API-7", "pr": None, "mine": True}
        with mock.patch.object(background, "alive", lambda name: name == window), \
                mock.patch.object(background, "attach_command", lambda name: f"attach {name}"):
            got = termsession.chosen(self.config, request, None, None)
        self.assertEqual(got[0], {"name": window, "session": "s2", "attach": f"attach {window}"})
        with mock.patch.object(background, "alive", lambda name: False), self.assertRaises(background.Nothing) as said:
            termsession.chosen(self.config, request, None, None)
        self.assertEqual(str(said.exception), termsession.MINE_GONE, "it ended: never reopened, it is yours")
        files.write_json(mysession.opened_path(self.state), {})
        files.write_json(starts.path(self.state), {"API-7": {"key": "API-7", "state": "started", "session": "s1",
                                                              "tmux": "pr-watch+dev-api-API-7"}})
        with mock.patch.object(background, "alive", lambda name: True), self.assertRaises(background.Nothing):
            termsession.chosen(self.config, request, None, None)   # PR Watch's own session is never yours


if __name__ == "__main__":
    unittest.main()
