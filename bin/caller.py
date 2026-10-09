#!/usr/bin/python3
"""The Claude session that runs a pr-watch command (claim, ack, not-mine, reply): found by its process, never by a
name. The nearest ancestor of this process with a session file of its own (~/.claude/sessions/<pid>.json) runs it, and
its session id names it; the newest process of that id gives its name, folder and socket (bin/health/). Else the
id Claude Code gives a command's environment (CLAUDE_CODE_SESSION_ID); else None: a terminal.

Why: the maintainer (2026-10-08) saw a reply shown as one session's that another session in the same folder had sent:
the card named the session told, not the one that ran the command.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from health import api as health  # noqa: E402
import prwatch  # noqa: E402

DEPTH = 32                                             # ancestors looked at, at most


def parents():
    """{pid: its parent's pid} of every process, from one ps call; {} when ps fails."""
    shown = prwatch.outside(["ps", "-A", "-o", "pid=,ppid="], timeout=5)
    found = {}
    for line in (shown.stdout or "").splitlines() if shown.returncode == 0 else []:
        words = line.split()
        if len(words) == 2 and words[0].isdigit() and words[1].isdigit():
            found[int(words[0])] = int(words[1])
    return found


def ancestors(pid, table):
    """The pids above `pid`, nearest first (table: parents())."""
    above = []
    while pid in table and table[pid] > 1 and table[pid] not in above and len(above) < DEPTH:
        pid = table[pid]
        above.append(pid)
    return above


def session_id(environ=None, table=None, folder=None):
    """The id of the session that runs this process, or None."""
    for pid in ancestors(os.getpid(), parents() if table is None else table):
        found = health.of_pid(pid, folder)
        if found:
            return found
    return (os.environ if environ is None else environ).get("CLAUDE_CODE_SESSION_ID") or None


def who(found=None, environ=None, table=None):
    """{session, name, pid, cwd, socket} of the session that runs this command, or None (a terminal). found:
    health.sessions(), read when not given."""
    session = session_id(environ, table)
    if not session:
        return None
    row = health.newest(session, health.sessions() if found is None else found) or {}
    return {"session": session, "name": row.get("name") or health.named(session) or "an unnamed session",
            "pid": row.get("pid"), "cwd": row.get("cwd"), "socket": row.get("socket")}
