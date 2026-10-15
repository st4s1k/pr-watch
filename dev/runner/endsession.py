#!/usr/bin/python3
"""Ends Claude sessions the dev board's Sessions card names: End on a row, or Clean up on its title (the maintainer,
2026-10-15: "expand that and see all session, inspect them, end them if eneded, or ask you to end them, clean-up").
Each pid is ended only while it is still that session, the agreed live rule: a claude process runs by that pid, its
record (~/.claude/sessions/<pid>.json, or CLAUDE_CONFIG_DIR's) still names that session id, and the process started
no later than the record says it did (a crashed session leaves its record, and its pid may go to another program).
The board's reader lists a session by the same rule (devboard/hooks/reader/sessions.ts).

    endsession.py <pid> <session id> [<pid> <session id> ...]

One line each: "ended <pid>", "gone <pid>" (no longer that session: nothing ended) or "failed <pid>: <why>".
Exits 0 when none failed.
"""
import json
import os
import re
import signal
import subprocess
import sys
import time

SLACK = 60                          # seconds: the process starts a little before it writes its record
CLAUDE = re.compile(r"(^|/)claude( |$)")   # its command, as the reader's procs table reads it


def config_dir():
    return os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")


def record(pid):
    """The session record of <pid>, {} when none or half-written."""
    try:
        with open(os.path.join(config_dir(), "sessions", str(pid) + ".json")) as f:
            r = json.load(f)
        return r if isinstance(r, dict) else {}
    except (OSError, ValueError):
        return {}


def seconds(etime):
    """ps's elapsed time, [[dd-]hh:]mm:ss, in seconds; None when not one."""
    days, _, clock = etime.strip().rpartition("-")
    try:
        parts = [int(p) for p in clock.split(":")]
        days = int(days or 0)
    except ValueError:
        return None
    if len(parts) not in (2, 3):
        return None
    total = 0
    for p in parts:
        total = total * 60 + p
    return days * 86400 + total


def claude_for(pid):
    """How long the claude process <pid> has run, in seconds; None when no claude runs by that pid."""
    out = subprocess.run(["ps", "-o", "etime=,command=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    etime, _, command = out.partition(" ")
    return seconds(etime) if CLAUDE.match(command.strip()) else None


def still(pid, sid, now=None):
    """Whether <pid> is still the session <sid>: a claude runs by it, its record names <sid>, it started no later."""
    r = record(pid)
    if not sid or r.get("sessionId") != sid:
        return False
    ran = claude_for(pid)
    if ran is None:
        return False
    started = r.get("startedAt")
    if not isinstance(started, (int, float)):
        return False
    now = time.time() if now is None else now
    return now - ran <= started / 1000 + SLACK


def end(pid, sid):
    """One line for <pid>: ended, gone or failed."""
    if not still(pid, sid):
        return "gone " + pid
    try:
        os.kill(int(pid), signal.SIGTERM)
    except (OSError, ValueError) as err:
        return "failed " + pid + ": " + str(err)
    return "ended " + pid


def main(args):
    if not args or len(args) % 2:
        print(__doc__.split("\n\n")[1].strip(), file=sys.stderr)
        return 2
    lines = [end(args[i], args[i + 1]) for i in range(0, len(args), 2)]
    print("\n".join(lines))
    return 1 if any(line.startswith("failed ") for line in lines) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
