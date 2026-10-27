"""A pass whose Claude Code froze, at the sessions' turn (turn.settle_one()). Seen 2026-10-19 on orders #156: the spinner
stopped at "7m 7s", the process used no CPU and its transcript never grew; it came back by itself 11 min after its
start. A pass whose window shows the spinner ("esc to interrupt") and has not changed for FROZEN_MINUTES, its
transcript not growing, is frozen: its process ended (SIGTERM, SIGKILL after KILL_WAIT s), its window closed, its claim
and lock off as a stop ends it, one line in Errors, and the pass in line again once; a second freeze of the same pass
stays stopped, said in Errors. A frozen window is told nothing to go on (still()).

Its mark in the pass's record: "watch" {"screen", "size", "since", "last"}, the window and the transcript as the last look
saw them, since when they have been so, and when that look was."""
from __future__ import annotations

import hashlib
import os
import signal
import subprocess
import sys
import time
from datetime import datetime
from typing import Any, Callable, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import alive, paneinput, tmux  # noqa: E402
from core.clock import parse_stamp  # noqa: E402
from health import api as health  # noqa: E402
from reviews import passend, queue  # noqa: E402
from reviews.ready import stamp  # noqa: E402
from reviews.top import Said, Top  # noqa: E402

FROZEN_MINUTES = 10                                    # the same window and transcript this long, the spinner showing
KILL_WAIT = 5.0                                        # s between SIGTERM and SIGKILL
SPINNER = "esc to interrupt"                           # on Claude Code's spinner line while it works
MARK = "watch"
LOCK_WHY = "stopped because Claude Code froze; the review starts again"
MESSAGE = "Claude Code froze in the review of {short}; {then}"
HINT = "Nothing to do: the review starts again by itself. If it freezes again, Review now on its card starts a new pass."


def look(record: Dict[str, Any], name: str, now: datetime) -> Optional[datetime]:
    """Records what the window and the transcript show now; returns since when they have shown the same with the
    spinner on, None when the spinner is off."""
    shown = paneinput.screen(name)
    seen = hashlib.sha1(shown.encode()).hexdigest()
    size = paneinput.size(health.transcript(record.get("session") or ""))
    mark = record.get(MARK) or {}
    if SPINNER not in shown:
        record.pop(MARK, None)
        return None
    if mark.get("screen") != seen or mark.get("size") != size:
        mark = {"screen": seen, "size": size, "since": stamp(now)}
    record[MARK] = dict(mark, last=stamp(now))
    return parse_stamp(mark["since"])


def still(record: Dict[str, Any]) -> bool:
    """True when the last look saw the window as an earlier look did, the spinner on: no message goes to it."""
    mark = record.get(MARK) or {}
    return bool(mark) and mark["last"] != mark["since"]


def turn(top: Top, config: Dict[str, Any], sessions: Dict[str, Any], name: str, record: Dict[str, Any],
         now: datetime, report: Callable[..., None]) -> Optional[List[Said]]:
    """None while the pass is not frozen; else the pass stopped, reported (report: turn.failed()) and, once, queued
    again: what to log."""
    since = look(record, name, now)
    if since is None or (now - since).total_seconds() < FROZEN_MINUTES * 60:
        return None
    end_process(name)
    note, running = top.stop_over(config, sessions, name, record, now, LOCK_WHY, "froze", "Claude Code froze")
    repo = passend.repo_of(config, record)
    again = repo is not None and not record.get("retried")
    short = f"{record['repo']} #{record['pr']}"
    if again and repo is not None:
        top.try_again(config, repo, record, retried=True)
    then = "started again" if again else "stopped there twice, not started again"
    message = MESSAGE.format(short=short, then=then)
    report(top, config, record, "warning", message, f"tmux {name}{note}\nNo change on its screen for "
           f"{FROZEN_MINUTES} min, its spinner showing, its transcript not growing.", HINT)
    tag = f"{record['repo']} PR {record['pr']}"
    return [(f"{tag}: {queue.noun(record)} froze: {then} (tmux {name}){note}", message)] \
        + ([] if again else queue.drop_hidden(top, config, running, record.get("repo"), record.get("pr")))


def end_process(name: str) -> None:
    """The process of window `name` and what it started ended: SIGTERM, SIGKILL for what still runs after KILL_WAIT s."""
    shown = tmux.run("display-message", "-p", "-t", f"={name}:", "#{pane_pid}").stdout.strip()
    if not shown.isdigit():
        return
    pids = family(int(shown))
    signal_all(pids, signal.SIGTERM)
    ends = time.monotonic() + KILL_WAIT
    while time.monotonic() < ends and still_there(pids):
        time.sleep(0.1)
    signal_all(still_there(pids), signal.SIGKILL)


def still_there(pids: List[int]) -> List[int]:
    """The pids that still run (one ps call); one ps cannot name is taken as running, so the kill goes to it."""
    found = alive.alive_pids(dict.fromkeys(pids))
    return [pid for pid in pids if found[pid] is not False]


def family(root: int) -> List[int]:
    """`root` and every process below it."""
    table = subprocess.run(["ps", "-A", "-o", "pid=,ppid="], capture_output=True, text=True).stdout.split("\n")
    children: Dict[int, List[int]] = {}
    for row in table:
        parts = row.split()
        if len(parts) == 2 and all(part.isdigit() for part in parts):
            children.setdefault(int(parts[1]), []).append(int(parts[0]))
    found, todo = [], [root]
    while todo:
        pid = todo.pop()
        found.append(pid)
        todo += children.get(pid, [])
    return found


def signal_all(pids: List[int], how: int) -> None:
    for pid in pids:
        try:
            os.kill(pid, how)
        except OSError:
            pass
