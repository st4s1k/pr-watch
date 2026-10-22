"""Which Claude Code sessions run on this Mac, from Claude Code's own list: one file per session,
~/.claude/sessions/<pid>.json (its name, folder, session id, busy or idle, its tmux pane), which every Claude Code
session writes (2.1.28x on). A file whose pid is dead, or now another process (its start differs), is a session that
ended; so is one whose process is on its way out (ending()). No such folder (another Claude Code version): sessions()
is None and nobody shows a presence.
One id may run in two processes (a resumed session, its old window still open): sessions() keeps only the one updated
last (fresher()), so its name is the one a rename gave it and its socket is where a message goes (newest()). Before,
the file read last won: an old window still named "API-12" hid the session renamed "API-12-web" in a newer one, and
nothing reached it (2026-10-08). of_pid(): the session a process runs (bin/core/caller.py: who runs a command). Two live
sessions of one name are told apart (told_apart(), label()): every list and line names each with its folder.

The one place that reads that list: a test points FOLDER (under its own HOME) at its own files. transcript(): the log
Claude Code keeps of a session; claude_dir(): the folder it keeps them in.
"""
from __future__ import annotations

import glob
import json
import os
import sys
from datetime import datetime, timezone
from typing import Any, Callable, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import STAMP  # noqa: E402
from core import clock, commands  # noqa: E402

Session = Dict[str, Any]                               # one row of sessions(): its keys in sessions()' docstring
FOLDER = os.path.join("~", ".claude", "sessions")
TMUX_PREFIX = "pr-watch-"                              # every tmux session pr-watch starts (bin/background.py PREFIX)
PLUS_PREFIX = "pr-watch+"                              # its fix, dev and chat windows; "pr-watch+mine-" is yours
MINE_PREFIX = "pr-watch+mine-"                         # a window of yours that pr-watch opened (bin/ticketmine.py PREFIX)
LOGS: Dict[tuple, str] = {}                            # {(config folder, session id): its log}: found once


def processes(pids: List[int]) -> Optional[Dict[int, Tuple[str, str]]]:
    """{pid: (its start as ps says it ("Sat Oct  3 16:49:30 2026", spaces folded), its state ("Ss", "?Es", "Z"))} of
    those that run, in one ps call; None when ps fails."""
    if not pids:
        return {}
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


def alive(data: Dict[str, Any], shown: Optional[Dict[int, Tuple[str, str]]]) -> bool:
    """True when a session file's process (one kill -0 found) is that session, live: ps shows it, not on its way out
    (ending()), and the start the file keeps (procStart) is its start. shown: processes(); None (ps failed): it runs."""
    if shown is None:
        return True
    if data["pid"] not in shown:                       # it ended since
        return False
    start, state = shown[data["pid"]]
    if ending(state):
        return False
    kept, now = moment(data.get("procStart")), moment(start)
    return not kept or bool(now and same_start(kept, now))   # else the pid is another process now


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


def running(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:                            # another user's process: it runs
        return True
    except OSError:
        return False
    return True


def read(path: str) -> Optional[Dict[str, Any]]:
    try:
        with open(path) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) and isinstance(data.get("pid"), int) else None


def since(millis: Any) -> Optional[str]:
    """A session file's time (ms since 1970) as a stamp, or None."""
    try:
        return datetime.fromtimestamp(float(millis) / 1000, timezone.utc).strftime(STAMP)
    except (TypeError, ValueError, OverflowError, OSError):
        return None


def fresher(row: Session) -> tuple:
    """A row's order among the processes of one session id: updated last (its file's updatedAt), else started last."""
    return row.get("updated") or 0, row.get("started") or 0, row["pid"]


def one_each(rows: Iterable[Session]) -> List[Session]:
    """The rows with one per session id, the fresher(); a row with no id stays as it is."""
    kept = {}
    for row in rows:
        key = row["session"] or ("pid", row["pid"])
        if key not in kept or fresher(row) > fresher(kept[key]):
            kept[key] = row
    return list(kept.values())


def by_pr_watch(tmux: str) -> bool:
    """True for a window pr-watch started for its own work (a review, a fix, the dev or a chat session), not one that
    it opened for you to work in ("pr-watch+mine-")."""
    return tmux.startswith((TMUX_PREFIX, PLUS_PREFIX)) and not tmux.startswith(MINE_PREFIX)


def sessions(folder: Optional[str] = None) -> Optional[List[Session]]:
    """[{pid, session, name, cwd, busy, waiting, tmux, pr_watch, by_pr_watch, headless, messaging, socket, started,
    updated, since, apart, version}] of the sessions that run now (alive()), one row per session id (one_each())
    (busy: anything but idle; waiting: what it waits on in its window ("permission prompt"), "" when it waits on
    nothing; tmux: its tmux session's name; pr_watch: one pr-watch started; by_pr_watch: a window pr-watch started for
    its own work, by_pr_watch(); headless: a `claude -p` run, the queue runner's builds and pr-watch's own messenger;
    messaging: it takes Claude Code's session messages, at `socket`; started: when its process started, updated: when
    its file last changed, both ms since 1970; since: when it last went busy or idle; apart: what tells it from
    another of its name, told_apart()), or None with no list on this Mac."""
    path = os.path.expanduser(folder or FOLDER)
    try:
        entries = sorted(name for name in os.listdir(path) if name.endswith(".json"))
    except OSError:
        return None
    files = [data for data in (read(os.path.join(path, name)) for name in entries) if data and running(data["pid"])]
    shown = processes([data["pid"] for data in files])
    found = []
    for data in files:
        if not alive(data, shown):
            continue
        tmux = str(data.get("tmux") or "").split(":")[0]
        found.append({"pid": data["pid"], "session": data.get("sessionId"), "name": str(data.get("name") or ""),
                      "cwd": str(data.get("cwd") or ""), "busy": data.get("status") != "idle",
                      "waiting": waiting(data), "tmux": tmux,
                      "pr_watch": tmux.startswith(TMUX_PREFIX), "by_pr_watch": by_pr_watch(tmux), "headless": data.get("entrypoint") == "sdk-cli",
                      "messaging": takes_messages(data), "socket": str(data.get("messagingSocketPath") or ""),
                      "version": str(data.get("version") or ""),
                      "started": data.get("startedAt") or 0, "updated": data.get("updatedAt") or 0,
                      "since": since(data.get("statusUpdatedAt") or data.get("updatedAt"))})
    return told_apart(one_each(found))


def folder_of(row: Session) -> str:
    """The last part of a session's folder: "api-2" for /work/api-2."""
    return os.path.basename(row["cwd"].rstrip("/")) or row["cwd"]


def told_apart(rows: List[Session]) -> List[Session]:
    """The rows, each with "apart": what tells it from the other live sessions of its name, "" when no other has it:
    its folder's last part ("api-2"), and when it opened too where that folder is theirs as well ("api-2 · opened
    02:17"). The maintainer, 2026-10-10, on a card naming one session three times and a menu offering one name twice:
    "how do I know which session to choose?"."""
    for row in rows:
        twins = [one for one in rows if one is not row and one["name"] == row["name"]]
        opened = since(row["started"]) if any(folder_of(one) == folder_of(row) for one in twins) else None
        words = [folder_of(row)] + ([f"opened {clock.when(opened)}"] if opened else [])
        row["apart"] = " · ".join(words) if twins else ""
    return rows


def label(one: Session, unnamed: str = "an unnamed session") -> str:
    """A session's name as every list and line says it: its name (`unnamed` when it has none), then what tells it
    from another live session of that name (told_apart()): "API-12 · api-2"."""
    return " · ".join(part for part in (str(one.get("name") or unnamed), str(one.get("apart") or "")) if part)


def once(found: Optional[List[Session]] = None) -> Callable[[], Optional[List[Session]]]:
    """A function that gives sessions(), read at its first call only, or `found` when given: a turn or a page reads
    the list once, and only if something needs it."""
    kept: List[Optional[List[Session]]] = [] if found is None else [found]

    def listed() -> Optional[List[Session]]:
        if not kept:
            kept.append(sessions())
        return kept[0]
    return listed


def files_of(session: Optional[str], folder: Optional[str] = None) -> List[Dict[str, Any]]:
    """The files of the session with this id, as read (no ps call); [] when none, or no list on this Mac."""
    path = os.path.expanduser(folder or FOLDER)
    try:
        entries = [name for name in os.listdir(path) if name.endswith(".json")]
    except OSError:
        return []
    return [data for data in (read(os.path.join(path, name)) for name in entries)
            if data and data.get("sessionId") == session]


def newest(session: Optional[str], found: Optional[Iterable[Session]]) -> Optional[Session]:
    """The row of `found` (sessions()) for the newest process of this session id (fresher()), or None: a message goes
    to its socket, never to a name another session may also have."""
    rows = [one for one in found or [] if session and one.get("session") == session]
    return max(rows, key=fresher) if rows else None


def of_pid(pid: int, folder: Optional[str] = None) -> Optional[str]:
    """The session id the process `pid` runs, from its own file (no ps call), or None."""
    data = read(os.path.join(os.path.expanduser(folder or FOLDER), f"{int(pid)}.json"))
    return data.get("sessionId") if data else None


def messaging(session: Optional[str], folder: Optional[str] = None) -> bool:
    """True when the session with this id takes Claude Code's session messages (its file says so; no ps call)."""
    return any(takes_messages(data) for data in files_of(session, folder))


def named(session: Optional[str], folder: Optional[str] = None) -> str:
    """The name Claude Code's list gives the session with this id, "" when none (bin/errorsctl.py: who reports)."""
    return next((str(data["name"]) for data in files_of(session, folder) if data.get("name")), "") if session else ""


def waiting(data: Dict[str, Any]) -> str:
    """What a session file says the session waits on in its window ("permission prompt"), "" when it waits on nothing.
    Claude Code says "waiting" while a prompt there holds it, and what for."""
    if data.get("status") != "waiting":
        return ""
    return str(data.get("waitingFor") or "a prompt")


def takes_messages(data: Dict[str, Any]) -> bool:
    """True for a session file of a Claude Code with session messaging (its protocol and its socket)."""
    return bool(data.get("peerProtocol") and data.get("messagingSocketPath"))


def claude_dir() -> str:
    """Claude Code's config folder: CLAUDE_CONFIG_DIR, else ~/.claude."""
    return os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")


def transcript(session: str) -> Optional[str]:
    """The log Claude Code keeps of one session, <its config folder>/projects/<folder>/<session id>.jsonl, or None.
    One found is kept while it is there: a search reads every project folder, and each card asks it of every session."""
    key = (claude_dir(), session)
    if key in LOGS and os.path.exists(LOGS[key]):
        return LOGS[key]
    found = glob.glob(os.path.join(glob.escape(key[0]), "projects", "*", glob.escape(f"{session}.jsonl")))
    if found:
        LOGS[key] = found[0]
    return found[0] if found else None
