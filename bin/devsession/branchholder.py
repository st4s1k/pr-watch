"""A PR's branch that another worktree of PR Watch's clone still has checked out.

git lets a branch be checked out in one worktree only, so Auto-fix cannot make the PR's own worktree while the story's
implementing session still stands on the branch (2026-10-21). free() steps a clean worktree of a session
(under checkouts/.dev/) off it, detached, work kept; a dirty one, or your own checkout, is never touched: the refusal
names who must step off."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import log  # noqa: E402

DEV = ".dev"                                           # checkouts/<DEV>/: the sessions' worktrees (bin/devhands.py)


def holders(git, clone, branch):
    """The folders where `branch` is checked out, from `git worktree list --porcelain`."""
    listed = git(clone, "worktree", "list", "--porcelain")
    found, folder = [], None
    for line in listed.stdout.splitlines():
        if line.startswith("worktree "):
            folder = line[len("worktree "):]
        elif line == f"branch refs/heads/{branch}" and folder:
            found.append(folder)
    return found


def free(git, config, clone, branch, number, taking):
    """Every worktree but `taking` that has `branch` is stepped off it. "" when all went; else why one cannot, naming
    who must step off. `git(folder, *args)` runs git there (bin/devhands.py git())."""
    sessions = os.path.realpath(os.path.join(config["state_dir"], "checkouts", DEV))
    for folder in holders(git, clone, branch):
        if os.path.realpath(folder) == os.path.realpath(taking):
            continue
        if not os.path.realpath(folder).startswith(sessions + os.sep):
            return "its branch is checked out in your checkout: you must step off it"
        if git(folder, "status", "--porcelain").stdout.strip():
            return (f"its branch is checked out in the session's worktree at {folder}, with uncommitted changes: "
                    "that session must step off it")
        if git(folder, "switch", "--detach", "--quiet").returncode != 0:
            return f"its branch is checked out in the session's worktree at {folder}: that session must step off it"
        log.log_action(config["state_dir"], f"stepped {folder} off {branch} so #{int(number)}'s fix session can take it")
    return ""
