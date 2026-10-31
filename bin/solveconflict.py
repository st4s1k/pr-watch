#!/usr/bin/python3
"""Solve, on the conflict's row of a My PRs card (dashboard/ui/rebase/): the conflict gets its own session
(bin/conflictsession/): PR Watch rebases the PR in a worktree of its own, a conflict it has seen solved before is
replayed (git rerere) and pushed, any other starts `conflict-<ticket>-<repo>-<pr>` with the conflict as its one job.
It stages its resolution and says so; PR Watch continues the rebase and pushes with a lease. Nothing is handed to a
session that is working on something else. Once per (main, PR head): a second press while a session is on it starts
nothing. The row says who has it: card().

With the switch "Solve conflicts by itself" on (by default), My PRs' check does the press itself on each PR of yours in
conflict with main (by_itself()), once per (main, PR head); a start that waited for the branch (another job held it), died or lost its window
is tried again at the next check. A session on the conflict finishes it whatever main does meanwhile. Off, a conflict waits for your Solve.

Why: the maintainer, 2026-10-13, "I think your picks are reasonable" (Solve rebases and fixes the conflict); the same
day, "a conflict with main is solved by itself" (the flow's thought experiment); 2026-10-27, "A conflict session
replaces both" (the handed change and the suggestion pass).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import prwatch  # noqa: E402
from conflictsession import api as conflictsession  # noqa: E402
from rebase import api as rebase  # noqa: E402

KEY = "solve_conflicts"                                # settings: {"on": bool}, on by default
BY = "Solve"                                           # who started it, on the card and in the log
HELD = "waits"                                         # a record's state while another job held the branch


def on(config):
    """True unless the switch "Solve conflicts by itself" is turned off."""
    return (config.get(KEY) or {}).get("on") is not False


def conflict_of(config, repo_name, pr):
    """{branch, main, files, after} of the PR's conflict at its head, or None when it has none."""
    found = rebase.conflict_card(prwatch.HOST, config, repo_name, pr["number"], pr["head"]) or {}
    behind = pr.get("behindMain") or {}
    if not found and not behind.get("conflicts"):
        return None
    return {"branch": behind.get("branch") or found.get("branch") or "main",
            "main": (behind.get("main") or found.get("main") or "")[:7], "files": found.get("files") or [],
            "after": found.get("after") or []}


def key_of(conflict, pr):
    return f"{conflict['main']}@{pr['head']}"


def card(config, repo_name, pr):
    """The conflict row's {who, at} while a session is on it, else None."""
    kept = conflictsession.on_it(config, repo_name, pr["number"], prwatch.clock())
    return conflictsession.card(kept) if kept else None


def solve(config, repo_name, pr, now=None):
    """The press: (ok, message)."""
    number, now = pr["number"], now or prwatch.clock()
    conflict = conflict_of(config, repo_name, pr)
    if not conflict:
        return False, f"{repo_name} #{number}: no conflict to solve"
    key = key_of(conflict, pr)
    kept = conflictsession.on_it(config, repo_name, number, now)
    if kept:
        return True, f"{repo_name} #{number}: {conflictsession.card(kept)['who']} is on it already"
    conflictsession.claim(devhands.SESSION_TOP, config, repo_name, pr, key, now)
    return True, f"{repo_name} #{number}: its conflict goes to a conflict session"


def by_itself(config, repo_name, pr, now=None):
    """My PRs' check: Solve on the PR's conflict with main when the switch is on and this (main, head) has no session
    yet (or its start waited for the branch); a PR built on another (no main head: its conflict is the stack's,
    bin/stackhand.py) is left. One line in actions.log when it starts."""
    conflict = conflict_of(config, repo_name, pr) if on(config) else None
    if not conflict or not conflict["main"]:
        return
    now = now or prwatch.clock()
    kept = conflictsession.of(config["state_dir"], repo_name, pr["number"])
    again = kept.get("state") == HELD or kept.get("state") in conflictsession.ON_IT   # waited, or died: on_it() says
    if conflictsession.on_it(config, repo_name, pr["number"], now) \
            or kept.get("key") == key_of(conflict, pr) and not again:
        return
    ok, said = solve(config, repo_name, pr, now)
    prwatch.log_action(config["state_dir"], f"{repo_name} #{pr['number']}: {BY} by itself: {said}")
