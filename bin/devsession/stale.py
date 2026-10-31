#!/usr/bin/python3
"""A session of PR Watch's own that no record knows ends once its work is over (the turn runs due(), after devend).

A fix session's window ("fix-<KEY>-<repo>-<n>", bin/sessions/; the old "pr-watch+dev-<repo>-<n>" too) whose session has no record in bin/devstart.py (a start that lost its record, or
one the app never saw) is ended when its ticket is closed in Jira's kept read, its PR is merged or closed, and
Claude Code's list shows it idle for IDLE: through devend.close() (window, grants), said once in actions.log. A
ticket or a session that has a record is devend's: it ends it by its own rules.

Why: the maintainer (2026-10-24): a session on a closed subtask, its PR merged, idle four days, its folder gone,
still showed "Fixing #107" on My tickets and was ended by hand: no record meant nobody ended it.
"""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import closedpr  # noqa: E402
import devend  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import prwatch  # noqa: E402
from cards.api import ticketkey  # noqa: E402
from sessions import api as sessions  # noqa: E402
from tickets.api import read  # noqa: E402

IDLE = timedelta(hours=1)                              # idle this long: nobody is coming back to it


def due(config, now, found, state=closedpr.state):
    """The windows of PR Watch's sessions with no record that are over, ended. found(): Claude Code's session list
    (None: no list). state(repo, number): closedpr.state()'s. Returns what to log."""
    listed = found()
    if not listed:
        return []
    known = devstart.read(config)
    said = []
    for row in listed:
        if row["busy"] or not row.get("by_pr_watch") or (sessions.read(row.get("tmux")) or {}).get("job") != "fix":
            continue
        waited = prwatch.parse_stamp(row["since"]) if row.get("since") else None
        if not waited or now < waited + IDLE:
            continue
        ticket, repo_name, number = identity(config, row)
        if not ticket or any(one.get("session") == row["session"] or key == ticket for key, one in known.items()):
            continue
        if ticket not in read.done_keys(config["state_dir"]) or not state(devhands.watched(config, repo_name), number):
            continue
        hours = int((now - waited).total_seconds() // 3600)
        kept = {"session": row["session"], "name": row["name"], "tmux": row["tmux"], "pr": f"{repo_name}#{number}",
                "ticket": ticket}
        devend.close(config, ticket, kept, "ticket closed, PR merged, idle", now)
        said.append(f"{repo_name} #{number}: the session on {ticket} ended: ticket closed, PR merged or closed, "
                    f"idle {hours} h")
    return said


def identity(config, row):
    """(ticket key, repo name, PR number) a window's session works on, from its window's name (bin/sessions/: its
    ticket, else the first key of Claude's name for a name from before); (None, None, None) when it does not say."""
    found = sessions.read(row["tmux"], [one["name"] for one in config.get("repos") or []])
    keys = ticketkey.keys("title", row["name"])
    ticket = (found or {}).get("ticket") or (keys[0] if keys else None)
    if not found or found["job"] != "fix" or not found["repo"] or found["pr"] is None or not ticket:
        return None, None, None
    return ticket, found["repo"], found["pr"]
