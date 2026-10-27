"""Does the session a kept record names run: the one answer for the readers of devstarts.json (a fix session's start)
and the chat records, whose "started" is only what was true at the start (DECISIONS: "A session is live while its
process runs…"). The record's session id, or its tmux window (a /clear gives the process a new id), finds Claude Code's
file(s) for it (sessionlist.files_of()) and core/alive.py says whether the process runs: True, False, or None (unknown: ps failed and kill -0 found the process, or this Mac has
no session list). A record younger than COMING_UP only starts its process: unknown, not dead. A reader that waits on
a session, or tells it, goes on `is not False`; one that only skips the dead tests `is False`."""
from __future__ import annotations

import os
import sys
from datetime import timedelta
from typing import Any, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import alive, clock  # noqa: E402
from health import sessionlist  # noqa: E402

COMING_UP = timedelta(minutes=2)                       # a record this young may have no session file yet


def coming_up(record: Mapping[str, Any]) -> bool:
    """True while the record is younger than COMING_UP, by its newest stamp ("at", "last")."""
    now = clock.clock()
    ages = [age for age in (clock.since(record.get(name), now) for name in ("at", "last")) if age is not None]
    return bool(ages) and min(ages) < COMING_UP.total_seconds()


def process(record: Mapping[str, Any]) -> Optional[bool]:
    """True while a process of the record's session id runs, False when none does, None when it cannot be told."""
    if not os.path.isdir(os.path.expanduser(sessionlist.FOLDER)):
        return None
    files = sessionlist.files_of(record.get("session"), tmux=str(record.get("tmux") or "")) if record.get("session") else []
    found = alive.alive_pids({data["pid"]: data.get("procStart") for data in files})
    if any(one is True for one in found.values()):
        return True
    if any(one is None for one in found.values()) or coming_up(record):
        return None
    return False


def of(record: Mapping[str, Any]) -> Optional[bool]:
    """process() for a record that says "started"; False for any other state."""
    return process(record) if record.get("state") == "started" else False
