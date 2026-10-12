#!/usr/bin/python3
"""After PR Watch's own session pushed a PR's fixes (its push seen: bin/pushseen.py keeps it as its own), a session of
yours on the PR's branch whose checkout does not have that push hears once, at its prompt (bin/threadhint.py): "PR
Watch pushed <sha> on <branch>: pull before you work". The push folded the fixes into the PR's one commit and
force-pushed it, so a copy made before it is behind, and work on it would land on the old commit. The session that
pushed hears nothing, nor one whose checkout has the push (pulled, or more on top of it), nor one you stopped telling
about the PR or that said it is not its (bin/devtell.py); once the PR's head moves on (a later push), nobody does.

Why: the maintainer (2026-10-09) agreed PR Watch's own session pushes when no session of yours answers;
specs/own-fixer.md, "After its push": "The dev session, if one opens later on that branch, is told".
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import git as coregit  # noqa: E402
import devtell  # noqa: E402
from fixpush import api as fixpush  # noqa: E402

TEXT = ("PR Watch pushed {sha} on {branch}: pull before you work. Its own session folded the fixes of {repo} #{pr} "
        "into the PR's commit, so your copy is behind.")


def line(config, repo_name, number, review, session, folder, once):
    """The note for `session` in `folder` (a checkout of the PR's branch), or "": while the push is the PR's head that
    its private review (`review`) is at. once(sha): True the first time this session would hear of that push (the
    hook's heard list)."""
    pushed, tell = fixpush.of(config["state_dir"], repo_name, number).get("pushed") or {}, devtell.of(config,
                                                                                                    repo_name, number)
    sha = pushed.get("sha") or ""
    if not pushed.get("own") or pushed["own"] == session or not sha or sha != (review or {}).get("head") \
            or devtell.stopped_for(tell, session) or devtell.refused(tell, session) \
            or coregit.contains(folder, sha) or not once(sha):
        return ""
    return TEXT.format(sha=sha[:7], branch=review.get("branch") or "its branch", repo=repo_name, pr=int(number))
