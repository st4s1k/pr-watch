#!/usr/bin/python3
"""Solve, on the conflict's row of a My PRs card (dashboard/ui/rebase/): the conflict goes to the PR's session as a
change to make (bin/handchange.py, as `pr-watch-ctl.sh change` hands one): "PR <n> conflicts with main after <what
merged>: rebase on main, fix the conflicts, run the tests, push with a lease", with the conflict pass's notes per file
when there are. The ticket's session gets it at once (as Send to my session tells it, bin/devtell.py); with no session
of yours on the ticket, PR Watch's own session takes it (as Auto-fix starts it, bin/devstart.py: the PR's Auto-fix is
turned on and the 10 min wait for a claim skipped), its push following the PR's Auto-push. Once per (main, PR head):
a second press while it is on it hands nothing. The row says who has it: card().

With the switch "Solve conflicts by itself" on (by default), My PRs' check does the press itself on each PR of yours in
conflict with main (by_itself()), once per (main, PR head) even after its change is done; off, a conflict waits for
your Solve.

Why: the maintainer, 2026-10-13, "I think your picks are reasonable" (Solve sends the conflict to your session to
rebase and fix); the same day, "a conflict with main is solved by itself" (the flow's thought experiment).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from devsession.api import claimwait  # noqa: E402
import devtell  # noqa: E402
import handchange  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import solverebase  # noqa: E402
import ticketsession  # noqa: E402
from handed import api as handed  # noqa: E402
from health import api as health  # noqa: E402
from rebase import api as rebase  # noqa: E402

KEY = "solve_conflicts"                                # settings: {"on": bool}, on by default
SAID = "solve"                                         # tell.json: {key: "<main>@<head>", id: its change, at}
BY = "Solve"                                           # who hands it, on the card and in the message
WHY = "Solve on its My PRs card"
WHAT = "PR {pr} conflicts with {branch}{after}: rebase on {branch}, fix the conflicts, run the tests, push with a lease."
FILES = " It conflicts in {files}."
NOTES = " The conflict pass's notes per file: {notes}"
RUN = " Run exactly: {command}"                        # the rebase PR Watch lends the session (bin/handgrants.py)
OWN = "PR Watch's own session"
FIX_OFF = "; no session of yours on it, and Fix is off in My PRs' flow: open a session on it"


def on(config):
    """True unless the switch "Solve conflicts by itself" is turned off."""
    return (config.get(KEY) or {}).get("on") is not False


def conflict_of(config, repo_name, pr):
    """{branch, main, files, after, suggestions} of the PR's conflict at its head, or None when it has none."""
    found = rebase.conflict_card(prwatch.HOST, config, repo_name, pr["number"], pr["head"]) or {}
    behind = pr.get("behindMain") or {}
    if not found and not behind.get("conflicts"):
        return None
    return {"branch": behind.get("branch") or found.get("branch") or "main",
            "main": (behind.get("main") or found.get("main") or "")[:7], "files": found.get("files") or [],
            "after": found.get("after") or [], "suggestions": found.get("suggestions")}


def text(number, conflict, command=""):
    """The change's words: what to do, the files, the conflict pass's notes, the rebase to run."""
    after = f" after {', '.join(conflict['after'])} merged" if conflict["after"] else ""
    return WHAT.format(pr=number, branch=conflict["branch"], after=after) \
        + (FILES.format(files=", ".join(conflict["files"])) if conflict["files"] else "") \
        + (NOTES.format(notes=conflict["suggestions"]) if conflict["suggestions"] else "") \
        + (RUN.format(command=command) if command else "")


def on_it(config, repo_name, number, key):
    """The Solve kept for this conflict (key: "<main>@<PR head>") while its change is not done, else None."""
    kept = devtell.of(config, repo_name, number).get(SAID) or {}
    change = handed.of(config["state_dir"], repo_name, number).get(kept.get("id")) or {}
    return kept if kept.get("key") == key and change and not change.get("done") else None


def who(config, repo_name, number):
    """The session that has it: the one told about the PR, else PR Watch's own."""
    return (devtell.of(config, repo_name, number).get("told") or {}).get("name") or OWN


def card(config, repo_name, pr):
    """The conflict row's {who, at} while a Solve is on it, else None."""
    behind = pr.get("behindMain") or {}
    kept = on_it(config, repo_name, pr["number"], f"{(behind.get('main') or '')[:7]}@{pr['head']}")
    return {"who": who(config, repo_name, pr["number"]), "at": kept["at"]} if kept else None


def own_session(config, repo_name, number, review, now):
    """Nobody of yours on the ticket: PR Watch's own session takes it at its next turn. Returns the toast's end."""
    if not myprs.auto_fix_enabled(config):
        return FIX_OFF
    if not myprs.auto_fix_on(config, repo_name, number):
        myprs.put_auto_fix(config, repo_name, number, True, f"dashboard: {WHY}")
    ticket = ticketsession.of_pr(config, repo_name, number, review)
    if ticket["key"]:
        claimwait.skip(config, ticket["key"], now)
    return f"; {OWN} takes it"


def solve(config, repo_name, pr, now=None, sessions=None):
    """The press: (ok, message). sessions: Claude Code's session list (health.sessions() when None)."""
    number, now = pr["number"], now or prwatch.clock()
    conflict = conflict_of(config, repo_name, pr)
    if not conflict:
        return False, f"{repo_name} #{number}: no conflict to solve"
    key = f"{conflict['main']}@{pr['head']}"
    if on_it(config, repo_name, number, key):
        return True, f"{repo_name} #{number}: {who(config, repo_name, number)} is on it already"
    review = selfreview.read(config, repo_name, number) or {}
    chosen = ticketsession.chosen(config, repo_name, number, review,
                                  health.sessions() if sessions is None else sessions)
    command = solverebase.command(config, repo_name, pr, conflict["branch"]) if conflict["main"] else ""
    code, said = handchange.hand(config, repo_name, number, text(number, conflict, command), WHY, BY, now)
    if code:
        return False, said
    devtell.change(config, repo_name, number, {SAID: {"key": key, "id": said.split(":")[0],
                                                      "at": now.strftime(prwatch.STAMP)}})
    there = ticketsession.told(chosen)
    if there:
        return True, f"{repo_name} #{number}: its conflict to {health.label(there[0], 'your session')}"
    return True, f"{repo_name} #{number}: its conflict handed" + own_session(config, repo_name, number, review, now)


def by_itself(config, repo_name, pr, now=None, sessions=None):
    """My PRs' check: Solve on the PR's conflict with main when the switch is on and this (main, head) was not handed
    before; a PR built on another (no main head: its conflict is the stack's, bin/stackhand.py) is left. One line in
    actions.log when it hands."""
    conflict = conflict_of(config, repo_name, pr) if on(config) else None
    key = conflict and f"{conflict['main']}@{pr['head']}"
    if not conflict or not conflict["main"] or (devtell.of(config, repo_name, pr["number"]).get(SAID) or {}).get("key") == key:
        return
    ok, said = solve(config, repo_name, pr, now, sessions)
    prwatch.log_action(config["state_dir"], f"{repo_name} #{pr['number']}: Solve by itself: {said}")
