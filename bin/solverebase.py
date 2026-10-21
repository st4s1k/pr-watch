#!/usr/bin/python3
"""The exact rebase Solve hands the fix session (bin/solveconflict.py): `git rebase --onto <main's sha> <the sha the PR's
own commits sit on>`, so bin/handgrants.py lends it (the session may run no other rebase, and no fetch). Read in
pr-watch's own clone, fetched now: the fix session's worktree is of that clone, so it sees the new main at once. The
PR's own commits are the card's count (a PR keeps one commit); the sha under them is the old base, which a squash
merge of the PR it sat on leaves out of main. A PR stacked on merged PRs of yours starts from the newest of their old
heads it sits on, not from under the count: the count reaches the merge base with main, which would replay the merged
PRs' old copies and conflict on them (team-repo #109, 2026-10-20).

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


def merged_heads(config, repo, limit):
    """The last heads of the merged PRs of yours in the repo, newest first; [] when GitHub does not answer."""
    try:
        listed = prwatch.HOST.github.gh(repo["host"], "pr", "list", "-R", repo["repo"], "--author", "@me", "--state",
                                        "merged", "--limit", str(limit), "--json", "number,headRefOid") or []
    except RuntimeError:
        return []
    return [other["headRefOid"] for other in sorted(listed, key=lambda other: -int(other["number"]))]


def stacked_on(where, head, commits, heads):
    """The newest of `heads` among the `commits` just under the head (full sha), or None."""
    walk = git.run(where, "rev-list", f"--max-count={commits + 1}", head)[1].split()[1:]
    return next((sha for sha in walk if sha in heads), None)


def command(config, repo_name, pr, branch):
    """`git rebase --onto <full sha of origin/<branch>> <full sha under the PR's commits>`, or "" when the clone, main or
    the head cannot be read (the hand then goes without it)."""
    where = rebase.clone_holding(prwatch.HOST, config, prwatch.find_repo(config, repo_name), pr["head"])
    head = rebase.session_head(config, repo_name, where, pr["number"], pr["head"]) if where else pr["head"]
    try:
        main = git.must(where, "rev-parse", f"refs/remotes/origin/{branch}") if where else ""
        old = git.must(where, "rev-parse", f"{head}~{pr.get('commits') or 1}") if where else ""
    except RuntimeError:
        return ""
    if where and (pr.get("commits") or 1) > 1:
        heads = merged_heads(config, prwatch.find_repo(config, repo_name), 30)
        old = stacked_on(where, head, pr["commits"], heads) or old
    return f"git rebase --onto {main} {old}" if main and old else ""
