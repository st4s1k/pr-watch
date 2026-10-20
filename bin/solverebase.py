#!/usr/bin/python3
"""The exact rebase Solve hands the fix session (bin/solveconflict.py): `git rebase --onto <main's sha> <the sha the PR's
own commits sit on>`, so bin/handgrants.py lends it (the session may run no other rebase, and no fetch). Read in
pr-watch's own clone, fetched now: the fix session's worktree is of that clone, so it sees the new main at once. The
PR's own commits are the card's count (a PR keeps one commit); the sha under them is the old base, which a squash
merge of the PR it sat on leaves out of main.

Why: the maintainer's PR 108 sat on #107; after #107 merged, Solve handed "rebase on main" with no command, nothing was
lent, and the fix session was refused `git fetch` and `git rebase` for 40 min (2026-10-20).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
from core import git  # noqa: E402
from rebase import api as rebase  # noqa: E402


def command(config, repo_name, pr, branch):
    """`git rebase --onto <full sha of origin/<branch>> <full sha under the PR's commits>`, or "" when the clone, main or
    the head cannot be read (the hand then goes without it)."""
    where = rebase.clone_holding(prwatch.HOST, config, prwatch.find_repo(config, repo_name), pr["head"])
    try:
        main = git.must(where, "rev-parse", f"refs/remotes/origin/{branch}") if where else ""
        old = git.must(where, "rev-parse", f"{pr['head']}~{pr.get('commits') or 1}") if where else ""
    except RuntimeError:
        return ""
    return f"git rebase --onto {main} {old}" if main and old else ""
