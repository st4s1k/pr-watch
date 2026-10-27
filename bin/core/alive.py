"""Is a process running: the one answer, by DECISIONS' rule (2026-10-10, "A session is live while its process runs, is
the one its file names, and is not on its way out"). One ps call for many pids; the process is listed, its start is the
one kept (when one is kept), and its state is not "on its way out" (ending()). True, False, or None: unknown, ps failed
and kill -0 could not say; a caller says what it does with unknown (a session list keeps the session, a lock waits).
The only place that calls os.kill(pid, 0) (tests/test_architecture.py)."""
from __future__ import annotations

import os
import sys
from datetime import datetime
from typing import Any, Dict, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands  # noqa: E402


def table(pids: list) -> Optional[Dict[int, Tuple[str, str]]]:
    """{pid: (its start as ps says it ("Sat Oct  3 16:49:30 2026", spaces folded), its state ("Ss", "?Es", "Z"))} of
    those that run, in one ps call; None when ps fails."""
    shown = commands.outside(["ps", "-o", "pid=,lstart=,stat=", "-p", ",".join(str(pid) for pid in pids)], timeout=5,
                             env=dict(os.environ, LC_ALL="C"))
    if shown.returncode not in (0, 1):                 # 1: none of them runs any more
        return None
    found = {}
    for line in shown.stdout.splitlines():
        words = line.split()
        if len(words) > 2 and words[0].isdigit():
            found[int(words[0])] = (" ".join(words[1:-1]), words[-1])
    return found


def ending(state: str) -> bool:
    """True for a process on its way out, by its ps state: exiting (an E in it) or a zombie (it starts with Z). Seen
    2026-10-10: the Claude Code of a closed IntelliJ terminal tab stays "?Es" for days, its parent never reaps it, its
    socket refuses; kill -0 still answers, so cards named four such sessions "on this ticket too"."""
    return "E" in state or state.startswith("Z")


def moment(text: object) -> Optional[datetime]:
    """A process start as ps says it in the C locale ("Sat Oct  3 16:49:30 2026"), or None."""
    try:
        return datetime.strptime(" ".join(str(text or "").split()), "%a %b %d %H:%M:%S %Y")
    except ValueError:
        return None


def same_start(kept: datetime, now: datetime) -> bool:
    """True when the start a session's file keeps is the pid's start now. Claude Code writes it in another time zone
    than ours (UTC, seen 3 h apart), so two starts a whole number of quarter hours apart, within a day, are one."""
    apart = abs((kept - now).total_seconds())
    return apart % 900 == 0 and apart <= 26 * 3600


def pid_of(value: object) -> Optional[int]:
    """A pid as a number, None for anything that is no process id (not a number, zero or below)."""
    try:
        pid = int(value)  # type: ignore[call-overload]
    except (TypeError, ValueError):
        return None
    return pid if pid > 0 else None


def kill_zero(pid: int) -> Optional[bool]:
    """ps could not answer: does the pid exist (another user's process does), None when even this cannot say."""
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:                            # another user's process: it runs
        return True
    except OSError:
        return None
    return True


def runs(shown: Tuple[str, str], started: Optional[str]) -> bool:
    """True when a pid ps lists is the process kept: not on its way out, and (when a start is kept) started then."""
    start, state = shown
    if ending(state):
        return False
    kept = moment(started)
    now = moment(start)
    return not kept or bool(now and same_start(kept, now))   # else the pid is another process now


def alive_pids(starts: Mapping[Any, Optional[str]]) -> Dict[Any, Optional[bool]]:
    """{pid: is it running?} for {pid: the start its record keeps (procStart) or None for any}, one ps call. A pid
    that is not a number is False; ps failing: kill -0 for each, a pid it finds is None (unknown), not True."""
    wanted = {key: pid_of(key) for key in starts}
    listed = [pid for pid in wanted.values() if pid is not None]
    shown = table(listed) if listed else {}
    found: Dict[Any, Optional[bool]] = {}
    for key, pid in wanted.items():
        if pid is None:
            found[key] = False
        elif shown is None:
            found[key] = False if kill_zero(pid) is False else None
        else:
            found[key] = pid in shown and runs(shown[pid], starts[key])
    return found


def alive_pid(pid: object, started: Optional[str] = None) -> Optional[bool]:
    """alive_pids() for one pid."""
    return alive_pids({pid: started})[pid]


def alive(record: Mapping[str, Any]) -> Optional[bool]:
    """alive_pid() for a record with a "pid" and the "procStart" Claude Code's session file keeps."""
    return alive_pid(record.get("pid"), record.get("procStart"))
