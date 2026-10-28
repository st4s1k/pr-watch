#!/usr/bin/python3
"""PR Watch's own session never fixes over work of yours. While your own checkout of the repo (its Local folder in
the config, repos[].folder) has commits on the PR's branch that are not on GitHub, uncommitted changes in a checkout of
that branch, or a rebase of it under way (the rebase feature's local_problem(), as Auto-rebase reads it), Auto-fix
does not start its own session for the PR's ticket (bin/devstart.py: a held start, while any PR of the ticket is held)
and does not push what a running one staged (bin/pushfixes.py: a held push). Either is a call on the card (Needs you) that
says why; once it is cleared, the next turn starts the session, and PR Watch pushes what it stages. A branch of yours that is only
behind, at a commit GitHub had (PR Watch's clone holds it: a head before a force-push, PR Watch's own among them), is
not held: nothing of it is lost. A repo with no folder set, or no clone of PR Watch's yet: nothing to look at.

Why: the maintainer (2026-10-09), on PR Watch's own session fixing and pushing a PR when no session of yours answers:
"It holds, as a call on the card, while your copy has unpushed work on that branch" (specs/own-fixer.md, "Holds").
"""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import git as coregit  # noqa: E402
from rebase import api as rebase  # noqa: E402

START = "Not fixed by PR Watch: {why}. Its own session starts once that is cleared"
PUSH = "{why}: PR Watch's own session pushes once that is cleared"


def problem(config, repo_name, review):
    """Why your checkout holds PR Watch's own session off the PR's branch ("your local branch … has commits not on
    GitHub"), or None. review: the PR's private review (its branch and head)."""
    repo = next((one for one in config.get("repos") or [] if one.get("name") == repo_name), None)
    branch, head = (review or {}).get("branch"), (review or {}).get("head")
    clone = coregit.clone_folder(config["state_dir"], repo_name)
    folder = rebase.local_folder(repo) if repo else None
    if not folder or not branch or not head or not os.path.isdir(clone):
        return None
    local = rebase.local_tip(folder, branch)
    found = rebase.local_problem(repo, clone, branch, local if local and was_on_github(clone, local) else head)
    return found[1] if found else None                   # a tip GitHub had stands for the head: behind, not unpushed


def was_on_github(clone, sha):
    """True when PR Watch's clone, which fetches only from GitHub, holds the commit. A commit it lacks is not fetched
    to answer (GIT_NO_LAZY_FETCH): the clone is partial, and every turn of a hold asks."""
    return coregit.run(clone, "cat-file", "-e", f"{sha}^{{commit}}", env={"GIT_NO_LAZY_FETCH": "1"}, timeout=10)[0] == 0


def first(config, prs):
    """problem() of the first of these PRs ([(repo, PR, its private review)]) that is held, or None."""
    return next((why for repo_name, _, review in prs for why in [problem(config, repo_name, review)] if why), None)
