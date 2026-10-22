#!/usr/bin/python3
"""Nobody claimed it: with a PR's Auto-fix on, open findings and no session on its ticket, PR Watch waits WAIT for a
session to claim it (bin/claims.py) or for you to give it one on the card, then starts one itself (bin/devstart.py).
"Start a new one" on the card ends the wait at once. A session on the ticket clears it; a wait not looked at for
GAP (Auto-fix was off meanwhile) starts over, and a PR's own goes once it is merged or closed.

Kept in <state_dir>/claimwait.json: {ticket: {"since": when nobody was first seen on it, "seen": its last look}}.

Why: the maintainer (2026-10-08), "ok" to the mockup's "No session has claimed #90 ... With Auto-fix on and no claim
in 10 min, PR Watch starts one."
"""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import clock  # noqa: E402
from core import files  # noqa: E402

FILE = "claimwait.json"                                # in the state folder
WAIT = timedelta(minutes=10)
GAP = timedelta(minutes=30)                            # not looked at for that long: the wait starts over
LONG_AGO = "2000-01-01T00:00:00Z"                      # "Start a new one": the wait is over


def path(config):
    return os.path.join(config["state_dir"], FILE)


def ready(config, ticket, now):
    """True once nobody has been on the ticket for WAIT; the first call starts the wait."""
    kept, stamp = files.read_tables(path(config)).get(ticket) or {}, now.strftime(clock.STAMP)
    since = kept.get("since")
    if not since or kept.get("seen") and now >= clock.parse_stamp(kept["seen"]) + GAP:
        since = stamp
    files.put_key(path(config), ticket, {"since": since, "seen": stamp})
    return now >= clock.parse_stamp(since) + WAIT


def skip(config, ticket, now):
    """"Start a new one" on the card: the next turn starts it."""
    files.put_key(path(config), ticket, {"since": LONG_AGO, "seen": now.strftime(clock.STAMP)})


def clear(config, ticket):
    """A session is on the ticket, or nothing waits: the wait goes."""
    if ticket in files.read_tables(path(config)):
        files.put_key(path(config), ticket, None)


def drop(config, keys):
    """The waits of PRs with no ticket, merged or closed ("<repo>#<PR>"), go."""
    files.drop_keys(path(config), keys)
