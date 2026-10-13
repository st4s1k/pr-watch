"""The Claude session that runs a pr-watch command (claim, ack, not-mine, reply): found by its process, never by a
name. The nearest ancestor of this process with a session file of its own (~/.claude/sessions/<pid>.json) runs it, and
its session id names it; the newest process of that id gives its name, folder and socket. Else the id Claude Code
gives a command's environment (CLAUDE_CODE_SESSION_ID); else None: a terminal. Claude Code's session list comes in as
an argument (`listed`: bin/health/'s api gives it), since core imports only core.

Why: the maintainer (2026-10-08) saw a reply shown as one session's that another session in the same folder had sent:
the card named the session told, not the one that ran the command.
"""
from __future__ import annotations

import os
import sys
from typing import Any, Dict, Iterable, List, Mapping, Optional, Protocol

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands  # noqa: E402

DEPTH = 32                                             # ancestors looked at, at most
Session = Dict[str, Any]                               # one row of Claude Code's session list


class Sessions(Protocol):
    """What this module reads of Claude Code's session list (bin/health/'s api)."""

    def of_pid(self, pid: int, folder: Optional[str] = None) -> Optional[str]: ...

    def sessions(self, folder: Optional[str] = None) -> Optional[List[Session]]: ...

    def newest(self, session: Optional[str], found: Optional[Iterable[Session]]) -> Optional[Session]: ...

    def named(self, session: Optional[str], folder: Optional[str] = None) -> str: ...


def parents() -> Dict[int, int]:
    """{pid: its parent's pid} of every process, from one ps call; {} when ps fails."""
    shown = commands.outside(["ps", "-A", "-o", "pid=,ppid="], timeout=5)
    found = {}
    for line in (shown.stdout or "").splitlines() if shown.returncode == 0 else []:
        words = line.split()
        if len(words) == 2 and words[0].isdigit() and words[1].isdigit():
            found[int(words[0])] = int(words[1])
    return found


def ancestors(pid: int, table: Mapping[int, int]) -> List[int]:
    """The pids above `pid`, nearest first (table: parents())."""
    above: List[int] = []
    while pid in table and table[pid] > 1 and table[pid] not in above and len(above) < DEPTH:
        pid = table[pid]
        above.append(pid)
    return above


def session_id(listed: Sessions, environ: Optional[Mapping[str, str]] = None,
               table: Optional[Mapping[int, int]] = None, folder: Optional[str] = None) -> Optional[str]:
    """The id of the session that runs this process, or None."""
    for pid in ancestors(os.getpid(), parents() if table is None else table):
        found = listed.of_pid(pid, folder)
        if found:
            return found
    return (os.environ if environ is None else environ).get("CLAUDE_CODE_SESSION_ID") or None


def who(listed: Sessions, found: Optional[Iterable[Session]] = None, environ: Optional[Mapping[str, str]] = None,
        table: Optional[Mapping[int, int]] = None) -> Optional[Session]:
    """{session, name, pid, cwd, socket} of the session that runs this command, or None (a terminal). found:
    listed.sessions(), read when not given."""
    session = session_id(listed, environ, table)
    if not session:
        return None
    row = listed.newest(session, listed.sessions() if found is None else found) or {}
    return {"session": session, "name": row.get("name") or listed.named(session) or "an unnamed session",
            "pid": row.get("pid"), "cwd": row.get("cwd"), "socket": row.get("socket")}
