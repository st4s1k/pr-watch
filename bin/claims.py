#!/usr/bin/python3
"""A session claims the PR it works on, or lets it go:

    pr-watch-ctl.sh claim <repo> <pr>       the PR's ticket in its repo is this session's: PR Watch tells it alone
    pr-watch-ctl.sh unclaim <repo> <pr>     this session lets it go: PR Watch never picks it for the PR again

The session is the one that runs the command, found by its process (bin/core/caller.py), never by its folder, branch or
name. A claim beats PR Watch's own pick ("picked by PR Watch" on the card) and another session's claim
(bin/ticketsession.py); the next message goes to it. Run from a terminal (no session), or a claim of a PR merged or
closed (bin/closedpr.py: it says where the ticket's open items are): exit 1 and why.

Why: the maintainer (2026-10-08): "I don't see a robust communication protocol between review and dev sessions";
that day #90's findings went to a session that said in its own window it was not its PR, and PR Watch kept showing
them told.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller  # noqa: E402
from health import api as health  # noqa: E402
import closedpr  # noqa: E402
import devcheckouts  # noqa: E402
import devtell  # noqa: E402
import prwatch  # noqa: E402
import threadcarry  # noqa: E402
import ticketsession  # noqa: E402

NO_SESSION = "run it from the Claude session that works on the PR: no Claude session runs this command"


def claim(config, repo_name, number, who, now=None):
    """(exit code, what to print)."""
    if not who:
        return 1, NO_SESSION
    ok, said = ticketsession.take(config, repo_name, number, who, now)
    if ok:
        devcheckouts.grant(config, repo_name, number, who, now)   # its guard lets it write there from now on
    return (0 if ok else 1), said


def unclaim(config, repo_name, number, who, now=None):
    """(exit code, what to print): the claim goes, and PR Watch never picks this session for the PR again."""
    if not who:
        return 1, NO_SESSION
    ok, said = ticketsession.release(config, repo_name, number, who["session"], now)
    if ok:
        devtell.refuse(config, repo_name, number, who, now or prwatch.clock(), "", [], "unclaimed")
    return (0 if ok else 1), said


COMMANDS = {"claim": claim, "unclaim": unclaim}


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] not in COMMANDS or not args[2].isdigit():
        sys.exit(__doc__)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[1])
    if args[0] == "claim":                              # letting a merged PR go stays allowed
        closedpr.refuse(config, repo, int(args[2]))
    code, said = COMMANDS[args[0]](config, repo["name"], int(args[2]), caller.who(health))
    print(said)
    if code == 0:
        threadcarry.spawn(repo["name"], int(args[2]))   # what waits for the PR's session goes now
    sys.exit(code)


if __name__ == "__main__":
    main()
