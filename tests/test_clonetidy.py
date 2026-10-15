"""git's tidy-up in PR Watch's own clones: off by itself there (core/git.py's own_clone(), auto_gc_off()), so no
fetch packs the clone again under a pass's history search, and run by PR Watch only when nothing works in the clone
(bin/clonetidy.py). Errors record d3d93ad04ec8: a pass's git log -S stopped with "… is in the commit graph file but
not in the object database" after a fetch's tidy-up. No sandbox: real git in a temporary folder, origin a bare repo
there (nothing reaches GitHub). Seconds."""
import contextlib
import glob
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
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import clonetidy  # noqa: E402
from core import files  # noqa: E402
from core import git as coregit  # noqa: E402
from core import runlocks  # noqa: E402
from rebase import api as rebase  # noqa: E402
from reviews import folders, startpick, startstep  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
LIMIT = 50                                             # git's own limit of packs (gc.autoPackLimit)


def git(where, *args):
    return subprocess.run(["git", "-C", where, "-c", "user.name=t", "-c", "user.email=t@example.com", *args],
                          check=True, capture_output=True, text=True).stdout.strip()


class Folder(unittest.TestCase):
    """A temporary folder with git's own settings only (no global or system config), origin a bare repo there with
    one commit on main."""

    def setUp(self):
        self.top = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.top, True)
        empty = os.path.join(self.top, "gitconfig")
        open(empty, "w").close()
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.top, "GIT_CONFIG_GLOBAL": empty,
                                               "GIT_CONFIG_NOSYSTEM": "1"})
        patched.start()
        self.addCleanup(patched.stop)
        self.origin, self.work = os.path.join(self.top, "origin.git"), os.path.join(self.top, "work")
        self.state = os.path.join(self.top, "state")
        self.where = os.path.join(self.state, "checkouts", "api")
        git(self.top, "init", "-q", "--bare", "-b", "main", self.origin)
        git(self.top, "clone", "-q", self.origin, self.work)
        self.push("app.txt", "one\n")
        self.cloned = []

    def push(self, name, text):
        with open(os.path.join(self.work, name), "w") as out:
            out.write(text)
        git(self.work, "add", name)
        git(self.work, "commit", "-q", "-m", name)
        git(self.work, "push", "-q", "origin", "HEAD:main")

    def gh_text(self, host, *args, timeout=30):
        """gh repo clone, as gh does it: a clone of origin in the folder it names (its --filter left out: a local
        origin gives no partial clone)."""
        self.cloned.append(args)
        git(self.top, "clone", "-q", self.origin, args[3])
        return ""

    def keep(self, path, data):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            json.dump(data, out)

    def setting(self, key):
        return subprocess.run(["git", "-C", self.where, "config", "--local", key], capture_output=True,
                              text=True).stdout.strip()


class OwnClone(Folder):

    def test_a_clone_made_has_git_s_own_tidy_up_off(self):
        coregit.own_clone(self.gh_text, API, self.where)
        self.assertEqual(self.cloned, [("repo", "clone", "acme/api", self.where, "--", "--filter=blob:none",
                                        "--quiet")], "made the first time, without file contents")
        self.assertEqual((self.setting("gc.auto"), self.setting("maintenance.auto")), ("0", "false"))

    def test_a_clone_made_before_gets_it_off_at_its_next_use(self):
        git(self.top, "clone", "-q", self.origin, self.where)
        coregit.own_clone(self.gh_text, API, self.where)
        self.assertEqual(self.cloned, [], "not made again")
        self.assertEqual((self.setting("gc.auto"), self.setting("maintenance.auto")), ("0", "false"))

    def test_a_pass_s_checkout_turns_it_off(self):
        """bin/reviews/folders.py's checkout(): the folder a pass runs in, made and fetched."""
        with mock.patch.object(background.prwatch, "gh_text", side_effect=self.gh_text):
            self.assertEqual(background.checkout({"state_dir": self.state}, API), self.where)
        self.assertEqual((self.setting("gc.auto"), self.setting("maintenance.auto")), ("0", "false"))

    def test_a_fetch_never_tidies_the_clone_and_tidy_does(self):
        coregit.own_clone(self.gh_text, API, self.where)
        git(self.where, "config", "gc.autoDetach", "false")   # a tidy-up the fetch started would end before it does
        self.add_packs(LIMIT + 1)
        many = len(self.packs())
        self.assertGreater(many, LIMIT, "over git's own limit: a fetch would tidy the clone")
        self.push("new.txt", "two\n")
        git(self.where, "fetch", "-q", "origin")
        self.assertEqual(len(self.packs()), many, "the fetch packed nothing again")
        coregit.tidy(self.where)
        self.assertLessEqual(len(self.packs()), 2, "tidied: one pack, and since git 2.38 one more of what nothing "
                                                   "reaches (its cruft pack)")

    def test_tidy_does_nothing_under_git_s_own_limits(self):
        coregit.own_clone(self.gh_text, API, self.where)
        self.add_packs(3)
        few = len(self.packs())
        coregit.tidy(self.where)
        self.assertEqual(len(self.packs()), few)

    def packs(self):
        return glob.glob(os.path.join(self.where, ".git", "objects", "pack", "*.pack"))

    def add_packs(self, count):
        """`count` more packs in the clone, one object each."""
        paths = []
        for number in range(count):
            paths.append(os.path.join(self.top, f"blob-{number}"))
            with open(paths[-1], "w") as out:
                out.write(f"blob {number}\n")
        for sha in self.piped("\n".join(paths), "hash-object", "-w", "--stdin-paths").split():
            self.piped(sha, "pack-objects", "-q", os.path.join(self.where, ".git", "objects", "pack", "pack"))

    def piped(self, given, *args):
        return subprocess.run(["git", "-C", self.where, *args], input=given + "\n", check=True, capture_output=True,
                              text=True).stdout


class Tidied(Folder):
    """git's tidy-up itself a stand-in (OwnClone runs the real one)."""

    def setUp(self):
        super().setUp()
        self.config = {"state_dir": self.state}
        os.makedirs(self.state)
        tidied = mock.patch.object(clonetidy.git, "tidy")
        self.tidied = tidied.start()
        self.addCleanup(tidied.stop)


class InCheck(Tidied):
    """Inside the watcher's check: its lock held here."""

    def setUp(self):
        super().setUp()
        check = runlocks.held(self.state, runlocks.CHECK)
        self.assertTrue(check.__enter__(), "the watcher's check runs here")
        self.addCleanup(check.__exit__, None, None, None)


class WhenIdle(InCheck):
    """when_idle() at a pass's start."""

    def test_with_nothing_in_the_clone_it_tidies_once(self):
        self.assertTrue(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_called_once_with(self.where)

    def test_a_pass_of_the_repo_that_runs_holds_it(self):
        sessions = {"pr-watch-api-7": {"repo": "api", "pr": 7}}
        self.assertFalse(clonetidy.when_idle(self.config, "api", self.where, sessions))
        self.assertEqual(clonetidy.users(self.config, "api", sessions), {"api#7"})
        self.tidied.assert_not_called()

    def test_a_finished_pass_s_open_window_holds_it(self):
        """It may still answer your session about a finding, with a git log -S of its own (bin/threadreview.py)."""
        sessions = {"pr-watch-api-7": {"repo": "api", "pr": 7, "passEndedAt": "2026-10-12T09:30:00Z"}}
        self.assertFalse(clonetidy.when_idle(self.config, "api", self.where, sessions))
        self.tidied.assert_not_called()

    def test_a_pass_of_another_repo_does_not(self):
        sessions = {"pr-watch-web-8": {"repo": "web", "pr": 8}}
        self.assertTrue(clonetidy.when_idle(self.config, "api", self.where, sessions))
        self.tidied.assert_called_once_with(self.where)

    def test_a_reopened_session_of_the_repo_holds_it(self):
        self.keep(os.path.join(self.state, "background", "reopened.json"),
                  {"pr-watch-api-7-reopened": {"repo": "api", "pr": 7, "thread": True}})
        self.assertFalse(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_not_called()

    def test_an_auto_fix_session_running_on_the_repo_holds_it_one_ended_does_not(self):
        path = os.path.join(self.state, "devstarts.json")
        self.keep(path, {"ABC-1": {"pr": "api#7", "state": "started"}, "ABC-2": {"pr": "web#3", "state": "started"}})
        self.assertFalse(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_not_called()
        self.keep(path, {"ABC-1": {"pr": "api#7", "state": "ended"}, "ABC-2": {"pr": "web#3", "state": "started"}})
        self.assertTrue(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_called_once_with(self.where)

    def test_a_ticket_s_session_running_in_the_repo_holds_it_one_ended_does_not(self):
        path = os.path.join(self.state, "tickets", "starts.json")
        self.keep(path, {"ABC-1": {"key": "ABC-2", "repo": "api", "state": "starting"}})
        self.assertFalse(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.assertEqual(clonetidy.users(self.config, "api", {}), {"ABC-1"})
        self.keep(path, {"ABC-1": {"key": "ABC-2", "repo": "api", "state": "ended"},
                         "ABC-3": {"key": "ABC-3", "repo": "web", "state": "started"}})
        self.assertTrue(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_called_once_with(self.where)

    def test_a_rebase_that_runs_holds_it(self):
        with rebase.turn(self.config, wait=True):
            self.assertFalse(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_not_called()

    def test_a_folder_of_yours_is_never_tidied(self):
        self.assertFalse(clonetidy.when_idle(self.config, "api", self.work, {}))
        self.tidied.assert_not_called()

    def test_a_tidy_up_that_fails_is_a_warning(self):
        self.tidied.side_effect = RuntimeError("no answer in 600 s")
        with mock.patch.object(clonetidy.prwatch, "report") as reported:
            self.assertTrue(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.assertEqual(reported.call_args.args, (clonetidy.SOURCE, "warning",
                                                   "git's tidy-up of PR Watch's clone of api failed"))
        self.assertEqual(reported.call_args.kwargs["detail"], "no answer in 600 s")


class OutsideACheck(Tidied):
    """A start after Review now, in the dashboard or pr-watch-ctl.sh: no check runs in this process."""

    def test_with_no_check_anywhere_it_takes_the_check_s_lock_and_tidies(self):
        def tidy(where):
            self.assertTrue(runlocks.ours(runlocks.CHECK), "no check starts meanwhile")
        self.tidied.side_effect = tidy
        self.assertTrue(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_called_once_with(self.where)
        self.assertFalse(runlocks.ours(runlocks.CHECK), "let go after")

    def test_with_a_check_in_another_process_it_waits_for_the_next_start(self):
        """That check may read the clone (its conflict check, Auto-rebase); its lock held here as another process's
        is: not through runlocks.held()."""
        with files.held(os.path.join(self.state, runlocks.CHECK)) as other:
            self.assertTrue(other)
            self.assertFalse(clonetidy.when_idle(self.config, "api", self.where, {}))
        self.tidied.assert_not_called()


class Stop(Exception):
    """Ends start_next() where the pass's own folder would be made."""


class AtAPassStart(InCheck):
    """start_next() asks for the tidy-up after the clone's fetch, before the pass's own folder is made: its steps
    before and after are stand-ins, own_copy() one that ends the round."""

    def start(self):
        entry = {"repo": "api", "pr": 7, "why": "auto"}
        with contextlib.ExitStack() as stack:
            for target, name, value in ((startstep, "slots", ({}, {}, set())),
                                        (background.pausepass, "go_on_next", []),
                                        (startpick, "take_next", (API, entry)),
                                        (background.preparing, "mark", None),
                                        (folders, "checkout", self.where),
                                        (background.prwatch, "off_state", False),
                                        (startpick, "waiting_line", "its line"),
                                        (background.prwatch, "reread", (self.config, API)),
                                        (startpick, "switched_off", "")):
                stack.enter_context(mock.patch.object(target, name, return_value=value))
            stack.enter_context(mock.patch.object(folders, "own_copy", side_effect=Stop))
            with self.assertRaises(Stop):
                background.start_next(self.config, {}, background.prwatch.clock())

    def test_with_nothing_in_the_clone_the_start_tidies_it_once(self):
        self.start()
        self.tidied.assert_called_once_with(self.where)

    def test_with_a_pass_of_the_repo_running_it_does_not(self):
        self.keep(os.path.join(self.state, "background", "sessions.json"),
                  {"pr-watch-api-9": {"repo": "api", "pr": 9, "name": "pr-watch-api-9"}})
        self.start()
        self.tidied.assert_not_called()


if __name__ == "__main__":
    unittest.main()
