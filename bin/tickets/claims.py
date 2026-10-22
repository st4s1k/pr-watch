"""Your claims on tickets: you are on the ticket, so PR Watch keeps off it. Kept in <state_dir>/tickets/claims.json,
written whole: {KEY: {"by": who claimed it, "at": when}}. A claim makes PR Watch's own session on the ticket, or on
a subtask of the story claimed, stop before its next step (work.py refuses its step and its question: Claimed) and
keeps its branch and worktree; `pr-watch-ctl.sh claim-ticket` and `unclaim-ticket` (bin/tickets/ticketclaim.py) set it, for
the ticket board or any tool."""
from __future__ import annotations

import os
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from tickets import fields, keys  # noqa: E402

FILE = "claims.json"


class Claimed(Exception):
    """PR Watch's own session may not go on: you claimed ticket `key` (the one it works on, or its story). `claim`:
    {"by", "at"} as kept."""

    def __init__(self, key: str, claim: dict):
        super().__init__(key)
        self.key, self.claim = key, claim


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def kept(state_dir: str) -> dict:
    """{KEY: {"by", "at"}} of every claim, {} before the first."""
    return files.read_json(path(state_dir))


def claim(state_dir: str, key: str, by: str, at: datetime) -> tuple:
    """(True, the claim) once kept; (False, the claim kept before) when the ticket was claimed already: the first
    stays. ValueError for a key that is no Jira key."""
    keys.checked(key)
    with files.locked(path(state_dir)):
        found = kept(state_dir)
        if key in found:
            return False, found[key]
        found[key] = {"by": by, "at": at.strftime(clock.STAMP)}
        files.write_json(path(state_dir), found)
    return True, found[key]


def unclaim(state_dir: str, key: str) -> dict | None:
    """The claim that went, or None when the ticket had none. ValueError for a key that is no Jira key."""
    keys.checked(key)
    with files.locked(path(state_dir)):
        found = kept(state_dir)
        gone = found.pop(key, None)
        if gone is not None:
            files.write_json(path(state_dir), found)
    return gone


def claimed(state_dir: str, key: str, story: str | None = None) -> bool:
    """True when you claimed the ticket or its story: My tickets' flow does nothing more on it."""
    found = kept(state_dir)
    return any(one and one in found for one in (key, story))


def hold(state_dir: str, key: str, story: str | None = None) -> None:
    """Raises Claimed when you claimed the ticket or its story: PR Watch's own session stops before its next step."""
    found = kept(state_dir)
    for claimed in (key, story):
        if claimed and claimed in found:
            raise Claimed(claimed, found[claimed])
