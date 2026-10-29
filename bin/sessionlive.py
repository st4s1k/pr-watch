"""The one live line of each PR Watch session (a fix session, a review, Implementing) on its PR's opened card and its
My tickets row, built by code each check from what is there to read, never guessed: Claude Code's session list (busy
or idle, a prompt in its window), the session's log (its background runs, how long each has run) and the line the
session set (`pr-watch-ctl.sh now`, bin/devsession/sessionnow.py, bin/devsession/nowlines.py). "Fixing #107 · working · 2 runs going";
"Implementing · idle · waits for Fixing #108's test run · since 13:45". No line set says only what code reads.

A session of your own gets no line. A run ends with its task-notification (a message with its `<tool-use-id>` and a
status other than `running`) or when the process restarted (its runs died). The log is read again only when its size
or time changed: logs run to megabytes and every card asks.

Why: the maintainer, 2026-10-19, on a ticket's session saying in its own window only "My #107 test run hasn't started
yet; it waits for Fixing #108's run to finish": "this isn't obvious in UI", then "it should be a generalized fix"."""
from __future__ import annotations

import json
import os
import re
import sys
from datetime import datetime
from typing import Any, Callable, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from devsession.api import nowhook  # noqa: E402
from devsession.api import nowlines  # noqa: E402
from core import clock  # noqa: E402
from health import api as health  # noqa: E402
from reviews import api as reviews  # noqa: E402
from sessions import api as names  # noqa: E402
from devsession.api import sessiondoing  # noqa: E402
import shortpass  # noqa: E402

LOGS: Dict[str, tuple] = {}                            # {log path: ((mtime_ns, size), (runs, when the turn began, the open call))}
ENDING = re.compile(r"<tool-use-id>([^<\s]+)</tool-use-id>.*?<status>(\w+)</status>")
BACKGROUND = re.compile(r"in background with ID: (\w+)")   # a started run's result names the id TaskStop takes
STOPS = ("TaskStop", "KillShell")                      # the tools that end a run with no notification
MARKS = ('"type":"user"', '"tool_use"', '"run_in_background"', *STOPS)   # the lines of the log read_log() parses
WHAT, COMMAND = 60, 200                                # the longest a run's name and command are shown
SEP = " \u00b7 "


def started_runs(entry: Dict[str, Any]) -> List[Dict[str, Any]]:
    """The background runs an assistant entry of the log starts: {id, tool, what, command, at}."""
    found = []
    for block in blocks_of(entry) if entry.get("type") == "assistant" else []:
        given = block.get("input") if block.get("type") == "tool_use" else None
        if isinstance(given, dict) and given.get("run_in_background"):
            command = str(given.get("command") or given.get("prompt") or "")
            found.append({"id": block.get("id"), "tool": block.get("name"), "what": str(given.get("description") or command)[:WHAT],
                          "command": command[:COMMAND], "at": entry.get("timestamp")})
    return found


def blocks_of(entry: Dict[str, Any]) -> List[Dict[str, Any]]:
    message = entry.get("message")
    content = message.get("content") if isinstance(message, dict) else None
    return [block for block in content if isinstance(block, dict)] if isinstance(content, list) else []


def open_call(block: Dict[str, Any], at: Any) -> Dict[str, Any]:
    """{tool, command, file, at} of a foreground tool_use block."""
    given = block.get("input") if isinstance(block.get("input"), dict) else {}
    return {"tool": block.get("name"), "command": str(given.get("command") or ""), "at": at,
            "file": str(given.get("file_path") or given.get("notebook_path") or given.get("path") or "")}


def read_log(transcript: str) -> tuple:
    """([the runs of the log not ended, oldest first], when its latest message in came, the open foreground call
    {tool, command, file, at}: the newest tool_use with no result yet that has words (bin/devsession/sessiondoing.py), else the newest
    without, or None when none is open); ([], None, None) when it cannot be
    read. A run ends with its notification, or with TaskStop (by the id its start result gave)."""
    going: Dict[Any, Dict[str, Any]] = {}
    calls: Dict[Any, Dict[str, Any]] = {}              # {tool_use id: its call}, until its tool_result comes
    ids: Dict[str, Any] = {}                           # {the id TaskStop takes: the run's tool_use id}
    began = None
    try:
        with open(transcript, errors="replace") as log:
            for line in log:
                for over in ENDING.finditer(line) if "<tool-use-id>" in line else []:
                    if over.group(2) != "running":
                        going.pop(over.group(1), None)
                try:
                    entry = json.loads(line) if any(mark in line for mark in MARKS) else None
                except ValueError:
                    continue
                if not isinstance(entry, dict):
                    continue
                if entry.get("type") == "user" and not reviews.tool_results(
                        (entry.get("message") or {}).get("content") if isinstance(entry.get("message"), dict) else None):
                    began = nowhook.stamp(entry.get("timestamp")) or began
                for one in started_runs(entry):
                    going[one["id"]] = one
                for block in blocks_of(entry):
                    if block.get("type") == "tool_result":
                        calls.pop(block.get("tool_use_id"), None)
                        if block.get("tool_use_id") in going:
                            found = BACKGROUND.search(json.dumps(block.get("content")))
                            if found:
                                ids[found.group(1)] = block["tool_use_id"]
                    elif block.get("type") == "tool_use" and block.get("name") in STOPS:
                        stopped = (block.get("input") or {}).get("task_id") or (block.get("input") or {}).get("shell_id")
                        going.pop(ids.get(stopped), None)
                    elif block.get("type") == "tool_use" and block.get("id") not in going:
                        calls[block.get("id")] = open_call(block, entry.get("timestamp"))
    except OSError:
        return [], None, None
    opened = list(reversed(calls.values()))
    return list(going.values()), began, next((one for one in opened if sessiondoing.words_of(one)), next(iter(opened), None))


def read(transcript: Optional[str]) -> tuple:
    """read_log(), kept while the log's size and time are the same."""
    try:
        status = os.stat(transcript or "")
    except OSError:
        return [], None, None
    sign = (status.st_mtime_ns, status.st_size)
    if transcript not in LOGS or LOGS[transcript][0] != sign:
        LOGS[transcript] = (sign, read_log(transcript))
    return LOGS[transcript][1]


def runs(transcript: Optional[str], started_ms: int) -> List[Dict[str, Any]]:
    """[{tool, what, command, since}] of the background runs the session's log shows going, those started after its process
    (`started_ms`: a restart ends the runs of the process before)."""
    return [{"tool": one["tool"], "what": one["what"], "command": one["command"], "since": one["at"]}
            for one in read(transcript)[0]
            if (at := nowhook.stamp(one["at"])) and at.timestamp() * 1000 >= started_ms]


def call(transcript: Optional[str], started_ms: int) -> Optional[Dict[str, Any]]:
    """The open foreground tool call of the session's log, None when it began before its process (as runs())."""
    open_one = read(transcript)[2]
    at = nowhook.stamp(open_one["at"]) if open_one else None
    return open_one if at and at.timestamp() * 1000 >= started_ms else None


ROLES = {"plan": "Planning", "build": "Implementing", "fix": "Fixing", "review": "Reviewing"}   # a name of the name table (bin/sessions/): its job
TAIL_PR = re.compile(r"-(\d+)(?:-\d+)?$")                  # "...-107" or "...-107-2": the PR, then a round


def role(name: Optional[str], stage: Optional[str] = None) -> str:
    """"Fixing #107" for "fix-ABC-1-api-107" or "ABC-1 · Fixing #107", "Reviewing #12" for "review-api-12-2": the job
    and PR (a fix or a review) of a name of the table, else the part after the ticket; the name when it has no ticket.
    stage: the step a story's session is at now ("Planning", "Building"), said for its plan and build jobs, as the
    name is kept from its start."""
    job = (names.read(name) or {}).get("job")
    if stage and job in ("plan", "build"):
        return stage
    if job in ROLES:
        pr = TAIL_PR.search(name) if job in ("fix", "review") else None
        return ROLES[job] + (f" #{pr.group(1)}" if pr else "")
    return (name or "").partition(SEP)[2] or name or "Session"


def kept_line(state_dir: str, session: Optional[str], began: Optional[datetime] = None) -> Optional[Dict[str, Any]]:
    """The newest line (bin/devsession/nowlines.py) the session set, or None. One set before the session's latest message in
    (`began`) is over: nothing clears it, and a session that went on has not said it again."""
    lines = [one for one in nowlines.read(state_dir).values() if session and one.get("session") == session
             and not (began and (nowhook.stamp(one.get("at")) or began) < began)]
    return max(lines, key=lambda one: str(one.get("at") or ""), default=None)


def state_of(row: Dict[str, Any]) -> str:
    """"waits for your answer in its window" while Claude Code's list says a prompt holds the session, else working or
    idle."""
    if row.get("waiting"):
        return "waits for your answer in its window"
    return "working" if row.get("busy") else "idle"


def words(row: Dict[str, Any], name: Optional[str], kept: Optional[Dict[str, Any]], going: List[Dict[str, Any]],
          now: datetime, call: Optional[Dict[str, Any]] = None, stage: Optional[str] = None) -> Dict[str, Any]:
    """{text, title, name, doing, waits, on, busy, now, nowSince} of one session: its role, working or idle (or a
    prompt waiting in its window), what its line says it waits for or does and since when, and its runs; busy: working
    or a run going; now, nowSince: what its open call or newest run does (bin/devsession/sessiondoing.py) and since when, only
    while busy. row: health.newest(); kept: kept_line(); going: runs(); call: call(); stage: role()'s."""
    stamp = (kept or {}).get("at")
    parts = [role(name, stage), state_of(row)]
    if kept:
        parts.append(f"waits for {kept['waits']}" if kept.get("waits") else str(kept.get("doing") or ""))
    if stamp:
        parts.append(f"since {clock.when(stamp, now)}")
    spans = [clock.span((now - (nowhook.stamp(one["since"]) or now)).total_seconds()) for one in going]
    if going:
        parts.append(f"1 run going{SEP}{spans[0]}" if len(going) == 1 else f"{len(going)} runs going")
    title = [f"Its line, set {clock.when(stamp, now)}: {kept.get('doing')}"
             + (f"; waits for {kept['waits']} ({kept.get('on')})" if kept.get("waits") else "")
             if kept else "It set no line; this is what PR Watch reads"]
    title += [f"{one['what']}{SEP}{span}: {one['command']}" for one, span in zip(going, spans)]
    busy = state_of(row) == "working" or bool(going)
    said, since = (sessiondoing.newest(call, going) if busy else None) or ("", "")
    if busy and not said and not going and not call:
        said, since = sessiondoing.THINKING, str(row.get("since") or "")
    return {"text": SEP.join(part for part in parts if part), "title": "\n".join(title), "name": role(name, stage),
            "doing": str((kept or {}).get("doing") or ""), "waits": str((kept or {}).get("waits") or ""),
            "on": str((kept or {}).get("on") or ""), "busy": busy, "now": said, "nowSince": since}


def of(state_dir: str, session: Optional[str], name: Optional[str], found: Any,
       now: datetime, stage: Optional[str] = None) -> Optional[Dict[str, Any]]:
    """{text, title} of the PR Watch session with this id, None for one of your own or one not running. stage: role()'s."""
    row = health.newest(session, found)
    if not row or not row.get("by_pr_watch"):
        return None
    log = health.transcript(str(session))
    return words(row, name, kept_line(state_dir, session, read(log)[1]), runs(log, row["started"]), now,
                 call(log, row["started"]), stage)


def card(config: Dict[str, Any], repo: str, number: int, running: Optional[Dict[str, Any]],
         listed: Callable[[], Any], now: datetime) -> List[Dict[str, str]]:
    """The lines of a PR's card: the fix or ticket session on it, then its private review while one reviews. listed:
    health.once(), asked only when a session is there."""
    import ticketsession                                 # here: its import is heavy, and only a card needs it
    own = ticketsession.current(config, repo, number) or {}
    review = running if running and running.get("phase") == "reviewing" and not shortpass.taken(running) else None
    if not own.get("session") and not review:
        return []
    found = listed()
    fix = of(config["state_dir"], own.get("session"), own.get("name"), found, now)
    lines = [fix and dict(fix, fix=True, who=own.get("name")),
             of(config["state_dir"], review.get("session"), "Review", found, now) if review else None]
    return [one for one in lines if one]


def unasked(running: Optional[Dict[str, Any]], found: Any) -> Optional[Dict[str, Any]]:
    """The running review with no "asking" while its session works (Claude Code's list says busy, and no prompt holds it):
    a window that shows work is not "may be waiting for your answer"."""
    row = health.newest((running or {}).get("session"), found)
    return dict(running, asking=None) if running and row and row.get("busy") and not row.get("waiting") else running
