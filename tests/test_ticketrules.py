"""A private review of a PR that PR Watch's session on a ticket made reads your rules for that ticket first (rules.py,
bin/selfstart.py): self-start prints one line naming the instructions.md that session's start wrote, and a finding
never asks for what they rule out; a PR no ticket session made in its repo gets no such line. Plain functions, a
temporary folder, gh answered here (nothing reaches GitHub); seconds. It reads the top's self-start, so it lives here,
not in My tickets' own tests (tests/layers.py)."""
import io
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import selfstart  # noqa: E402
import ticketsession  # noqa: E402
from devsession import tiekey  # noqa: E402
from tickets import extraprompt, read, rules, starts, work  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
HEAD = "4440000" + "4" * 33
RULE = "Title: [<subtask key>] <Jira title>, [BE] dropped."


def pr(branch, title):
    return {"number": 5, "title": title, "body": "Bounds the retry.", "state": "OPEN", "author": {"login": "me"},
            "headRefOid": HEAD, "headRefName": branch, "baseRefName": "main", "additions": 9, "deletions": 1,
            "changedFiles": 1, "url": "https://github.com/acme/api/pull/5"}


class Rules(unittest.TestCase):

    def setUp(self):
        tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, tmp, True)
        self.state = os.path.join(tmp, "state")
        self.config = {"state_dir": self.state, "reference_repos": [], "repos": [API]}
        os.makedirs(selfreview.folder(self.config, "api"))

    def started(self, story, record, rule=RULE):
        """PR Watch's session on `story` as kept, and the instructions-shared.md its start wrote (none with no rule)."""
        files.write_json(starts.path(self.state), {story: dict({"state": "started", "repo": "api"}, **record)})
        folder = work.folder(self.state, record["key"])
        os.makedirs(folder, exist_ok=True)
        if rule:
            files.write_text(os.path.join(folder, extraprompt.SHARED), f"# Your user's instructions\n\n{rule}\n")
        return os.path.join(folder, extraprompt.SHARED)

    def start(self, branch="abc-11-retry", title="[ABC-11] Retry the upload"):
        """self-start's printout for PR 5."""
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", return_value=pr(branch, title)), redirect_stdout(out):
            code = selfstart.start_info(self.config, API, 5)
        self.assertEqual(code, 0, out.getvalue())
        return out.getvalue()

    def test_a_review_of_a_tickets_pr_names_its_rules_file(self):
        path = self.started("ABC-11", {"key": "ABC-11"})
        said = self.start()
        self.assertIn(rules.LINE.format(path=path), said.splitlines())
        self.assertIn("A finding never asks for what they rule out (a title, a PR state, a layout they set)", said)
        self.assertLess(said.index("ticket: ABC-11"), said.index("ticket's rules: "), "after the ticket's line")

    def test_a_subtasks_pr_names_the_rules_of_its_storys_session(self):
        files.write_json(read.path(self.state), {"rows": [{"key": "ABC-12", "parent": {"key": "ABC-1"},
                                                           "subtask": True}]})
        path = self.started("ABC-1", {"key": "ABC-1", "subtasks": ["ABC-12"]})
        self.assertEqual(rules.start_lines(self.state, "ABC-12", "api"), [rules.LINE.format(path=path)])

    def test_a_review_reads_the_shared_rules_without_story_only_texts(self):
        shared = self.started("ABC-11", {"key": "ABC-11"})
        folder = os.path.dirname(shared)
        files.write_text(os.path.join(folder, extraprompt.FILE), "# Your user's instructions\n\nTell a session above.\n")
        said = self.start()
        self.assertIn(rules.LINE.format(path=shared), said.splitlines())
        self.assertNotIn(os.path.join(folder, extraprompt.FILE), said)

    def test_a_private_reviews_start_names_the_session_it_answers_to(self):
        self.assertNotIn("you answer to:", self.start(), "no session on the ticket")
        row = {"session": "id-impl", "name": "ABC-11 · Implementing", "pid": 7}
        ticketsession.claim(self.config, tiekey.of("ABC-11", "api"), row, "test", prwatch.clock(), by="session")
        self.assertIn("you answer to: ABC-11 · Implementing, your story's session: your problems go to it with "
                      "`pr-watch-ctl.sh report`", self.start().splitlines())

    def test_a_pr_no_ticket_session_made_has_no_line(self):
        self.assertNotIn("ticket's rules", self.start(), "no session on the ticket")
        self.started("ABC-11", {"key": "ABC-11"}, rule=None)
        self.assertNotIn("ticket's rules", self.start(), "no instructions for its repo")
        self.started("ABC-11", {"key": "ABC-11", "repo": "web"})
        self.assertNotIn("ticket's rules", self.start(), "its session worked in another repo")
        self.started("ABC-11", {"key": "ABC-11"})
        self.assertNotIn("ticket's rules", self.start("feature/retry", "Retry the upload"), "a PR with no ticket")
        self.assertNotIn("ticket's rules", self.start("abc-13-other", "[ABC-13] Other"), "another ticket's PR")


if __name__ == "__main__":
    unittest.main()
