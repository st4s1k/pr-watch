"""After pr-watch pushes a rebase of a PR whose fix session works in a worktree of it, the worktree moves to the new head,
what the session staged and changed kept, and the session hears it (bin/fixmove.py); until it builds on the new base,
the guard refuses its push (bin/guard/pushes.py). Why: team-repo #107, 2026-10-19, a fix session kept its commit with a
change staged after PR Watch rebased the PR, and its push with the lease would have undone the rebase. Real git in
temporary folders: a bare origin, pr-watch's clone and the worktree beside it; no network."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core.git import clone_folder  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import fixmove  # noqa: E402
from guard import api as guard  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 19, 9, 0, tzinfo=timezone.utc)
BRANCH = "feature/retry"
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}
PERSON = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}


def git(where, *args):
    done = subprocess.run(["git", "-C", where, *args], capture_output=True, text=True, env={**os.environ, **PERSON})
    assert done.returncode == 0, f"git {args}: {done.stderr}"
    return done.stdout.strip()


def write(where, name, text):
    with open(os.path.join(where, name), "w") as out:
        out.write(text)


class Move(unittest.TestCase):

    def setUp(self):
        self.tmp = os.path.realpath(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "auto_fix": {"on": True}, "repos": [API]}
        os.makedirs(self.config["state_dir"])
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump({"head": "1" * 40, "branch": BRANCH, "findings": []}, out)
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        origin, self.clone = os.path.join(self.tmp, "origin.git"), clone_folder(self.config["state_dir"], "api")
        subprocess.run(["git", "init", "--quiet", "--bare", "-b", "main", origin], check=True)
        os.makedirs(os.path.dirname(self.clone))
        subprocess.run(["git", "clone", "--quiet", origin, self.clone], check=True, capture_output=True)
        git(self.clone, "checkout", "--quiet", "-b", "main")
        write(self.clone, "m.txt", "a\n")
        git(self.clone, "add", ".")
        git(self.clone, "commit", "--quiet", "-m", "M0")
        self.base = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "checkout", "--quiet", "-b", BRANCH)
        write(self.clone, "f.txt", "feature\n")
        git(self.clone, "add", ".")
        git(self.clone, "commit", "--quiet", "-m", "the change")
        self.old = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "push", "--quiet", "origin", "main", BRANCH)
        git(self.clone, "checkout", "--quiet", "--detach")                # the clone never holds the branch itself
        self.where = devhands.worktree_path(self.config, "api", 199)
        git(self.clone, "worktree", "add", "--quiet", "--track", "-B", BRANCH, self.where, f"origin/{BRANCH}")
        git(self.clone, "checkout", "--quiet", "--detach", "main")
        write(self.clone, "m.txt", "b\n")
        git(self.clone, "commit", "--quiet", "-am", "M1")
        self.main = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "cherry-pick", self.old)                       # the rebase: the same change on the new main
        self.new = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "push", "--quiet", "--force", "origin", f"{self.new}:refs/heads/{BRANCH}")

    def result(self, **more):
        return dict({"state": "rebased", "main": self.main, "head": self.old, "newHead": self.new}, **more)

    def move(self, **more):
        fixmove.move(self.config, API, 199, self.result(**more), T0)

    def said(self):
        return [one["text"] for one in thread.of(self.config["state_dir"], "api", 199).get("log") or []]

    def head(self):
        return git(self.where, "rev-parse", "HEAD")

    def test_a_rebase_moves_the_worktree_to_the_new_head_keeping_staged_and_unstaged_changes(self):
        write(self.where, "staged.txt", "staged\n")
        git(self.where, "add", "staged.txt")
        write(self.where, "f.txt", "feature, edited\n")
        self.move()
        self.assertEqual(self.head(), self.new)
        self.assertEqual(git(self.where, "diff", "--cached", "--name-only"), "staged.txt")
        self.assertEqual(git(self.where, "diff", "--name-only"), "f.txt")
        self.assertEqual(git(self.where, "stash", "list"), "", "the stash is dropped")
        self.assertEqual(git(self.where, "symbolic-ref", "--short", "HEAD"), BRANCH)
        self.assertEqual(self.said(), [f"pr-watch rebased #199 to {self.new[:7]}: your worktree {self.where} is on it. "
                                       "What you had staged and changed is kept."])

    def test_a_clean_worktree_moves_too(self):
        self.move()
        self.assertEqual(self.head(), self.new)
        self.assertEqual(len(self.said()), 1)

    def twin(self, message="the change", files=None):
        """Moves the worktree's one commit to a twin of `old`: another sha, the same files and message (a later date)."""
        for name, text in (files or {}).items():
            write(self.where, name, text)
            git(self.where, "add", name)
        git(self.where, "commit", "--quiet", "--amend", "-m", message,
            "--date", "2026-10-20T08:44:00")
        return self.head()

    def test_a_worktree_on_a_twin_of_the_old_head_moves_to_the_new_head_without_a_warning(self):
        twin = self.twin()
        self.assertNotEqual(twin, self.old)
        self.move()
        self.assertEqual(self.head(), self.new)
        self.assertEqual(prwatch.read_errors(self.config["state_dir"]), [])
        [text] = self.said()
        self.assertIn("is on it", text)
        self.assertNotIn("left as it is", text)

    def test_a_worktree_whose_commit_differs_from_the_old_head_in_message_or_files_is_still_left(self):
        for message, files in (("another message", None), ("the change", {"f.txt": "feature, changed\n"})):
            with self.subTest(message=message, files=files):
                git(self.where, "reset", "--quiet", "--hard", self.old)
                own = self.twin(message, files)
                self.move()
                self.assertEqual(self.head(), own)

    def test_a_conflicting_change_leaves_the_worktree_on_the_new_head_with_the_files_named_and_the_stash_kept(self):
        write(self.where, "m.txt", "c\n")                              # main changed this line too
        self.move()
        self.assertEqual(self.head(), self.new)
        self.assertEqual(len(git(self.where, "stash", "list").splitlines()), 1, "the stash is kept")
        [text] = self.said()
        self.assertIn(f"is on it, but your changes conflict there in m.txt. Resolve them and "
                      f"stage them, then drop the stash named \"pr-watch: before the rebase to {self.new[:7]}\" "
                      "(git stash list).", text)
        self.assertEqual([one["severity"] for one in prwatch.read_errors(self.config["state_dir"])], ["warning"])

    def test_a_worktree_with_its_own_commit_is_left_as_it_is_and_told(self):
        write(self.where, "own.txt", "own\n")
        git(self.where, "add", "own.txt")
        git(self.where, "commit", "--quiet", "-m", "own")
        own = self.head()
        self.move()
        self.assertEqual(self.head(), own)
        [text] = self.said()
        self.assertIn(f"your worktree {self.where} was left as it is: it has commits not on GitHub. A push of "
                      f"{BRANCH} is refused until it is built on {self.main[:7]}.", text)
        self.assertEqual([one["severity"] for one in prwatch.read_errors(self.config["state_dir"])], ["warning"])

    def test_another_worktrees_stash_is_not_touched_by_the_move_or_its_drop(self):
        """The stash list is shared by every worktree of pr-watch's clone."""
        write(self.clone, "m.txt", "elsewhere\n")
        git(self.clone, "stash", "push", "--quiet", "-m", "another PR's")
        write(self.where, "staged.txt", "staged\n")
        git(self.where, "add", "staged.txt")
        self.move()
        self.assertEqual(len(git(self.where, "stash", "list").splitlines()), 1, "only its own entry is dropped")
        self.assertIn("another PR's", git(self.where, "stash", "list"))
        self.assertEqual(git(self.where, "diff", "--cached", "--name-only"), "staged.txt")

    def test_a_worktree_on_another_branch_or_in_a_merge_is_left_and_told(self):
        git(self.where, "checkout", "--quiet", "--detach")
        self.move()
        self.assertIn("it is on no branch, not on feature/retry", self.said()[0])
        git(self.where, "checkout", "--quiet", BRANCH)
        write(self.where, "m.txt", "x\n")
        write(self.where, git(self.where, "rev-parse", "--git-path", "MERGE_HEAD"), self.main + "\n")
        self.move()
        self.assertIn("a merge or a rebase is not finished there", self.said()[1])
        self.assertEqual(self.head(), self.old)

    def test_the_staged_fixes_hear_of_every_rebase_that_ends_also_a_skip(self):
        with mock.patch.object(fixmove.apppush, "after_rebase") as after:
            self.move()
            fixmove.move(self.config, API, 199, {"state": "skipped", "why": "conflicts", "main": self.main}, T0)
        self.assertEqual([call.args[1:3] for call in after.call_args_list], [("api", 199), ("api", 199)])
        self.assertEqual([call.args[3]["state"] for call in after.call_args_list], ["rebased", "skipped"])

    def test_a_skip_takes_the_branch_s_base_back(self):
        grants = devhands.grants_path(self.config, "s1")
        os.makedirs(os.path.dirname(grants))
        with open(grants, "w") as out:
            json.dump({guard.BASES: {BRANCH: self.main, "other": "1" * 40}}, out)
        fixmove.move(self.config, API, 199, {"state": "skipped", "why": "conflicts", "main": self.main}, T0)
        with open(grants) as source:
            self.assertEqual(json.load(source)[guard.BASES], {"other": "1" * 40})

    def test_a_worktree_already_on_the_new_head_or_none_at_all_is_not_touched_or_told(self):
        git(self.where, "reset", "--quiet", "--hard", self.new)
        self.move()
        shutil.rmtree(self.where)
        self.move()
        self.assertEqual(self.said(), [])

    def test_the_sessions_grants_get_the_new_base_of_the_branch(self):
        grants = devhands.grants_path(self.config, "s1")
        os.makedirs(os.path.dirname(grants))
        with open(grants, "w") as out:
            json.dump({"api#200": {"folder": "/x", "branch": "b"}}, out)
        devstart.change(self.config, "API-12", {"pr": "api#199", "ticket": "API-12", "state": "started",
                                                "session": "s1"})
        self.move()
        with open(grants) as source:
            given = json.load(source)
        self.assertEqual(given[guard.BASES], {BRANCH: self.main})
        self.assertEqual(given["api#200"], {"folder": "/x", "branch": "b"}, "what it had stays")
        limits = guard.grown(guard.limits(["/w"], branches=[BRANCH], more=grants))
        self.assertEqual(limits["bases"], {BRANCH: self.main})

    def test_a_skip_moves_nothing(self):
        for result in ({"state": "skipped", "why": "dirty", "main": self.main, "head": self.old},
                       {"state": "rebased", "main": self.main, "head": self.old}):
            fixmove.move(self.config, API, 199, result, T0)
        self.assertEqual(self.head(), self.old)
        self.assertEqual(self.said(), [])

    def test_with_auto_fix_off_it_moves_but_tells_nothing(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.move()
        self.assertEqual(self.head(), self.new)
        self.assertEqual(self.said(), [])

    def push_over_old(self, who="Sam Other"):
        """Another session pushes a commit on top of the commit the worktree sits on."""
        git(self.clone, "checkout", "--quiet", "--detach", self.old)
        write(self.clone, "g.txt", "pushed\n")
        git(self.clone, "add", ".")
        subprocess.run(["git", "-C", self.clone, "commit", "--quiet", "-m", "pushed", f"--author={who} <s@s>"],
                       check=True, env={**os.environ, **PERSON})
        pushed = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "push", "--quiet", "--force", "origin", f"{pushed}:refs/heads/{BRANCH}")
        return pushed

    def catch_up(self, head):
        fixmove.catch_up(self.config, API, [{"number": 199, "head": head, "branch": BRANCH}], T0)

    def test_a_push_by_another_session_moves_the_worktree_keeping_its_staging_and_tells_who_pushed(self):
        pushed = self.push_over_old()
        write(self.where, "staged.txt", "staged\n")
        git(self.where, "add", "staged.txt")
        self.catch_up(pushed)
        self.assertEqual(self.head(), pushed)
        self.assertEqual(git(self.where, "diff", "--cached", "--name-only"), "staged.txt")
        self.assertEqual(git(self.where, "stash", "list"), "")
        self.assertEqual(self.said(), [f"#199 moved to {pushed[:7]} (pushed by Sam Other); your changes are kept."])

    def test_a_push_with_a_conflicting_change_names_the_files_kept_in_the_stash(self):
        git(self.clone, "checkout", "--quiet", "--detach", self.old)
        write(self.clone, "f.txt", "pushed\n")
        git(self.clone, "commit", "--quiet", "-am", "pushed")
        pushed = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "push", "--quiet", "--force", "origin", f"{pushed}:refs/heads/{BRANCH}")
        write(self.where, "f.txt", "mine\n")
        self.catch_up(pushed)
        self.assertEqual(self.head(), pushed)
        self.assertIn("kept in the stash: f.txt", self.said()[0])

    def test_a_worktree_with_its_own_commit_is_left_and_told_once_for_a_push(self):
        pushed = self.push_over_old()
        write(self.where, "own.txt", "own\n")
        git(self.where, "add", "own.txt")
        git(self.where, "commit", "--quiet", "-m", "own")
        own = self.head()
        self.catch_up(pushed)
        self.catch_up(pushed)
        self.assertEqual(self.head(), own)
        self.assertEqual(len(self.said()), 1)
        self.assertIn("left as it is: it has commits not on GitHub", self.said()[0])

    def test_a_force_push_of_the_head_the_last_check_read_moves_the_worktree_sitting_on_it(self):
        with open(os.path.join(self.config["state_dir"], fixmove.SEEN), "w") as out:
            json.dump({"api#199": {"head": self.old}}, out)
        git(self.clone, "checkout", "--quiet", "--detach", self.old)
        write(self.clone, "g.txt", "amended\n")
        git(self.clone, "add", ".")
        subprocess.run(["git", "-C", self.clone, "commit", "--quiet", "--amend", "-m", "amended"], check=True,
                       env={**os.environ, **PERSON})
        amended = git(self.clone, "rev-parse", "HEAD")
        git(self.clone, "push", "--quiet", "--force", "origin", f"{amended}:refs/heads/{BRANCH}")
        write(self.where, "staged.txt", "staged\n")
        git(self.where, "add", "staged.txt")
        self.catch_up(amended)
        self.assertEqual(self.head(), amended)
        self.assertEqual(git(self.where, "diff", "--cached", "--name-only"), "staged.txt")
        self.assertNotIn("commits not on GitHub", " ".join(self.said()))
        self.assertIn("moved to", self.said()[0])

    def grants_with_session(self):
        grants = devhands.grants_path(self.config, "s1")
        os.makedirs(os.path.dirname(grants))
        with open(grants, "w") as out:
            json.dump({}, out)
        devstart.change(self.config, "API-12", {"pr": "api#199", "ticket": "API-12", "state": "started",
                                                "session": "s1"})
        return grants

    def test_a_worktree_in_the_middle_of_a_rebase_is_left_alone_with_no_word_and_no_base(self):
        grants = self.grants_with_session()
        git(self.where, "checkout", "--quiet", "--detach")
        os.makedirs(os.path.join(self.where, git(self.where, "rev-parse", "--git-path", "rebase-merge")))
        pushed = self.push_over_old()
        self.catch_up(pushed)
        self.assertEqual(self.said(), [])
        with open(grants) as source:
            self.assertEqual(json.load(source).get(guard.BASES, {}), {})

    def test_a_worktree_on_another_branch_is_told_for_a_push_but_gets_no_base(self):
        grants = self.grants_with_session()
        git(self.where, "checkout", "--quiet", "-b", "other")
        pushed = self.push_over_old()
        self.catch_up(pushed)
        self.assertIn("it is on other, not on feature/retry", self.said()[0])
        with open(grants) as source:
            self.assertEqual(json.load(source).get(guard.BASES, {}), {})

    def test_a_push_from_the_worktree_itself_is_the_sessions_own_so_no_base_and_no_message(self):
        grants = devhands.grants_path(self.config, "s1")
        os.makedirs(os.path.dirname(grants))
        with open(grants, "w") as out:
            json.dump({}, out)
        devstart.change(self.config, "API-12", {"pr": "api#199", "ticket": "API-12", "state": "started",
                                                "session": "s1"})
        write(self.where, "mine.txt", "mine\n")
        git(self.where, "add", "mine.txt")
        git(self.where, "commit", "--quiet", "-m", "mine")
        pushed = self.head()
        git(self.where, "push", "--quiet", "--force", "origin", f"HEAD:refs/heads/{BRANCH}")
        write(self.where, "next.txt", "next\n")                  # the session goes on before the next check
        git(self.where, "add", "next.txt")
        git(self.where, "commit", "--quiet", "-m", "next")
        own = self.head()
        self.catch_up(pushed)
        self.assertEqual(self.head(), own)
        self.assertEqual(self.said(), [])
        with open(grants) as source:
            self.assertEqual(json.load(source).get(guard.BASES, {}), {})

    def test_a_worktree_on_the_newest_commit_while_the_cards_hold_the_older_head_gets_no_warning_and_no_message(self):
        git(self.where, "reset", "--quiet", "--hard", self.new)
        self.catch_up(self.old)
        self.assertEqual(self.head(), self.new)
        self.assertEqual(self.said(), [])
        self.assertFalse(os.path.exists(os.path.join(self.config["state_dir"], fixmove.TOLD)))

    def test_a_head_that_did_not_change_is_no_push_so_no_base_and_no_message_even_with_the_session_s_own_commit(self):
        grants = devhands.grants_path(self.config, "s1")
        os.makedirs(os.path.dirname(grants))
        with open(grants, "w") as out:
            json.dump({}, out)
        devstart.change(self.config, "API-12", {"pr": "api#199", "ticket": "API-12", "state": "started",
                                                "session": "s1"})
        git(self.where, "reset", "--quiet", "--hard", self.new)
        self.catch_up(self.new)                              # the head is seen: the worktree is on it
        write(self.where, "own.txt", "own\n")                # a retarget changes the base only; the session rebases
        git(self.where, "add", "own.txt")
        git(self.where, "commit", "--quiet", "-m", "own")
        own = self.head()
        self.catch_up(self.new)
        self.assertEqual(self.head(), own)
        self.assertEqual(self.said(), [])
        with open(grants) as source:
            self.assertEqual(json.load(source).get(guard.BASES, {}), {})

    def test_a_worktree_rebased_by_hand_to_the_same_patch_moves_to_the_head_instead_of_being_left(self):
        git(self.where, "reset", "--quiet", "--hard", self.new)
        git(self.where, "commit", "--quiet", "--amend", "-m", "the change, by hand")
        self.catch_up(self.new)
        self.assertEqual(self.head(), self.new)
        self.assertNotIn("left as it is", "".join(self.said()))

    def test_a_worktree_already_on_the_head_or_none_at_all_is_not_told(self):
        git(self.where, "reset", "--quiet", "--hard", self.new)
        self.catch_up(self.new)
        shutil.rmtree(self.where)
        self.catch_up(self.new)
        self.assertEqual(self.said(), [])


if __name__ == "__main__":
    unittest.main()
