#!/usr/bin/python3
"""You are on a ticket, or you let it go, for the ticket board or any tool (bin/tickets/claims.py):

    pr-watch-ctl.sh claim-ticket <KEY>     PR Watch starts nothing on it, and its own session on it stops before its
                                           next step; its branch and worktree stay
    pr-watch-ctl.sh unclaim-ticket <KEY>   PR Watch may start on it again

My tickets' row then says "You claimed it", with who ran the command in its hover: the Claude session that runs it
(bin/core/caller.py), else the tool that set PR_WATCH_BY, else "a terminal". A key that is no Jira key: exit 2 and why.

Why: the maintainer, 2026-10-09, on Start on a ticket: "I'll leave it up to you to improve and brainstorm about it";
a critic and a rival designer argued over the first draft and put a claim before any PR exists, so PR Watch never
starts on a ticket someone is on (specs/mytickets-design.png).
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import caller, clock  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
from tickets import api as tickets  # noqa: E402

CTL = "pr-watch-ctl"                                   # the PR_WATCH_BY pr-watch-ctl.sh sets when none was: nobody named


def claimer(environ=None, session=None):
    """Who claims, as the row's hover names them: the Claude session that runs the command (caller.who()), else the
    tool PR_WATCH_BY names, else "a terminal"."""
    if session:
        return session["name"]
    named = (os.environ if environ is None else environ).get("PR_WATCH_BY") or ""
    return named if named and named != CTL else "a terminal"


def claim(state_dir, key, at, by):
    """(exit code, what to print)."""
    new, kept = tickets.claim(state_dir, key, by, at)
    if new:
        return 0, f"{key}: claimed. PR Watch starts nothing on it; its own session on it stops before its next step."
    return 0, f"{key}: claimed already, by {kept['by']} since {clock.when(kept['at'], at)}."


def unclaim(state_dir, key, at, by):
    """(exit code, what to print)."""
    gone = tickets.unclaim(state_dir, key)
    return 0, (f"{key}: let go. PR Watch may start on it again." if gone else f"{key}: nobody claimed it.")


COMMANDS = {"claim-ticket": claim, "unclaim-ticket": unclaim}


def run(state_dir, args, at, by):
    """(exit code, what to print) for claim-ticket or unclaim-ticket and a key; by: claimer()'s name."""
    if len(args) != 2 or args[0] not in COMMANDS:
        return 2, __doc__
    try:
        return COMMANDS[args[0]](state_dir, args[1], at, by)
    except ValueError as wrong:
        return 2, str(wrong)


def main():
    code, said = run(prwatch.load()["state_dir"], sys.argv[1:], clock.clock(), claimer(session=caller.who(health)))
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    main()
