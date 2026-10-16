"""A pass's own folder starts at its PR's head, not at the commit pr-watch's clone was cloned at (bin/passfolder.py,
background.own_copy()). Errors record 5ab320190780: a review's folder sat at a main 12 days old, so Read and Grep
showed old files. No sandbox: real git in a temporary folder, origin a bare repo there (nothing reaches GitHub)."""
import contextlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import passfolder  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
SESSION = "5ab32019-0780-4000-8000-000000000074"


def git(where, *args):
    return subprocess.run(["git", "-C", where, "-c", "user.name=t", "-c", "user.email=t@example.com", *args],
                          check=True, capture_output=True, text=True).stdout.strip()


def read(path):
    with open(path) as found:
        return found.read()


class PassFolder(unittest.TestCase):
    """origin's main moved on since pr-watch cloned it (OLD, then MAIN); PR 74's head is HEAD, under refs/pull/74/head
    as on GitHub; PR 75 has none there (a head that cannot be fetched)."""

    def setUp(self):
        self.top = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.top, True)
        empty = os.path.join(self.top, "gitconfig")
        open(empty, "w").close()
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.top, "GIT_CONFIG_GLOBAL": empty,
                                               "GIT_CONFIG_NOSYSTEM": "1"})
        patched.start()
        self.addCleanup(patched.stop)
        self.origin = origin = os.path.join(self.top, "origin.git")
        self.work = work = os.path.join(self.top, "work")
        self.state = os.path.join(self.top, "state")
        self.clone = os.path.join(self.state, "checkouts", "api")
        self.config = {"state_dir": self.state}
        git(self.top, "init", "-q", "--bare", "-b", "main", origin)
        git(self.top, "init", "-q", "-b", "main", work)
        self.old = self.commit(work, "the clone's day\n")
        git(work, "push", "-q", origin, "main")
        git(self.top, "clone", "-q", origin, self.clone)   # pr-watch's clone: its own commit stays OLD
        self.main = self.commit(work, "main now\n")
        git(work, "push", "-q", origin, "main")
        self.head = self.commit(work, "the PR's\n")
        git(work, "push", "-q", origin, f"{self.head}:refs/pull/74/head")
        git(self.clone, "fetch", "-q", "origin")          # as background.checkout(): only origin's branches move

    @staticmethod
    def commit(work, text):
        with open(os.path.join(work, "app.py"), "w") as out:
            out.write(text)
        git(work, "add", "-A")
        git(work, "commit", "-q", "-m", text.strip())
        return git(work, "rev-parse", "HEAD")

    def copy(self, number):
        return background.own_copy(self.config, API, {"pr": number}, self.clone, SESSION)

    def test_a_pass_folder_starts_at_the_prs_head_not_at_the_clones_old_commit(self):
        path = self.copy(74)
        self.assertEqual(path, os.path.join(self.state, "checkouts", ".passes", "api-74"))
        self.assertEqual(git(path, "rev-parse", "HEAD"), self.head)
        self.assertEqual(read(os.path.join(path, "app.py")), "the PR's\n", "Read and grep there show the PR's files")
        self.assertEqual(git(self.clone, "rev-parse", "HEAD"), self.old, "the clone's own files stay as they are")
        self.assertEqual(passfolder.line(path, self.head, 74),
                         f"folder: {path}, at the PR's head {self.head[:7]}, so Read and grep there show the PR's "
                         "files")

    def test_a_head_that_cannot_be_fetched_leaves_the_folder_at_main_and_its_line_says_so(self):
        path = self.copy(75)
        self.assertEqual(git(path, "rev-parse", "HEAD"), self.main, "today's main, not the clone's day")
        said = passfolder.line(path, self.head, 75)
        self.assertEqual(said, f"folder: {path}, at {self.main[:7]}, not the PR's head {self.head[:7]}, so Read and "
                               "grep there show other files than the PR's. Read the PR's changes with gh pr diff 75")

    def test_a_reopened_sessions_folder_comes_back_at_its_head_else_where_a_new_pass_begins(self):
        path = os.path.join(self.state, "checkouts", ".passes", "api-74")
        self.assertTrue(background.remake_copy(self.config, {"repo": "api", "pr": 74, "copy": path,
                                                             "head": self.main}, API))
        self.assertEqual(git(path, "rev-parse", "HEAD"), self.main, "the head it reviewed")
        background.drop_copy(self.config, {"repo": "api", "copy": path})
        self.assertTrue(background.remake_copy(self.config, {"repo": "api", "pr": 74, "copy": path,
                                                             "head": "f" * 40}, API))
        self.assertEqual(git(path, "rev-parse", "HEAD"), self.head, "a head gone: the PR's head now, not the clone's")

    def test_a_reopened_sessions_head_the_clone_lacks_is_fetched_by_its_commit(self):
        git(self.origin, "config", "uploadpack.allowAnySHA1InWant", "true")   # as GitHub answers a commit asked for
        reviewed = self.commit(self.work, "read by the review\n")
        git(self.work, "push", "-q", self.origin, f"{reviewed}:refs/heads/later")   # on origin, not fetched here
        path = os.path.join(self.state, "checkouts", ".passes", "api-74")
        self.assertTrue(background.remake_copy(self.config, {"repo": "api", "pr": 74, "copy": path,
                                                             "head": reviewed}, API))
        self.assertEqual(git(path, "rev-parse", "HEAD"), reviewed)

    def test_a_short_pass_works_in_its_own_copy_else_pr_watch_s_clone_never_your_folder(self):
        clone = os.path.join(self.config["state_dir"], "checkouts", "api")
        os.makedirs(background.home(self.config), exist_ok=True)
        for record, expected in (({"checks": {"head": "a"}, "copy": "/copy"}, "/copy"),
                                 ({"checks": {"head": "a"}, "where": "/yours"}, clone),   # your folder: never
                                 ({"conflict": {"files": ["a"]}, "copy": "/copy"}, clone),   # another kind's
                                 ({"checks": {"head": "a"}, "copy": "/copy", "session": "another"}, clone)):
            with open(background.home(self.config, "sessions.json"), "w") as out:
                json.dump({background.session_name("api", 74): dict({"session": SESSION}, **record)}, out)
            with self.subTest(record=record):
                self.assertEqual(passfolder.short_folder(self.config, dict(API, folder="/yours"), 74, SESSION,
                                                         "checks"), expected)

    def test_the_start_lines_name_the_folder_of_the_passs_own_session_only(self):
        path = self.copy(74)
        os.makedirs(background.home(self.config), exist_ok=True)
        with open(background.home(self.config, "sessions.json"), "w") as out:
            json.dump({background.session_name("api", 74): {
                "name": background.session_name("api", 74), "repo": "api", "pr": 74, "session": SESSION,
                "where": path, "copy": path}}, out)
        for session, expected in ((SESSION, passfolder.line(path, self.head, 74) + "\n"),
                                  ("0" * 8 + SESSION[8:], ""), (None, "")):   # another session's, one run by hand
            printed = io.StringIO()
            with contextlib.redirect_stdout(printed):
                passfolder.say(self.config, API, 74, session, self.head)
            self.assertEqual(printed.getvalue(), expected, session)


if __name__ == "__main__":
    unittest.main()
