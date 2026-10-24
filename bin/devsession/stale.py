#!/usr/bin/python3
"""A session of PR Watch's own that no record knows ends once its work is over (the turn runs due(), after devend).

A window "pr-watch+dev-<repo>-<n>" whose session has no record in bin/devstart.py (a start that lost its record, or
one the app never saw) is ended when its ticket is closed in Jira's kept read, its PR is merged or closed, and
Claude Code's list shows it idle for IDLE: through devend.close() (window, grants), said once in actions.log. A
ticket or a session that has a record is devend's: it ends it by its own rules.

Why: the maintainer (2026-10-24): a session on a closed subtask, its PR merged, idle four days, its folder gone,
still showed "Fixing #107" on My tickets and was ended by hand: no record meant nobody ended it.
"""
import os
import re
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
from cards import ticketkey  # noqa: E402
from tickets import read  # noqa: E402

IDLE = timedelta(hours=1)                              # idle this long: nobody is coming back to it
PR_IN_NAME = re.compile(r"#(\d+)")                     # "API-4814 · Fixing #107"


def due(config, now, found, state=closedpr.state):
    """The windows of PR Watch's sessions with no record that are over, ended. found(): Claude Code's session list
    (None: no list). state(repo, number): closedpr.state()'s. Returns what to log."""
    listed = found()
    if not listed:
        return []
    known = devstart.read(config)
    said = []
    for row in listed:
        if not row.get("tmux", "").startswith(devhands.PREFIX) or row["busy"] or not row.get("by_pr_watch"):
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
    """(ticket key, repo name, PR number) a window's session works on, from its name ("KEY · Fixing #107") and its
    window ("pr-watch+dev-<repo>-<n>"); (None, None, None) when either does not say."""
    keys, number = ticketkey.keys("title", row["name"]), PR_IN_NAME.search(row["name"])
    tail = row["tmux"][len(devhands.PREFIX):]
    names = [one["name"] for one in config.get("repos") or [] if tail.startswith(f"{one['name']}-")]
    if not keys or not number or not names:
        return None, None, None
    return keys[0], max(names, key=len), int(number.group(1))
