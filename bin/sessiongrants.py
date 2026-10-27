#!/usr/bin/python3
"""What PR Watch's own sessions hold under the PR Watch that runs now, written at each check into each running
session's file of what it is given after its launch (devhands.grants_path(), its entry guard.NOW), which its guard
reads at each call (guard.grown()): Auto-fix's session gets the words of pr-watch-ctl.sh this release gives it
(fixtools.CTL_WORDS); the session on a ticket, the keys it comments on and moves in Jira, its ticket's family
(ticketstart.family_keys(): the subtasks its start kept and the ones My tickets' kept read has now). So a session
started before an update gets what the update gives, without a restart.

Why: on 2026-10-16, under v1.174.12, a ticket's fix session started before v1.174.10 was refused `change-done`: the
words were fixed in its --settings at its launch, so the change it was handed could not be marked done. Under
v1.174.6, a story's session started under v1.174.5 was refused a comment on its own subtask: its launch had no Jira
keys.
Why: on 2026-10-19, under v1.182.0, a ticket's own session fixing its PR (`<KEY> · Fixing #107`) was refused
`change-done` after v1.175.0: only Auto-fix's session got the words; the ticket's got Jira keys alone.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import devstart  # noqa: E402
import fixtools  # noqa: E402
import ticketstart  # noqa: E402
from core import files  # noqa: E402
from guard import api as guard  # noqa: E402
from tickets import api as tickets  # noqa: E402
from health import api as health  # noqa: E402


def held_now(config):
    """{session id: what it holds now} of each of PR Watch's sessions that runs: Auto-fix's, its words; the one on a
    ticket, its family's keys and the same words (it fixes its PR too)."""
    fixers = {kept["session"]: {"ctl_words": list(fixtools.CTL_WORDS)} for kept in devstart.read(config).values()
              if health.live(kept) is not False and kept.get("session")}
    return {**fixers, **{record["session"]: {"jira_keys": family(config, story, record),
                                                         "ctl_words": list(fixtools.CTL_WORDS)}
                         for story, record in tickets.started(config["state_dir"]).items()
                         if record.get("session") and record.get("key")}}


def family(config, story, record):
    """The keys the session on ticket record["key"] of `story` comments on and moves now."""
    subtasks = [*(record.get("subtasks") or []), *tickets.subtasks_kept(config["state_dir"], story)]
    return ticketstart.family_keys(record["key"], story, subtasks)


def write(config):
    """Each running session's entry guard.NOW set to held_now()'s, where it changed."""
    for session, held in held_now(config).items():
        path = devhands.grants_path(config, session)
        if files.read_tables(path).get(guard.NOW) != held:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            files.put_key(path, guard.NOW, held)


def register(host):
    """write() after each check."""
    host.on("check", lambda config, state_dir, at: write(dict(config, state_dir=state_dir)))
