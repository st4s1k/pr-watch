"""With a PR's Auto-fix on, a teammate's new comment on it goes to the session on the PR's ticket, once, in
bin/devtell.py's words (bin/teamcarry.py, bin/teamcomments/); Auto-fix off tells nothing, and turned on later tells
what is still open. The maintainer: "does pr-watch detect new comments to be addressed?", then "and yes queue comment
fixing". No sandbox: temporary folders, a fake session list and send, the clock given."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from myprs import api as myprs  # noqa: E402
import devtell  # noqa: E402
import selfreview  # noqa: E402
import teamcarry  # noqa: E402
import threadcarry  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 7, 9, 0, tzinfo=timezone.utc)
BRANCH = "feature/retry"
URL = "https://github.com/acme/api/pull/199#discussion_r"


def comment(number, by, text, mine=False):
    return {"id": number, "by": by, "at": "2026-10-07T08:00:00Z", "url": f"{URL}{number}", "text": text, "mine": mine}


class TeamCarry(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        state = mock.patch.object(teamcarry.closedpr, "state", return_value=None)   # GitHub: the PR is open
        state.start()
        self.addCleanup(state.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "auto_fix": {"on": True}, "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump({"head": "1" * 40, "branch": BRANCH, "findings": []}, out)   # nothing of its own open
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        self.found = [{"pid": 1001, "session": "id-API-12", "name": "API-12", "cwd": "/work/api", "busy": False,
                       "tmux": "", "pr_watch": False, "headless": False, "messaging": True,
                       "since": "2026-10-07T08:00:00Z"}]
        self.sent = []
        self.read([comment(1, "lena", "Wrap it in a transaction.")])

    def read(self, comments, answered=False, **more):
        """The check's read of PR #199: one open thread on src/db.py:42 (more: in its place, a comment on no line)."""
        folder = os.path.join(self.config["state_dir"], "team-comments")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "read.json"), "w") as out:
            json.dump({"api#199": {"updatedAt": "2026-10-07T08:00:00Z", "changesRequested": [], "threads": [
                dict({"id": "T1", "path": "src/db.py", "line": 42, "outdated": False, "url": f"{URL}1", "by": "lena",
                      "answered": answered, "comments": comments}, **more)]}}, out)

    def send(self, config, target, text):
        self.sent.append((target["name"], text))
        return "sent", ""

    def turn(self, at=T0):
        """The carry's turn (threadcarry.due()), with its run for the PR done here."""
        threadcarry.due(self.config, at, start=lambda *pr: None, found=self.found, look=self.look,
                        start_dev=lambda *pr: None)
        threadcarry.run(self.config, "api", 199, at, send=self.send, found=self.found, look=self.look, review=False)

    def look(self, folder):
        return ("api", BRANCH) if folder == "/work/api" else (None, "")

    def test_a_new_comment_is_told_once_with_who_where_its_text_and_url(self):
        self.turn()
        self.turn(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "told once")
        name, text = self.sent[0]
        self.assertEqual(name, "API-12")
        self.assertIn(f"lena on GitHub: c1 · src/db.py:42 · a new thread · {URL}1\nWrap it in a transaction.", text)
        self.assertIn("a teammate's comment on the PR, not one of the review's findings", text)
        self.assertIn("comment api 199 <c-id> fixed|\"your call\"|\"not changed\" \"<why, one line>\" [--reply", text,
                      "the one command that says what it did with each comment, its reply optional")
        self.assertIn("fixed: changed and staged; say where it is with --folder <your worktree> or --diff <file>", text,
                      "a fix names its place, as a finding's reply does")
        self.assertIn("PR Watch posts the replies you drafted to the comments it fixed once its push is made", text,
                      "Auto-push is on by default")
        self.assertIn("After the push, reply to each comment that has no reply of yours on GitHub yet", text)
        self.assertIn("resolve the threads that are fixed", text)
        self.assertNotIn("The reply is a draft", text)
        self.assertIn("do not commit or push: when every fix is staged", text)
        self.assertNotIn("reply api 199", text, "pr-watch's reply command is for its own findings")
        self.assertEqual(thread.threads(thread.of(self.config["state_dir"], "api", 199)), {},
                         "no reply under a finding")
        self.read([comment(1, "lena", "Wrap it in a transaction."), comment(2, "lena", "And the retry?")])
        self.turn(T0 + timedelta(minutes=2))
        self.assertEqual(len(self.sent), 2)
        self.assertIn("src/db.py:42 · a reply in its thread", self.sent[1][1])
        self.assertNotIn("Wrap it", self.sent[1][1], "only what is new")

    def test_a_comment_on_a_merged_pr_names_the_pr_as_merged_and_says_to_ask_first(self):
        """API-5121, 2026-10-29: 8 comments came after the PR merged and the session asked for a ticket at once."""
        merged = {"word": "merged", "branch": BRANCH, "title": "Retry"}
        with mock.patch.object(teamcarry.closedpr, "state", return_value=merged):
            self.turn()
        text = self.sent[0][1]
        self.assertIn(f"{BRANCH} is merged", text)
        self.assertIn("this comment came after the merge", text)
        self.assertIn('`$CTL question <KEY>`', text)
        self.assertIn('"New PR on <KEY>" and "New ticket"', text)

    def test_a_comment_on_an_open_pr_says_nothing_of_a_merge(self):
        with mock.patch.object(teamcarry.closedpr, "state", return_value=None):
            self.turn()
        self.assertNotIn("is merged", self.sent[0][1])

    def test_a_comment_in_the_conversation_is_told_once_as_on_no_line(self):
        """Item: "A teammate's comment in your PR's conversation, and a review's own text, show under From reviewers
        like a line comment": with Auto-fix on, it goes to the session once, its id c<number> for the word."""
        talk = "https://github.com/acme/api/pull/199#issuecomment-7"
        self.read([dict(comment(7, "lena", "1. Rename the flag.\n2. Add a test for it."), url=talk)], id="IC_7",
                  kind="conversation", path=None, line=None, url=talk, resolved=False)
        self.turn()
        self.turn(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "told once")
        self.assertIn(f"lena on GitHub: c7 · in the conversation · on no line of the diff · {talk}\n"
                      "1. Rename the flag.\n2. Add a test for it.", self.sent[0][1])
        self.assertIn("comment api 199 <c-id> fixed|", self.sent[0][1], "its word as a line comment's")

    def test_nothing_is_told_for_your_own_comment_or_a_thread_you_answered(self):
        self.read([comment(1, "lena", "Why?"), comment(2, "me", "Because of the retry.", mine=True)], answered=True)
        self.turn()
        self.assertEqual(self.sent, [])

    def test_with_no_session_on_the_ticket_the_comment_waits_for_the_first_one(self):
        session = self.found.pop()
        self.turn()
        self.assertEqual(self.sent, [])
        self.found.append(session)
        self.turn(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "not lost: told to the session that came")
        self.assertIn("Wrap it in a transaction.", self.sent[0][1])

    def test_auto_fix_off_tells_nothing_and_turned_on_later_tells_what_is_still_open(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.turn()
        self.assertEqual(self.sent, [])
        self.assertEqual(thread.of(self.config["state_dir"], "api", 199).get("log"), None, "nothing kept for it")
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        self.turn(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1)
        self.assertIn("Wrap it in a transaction.", self.sent[0][1])

    def test_with_findings_too_the_message_keeps_the_reply_command_for_them(self):
        messages = [{"who": "lena on GitHub", "text": "src/db.py:42 · a new thread · u\nx", "kind": thread.COMMENT},
                    {"who": "review", "ids": ["f1"], "text": "Agreed.", "kind": thread.REPLY}]
        text = devtell.carried("api", 199, BRANCH, messages, True)
        self.assertIn("reply api 199", text)
        self.assertIn("not one of the review's findings", text)


if __name__ == "__main__":
    unittest.main()
