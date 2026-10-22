#!/usr/bin/python3
"""The lines after the head of the first message to a session about a PR (bin/devtell.py first() and carried()): why the
PR is its own, from the PR's ticket in its repo (bin/ticketsession.py of_pr()) and how the ticket came to the session
(its record's "claimed": it claimed it, you gave it on a card, or PR Watch picked it); and, when the session's checkout
is not on the PR's branch, to fix the PR in a worktree of that branch and leave its checkout as it is. Not for PR
Watch's own session: its first line names its worktree (bin/devcheckouts.py).

Why: on 2026-10-12 a session of the maintainer's on a story, its checkout on another subtask's branch with work in
it, was told the findings of a PR of the same story by the PR's number and branch alone. It said "not mine" (its
checkout was on another branch), and the maintainer had to ask it "isn't it <the story's label>?". The repo: a session
holds a story in one repo only (bin/devsession/tiekey.py), so the line says which.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devcheckouts  # noqa: E402
from tickets.api import ticketlabels  # noqa: E402
from devsession.api import ticketnames  # noqa: E402
import ticketsession  # noqa: E402

HOW = {"session": "you claimed it", "card": "you were given it on its card",
       None: "PR Watch picked you as the first session on it"}   # the record's "claimed"
PART = "#{pr} is {own}, part of {story}{label}, the story you are on in {repo}: {how}."
STORY = "#{pr} is {story}{label}, the story you are on in {repo}: {how}."
KEY = "#{pr} is {story}{label} in {repo}: {how}."      # its story not known yet: its own key stands in for it
NO_TICKET = "#{pr} names no ticket, so it is a story of its own: {how}."
CHECKOUT = "Your checkout is on {at}: fix this PR in a worktree of {branch} and leave your checkout as it is."
ELSEWHERE = ("Your folder is not a checkout of {repo}: fix this PR in a worktree of {repo}'s {branch} and leave "
             "your folder as it is.")


def lines(config, repo_name, number, review, target):
    """The lines for `target` (a row placed() gave: {session, cwd, tmux, repo, branch}) about the PR whose private
    review is `review`, one per line, or "" for PR Watch's own session."""
    ticket = ticketsession.of_pr(config, repo_name, number, review)
    kept = ticketsession.record(config, ticket)
    if devcheckouts.is_fixer(config, kept, target):
        return ""
    claimed = kept.get("claimed") if kept.get("session") == target.get("session") else None
    how = HOW.get(claimed, HOW[None])
    said = [why(config, repo_name, number, ticket, how), where(repo_name, (review or {}).get("branch"), target)]
    return "\n".join(line for line in said if line)


def why(config, repo_name, number, ticket, how):
    """How the PR is the session's: its own key, its story and its label, the repo, then how the session got it."""
    story = ticket["ticket"]
    if not story:
        return NO_TICKET.format(pr=int(number), how=how)
    own = next(iter(sorted(ticket["keys"] - {story})), story)
    label = next(iter(ticketlabels.of(config, story)), None)
    words = PART if own != story else STORY if ticketnames.story_known(config, ticket) else KEY
    return words.format(pr=int(number), own=own, story=story, repo=repo_name, how=how,
                        label=f" ({label})" if label else "")


def where(repo_name, branch, target):
    """Where to fix the PR when the session's checkout is not on its branch, or "" (on it, or not known)."""
    if not branch or "branch" not in target:
        return ""
    if target.get("repo") != repo_name:
        return ELSEWHERE.format(repo=repo_name, branch=branch)
    return "" if target["branch"] == branch else CHECKOUT.format(at=target["branch"] or "no branch", branch=branch)
