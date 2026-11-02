"""Rogue sessions, looked for at every check (background.tick()) and on the Sessions sheet (dashboard/sessionsheet.py):
  - a window of this install's (its PR_WATCH_CONFIG when the install got one, else a PR Watch session with none:
    every install on the Mac shares PR Watch's tmux server, and so can you) that no record holds (background/sessions.json, reopened.json);
  - a Claude Code process started with this install's settings (its hook, `background.py why`, in its own jobs folder)
    whose session no record holds, outside every window;
  - a record whose window is gone;
  - a window older than its time limit plus its time open for questions (one someone has open stays).
Each is a red row on the Sessions sheet with End it, and together one warning in Errors once a check finds it again
(a window that closes as the check looks, a process that ends a moment after its window, is no warning), marked
recovered when none is left. PR Watch's own tmux server and the timer are said as such, never rogue: ps shows the
server as "tmux new-session -s review-billing-72", the name of the first window it ever made, not a session. The
count of the last check is kept in background/rogue.json for the dashboard's Sessions link and the panel. A pass's
Stop, a reopened window's close, the Errors panel and what a review owes are the top's (top.py).
"""
from __future__ import annotations

import os
import re
import signal
import sys
from datetime import datetime, timedelta, timezone
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, commands, files, tmux, tools  # noqa: E402
from errors import api as errors  # noqa: E402
from core.log import log_action, one_line  # noqa: E402
from reviews import history, jobfiles, records as held_records, sessionend  # noqa: E402
from reviews.records import TIMER  # noqa: E402
from reviews.top import Top  # noqa: E402

Found = Dict[str, Any]                                 # scan(): windows, processes, sessions, reopened
Row = Dict[str, Any]                                   # a rogue, or one of PR Watch's own parts

GROUP = "rogue sessions"                               # one warning in Errors, whatever it lists
HOOK = re.compile(r"background\.py'? why")            # in the --settings of every session PR Watch starts (quoted)
SESSION_ID = re.compile(r"--(?:session-id|resume)[ =]([0-9a-f]{8}-[0-9a-f-]{27})")
GRACE = timedelta(minutes=2)                           # the timer's turn comes every minute
NO_RECORD = "no record holds it"
OVERDUE = "older than its time limit and its time open for questions"
SERVER_LABEL = "PR Watch's tmux server"
TIMER_LABEL = "the review timer"
ELAPSED = re.compile(r"^(?:(?:(\d+)-)?(\d+):)?(\d+):(\d+)$")   # ps's etime: [[dd-]hh:]mm:ss


def stamp(seconds: int) -> str:
    return datetime.fromtimestamp(seconds, timezone.utc).strftime(clock.STAMP)


def windows() -> Optional[Dict[str, Dict[str, Any]]]:
    """{tmux name: {"since", "pid" (its pane's process)}} on PR Watch's own server ({} when it does not run), or
    None when tmux cannot tell."""
    listed = tmux.run("list-panes", "-a", "-F", "#{session_name}|#{session_created}|#{pane_pid}")
    if listed.returncode != 0:
        said = listed.stderr or ""
        return {} if "no server running" in said or "error connecting" in said else None
    found: Dict[str, Dict[str, Any]] = {}
    for line in listed.stdout.splitlines():
        name, created, pid = (line.split("|") + ["", ""])[:3]
        if name and name not in found:
            found[name] = {"since": stamp(int(created)) if created.isdigit() else None,
                           "pid": int(pid) if pid.isdigit() else None}
    return found


def elapsed(text: Optional[str]) -> Optional[int]:
    """ps's etime in seconds, or None."""
    parts = ELAPSED.match(text or "")
    if not parts:
        return None
    days, hours, minutes, seconds = (int(part or 0) for part in parts.groups())
    return ((days * 24 + hours) * 60 + minutes) * 60 + seconds


def processes(config: Dict[str, Any], now: datetime) -> List[Dict[str, Any]]:
    """[{"pid", "since", "command", "server", "session"}] of the processes that are PR Watch's: its tmux server and
    the Claude Code sessions this install started (its hook in their settings, from its own jobs folder, and a
    session id: not the hook's own runs, nor another install's sessions); [] when ps cannot tell."""
    listed, jobs = commands.outside(["ps", "-axww", "-o", "pid=,etime=,command="], timeout=30), jobfiles.home(config)
    found: List[Dict[str, Any]] = []
    for line in listed.stdout.splitlines() if listed.returncode == 0 else []:
        pid, age, command = (line.split(None, 2) + ["", ""])[:3]
        words = command.split()
        server = bool(words) and os.path.basename(words[0]) == "tmux" \
            and f"-L {tmux.SERVER} new-session" in command
        session = SESSION_ID.search(command)
        claude = HOOK.search(command) and session and os.path.join(jobs, "") in command
        if not pid.isdigit() or not (server or claude):
            continue
        seconds = elapsed(age)
        found.append({"pid": int(pid), "command": command, "server": server,
                      "since": (now - timedelta(seconds=seconds)).strftime(clock.STAMP) if seconds is not None
                      else None, "session": None if server or not session else session.group(1)})
    return found


def scan(top: Top, config: Dict[str, Any], now: datetime) -> Optional[Found]:
    """What runs now and what PR Watch holds: {"windows", "processes", "sessions" (sessions.json), "reopened"
    (reopened.json)}; None when tmux is not there or cannot tell."""
    if not tools.find("tmux"):
        return None
    try:
        found = windows()
    except Exception:                                  # a tmux call that hangs: the next check looks again
        return None
    if found is None:
        return None
    held: Found = dict(records(config), dev=top.dev_records(config))
    known = set(held["sessions"]) | {name.removesuffix(".next") for name in held["reopened"]} | {TIMER} \
        | {record.get("tmux") for record in held["dev"]}
    found = {name: window for name, window in found.items() if name in known or ours(top, name)}
    return dict(held, windows=found, processes=processes(config, now))


def ours(top: Top, name: str) -> bool:
    """True for a window this install started: its PR_WATCH_CONFIG is the one this install passes on, or, with none,
    it is a PR Watch session (PR_WATCH_BACKGROUND) with no PR_WATCH_CONFIG. Another install's, or one of yours, on
    the same server is never this one's to end."""
    named, config = top.config_passed_on(), window_env(name, "PR_WATCH_CONFIG")
    return config == named if named else config is None and window_env(name, "PR_WATCH_BACKGROUND") is not None


def window_env(name: str, key: str) -> Optional[str]:
    """The value of `key` in the environment of tmux session `name`; None when it is unset or the session is gone."""
    said = tmux.run("show-environment", "-t", f"={name}", key)
    line = said.stdout.strip()
    return line.partition("=")[2] if said.returncode == 0 and line.startswith(key + "=") else None


def records(config: Dict[str, Any]) -> Dict[str, Dict[str, Any]]:
    """{"sessions": sessions.json's records, "reopened": reopened.json's}, by tmux name."""
    return {kept: {name: record for name, record in held_records.load(held_records.home(config, f"{kept}.json"), {})
                   .items() if isinstance(record, dict)} for kept in ("sessions", "reopened")}


def overdue(top: Top, config: Dict[str, Any], record: Dict[str, Any], now: datetime) -> bool:
    """A pass's window past its time limit and its time open for questions; one someone has open (sessionend.busy()),
    one your session replies to (sessionend.replied(): its time open counts from your last message), or one that owes
    your session an answer (sessionend.owes(): it stays until it answers), stays."""
    try:
        late = clock.parse_stamp(record["startedAt"]) + timedelta(minutes=int(record["limit"]) + int(record["stay"]))
    except (KeyError, TypeError, ValueError):
        return False
    last = sessionend.replied(config, record)[0]
    late = max(late, last + timedelta(minutes=int(record["stay"]))) if last else late
    return now > late + GRACE and not sessionend.busy(config, record, record.get("name"), tmux.SERVER) \
        and not sessionend.owes(top, config, record)


def rogues(top: Top, config: Dict[str, Any], found: Found, now: datetime) -> List[Row]:
    """[{"tmux" or "pid", "why", "since", "repo", "pr", "session"}] of `found` (scan())."""
    shown: List[Row] = []
    dev = found.get("dev") or []                       # the sessions Auto-fix, My tickets and chats started, restarts included
    held = set(found["sessions"]) | {name for name in found["reopened"] if not name.endswith(".next")} \
        | {record.get("tmux") for record in dev}
    making = {name[:-len(".next")] for name in found["reopened"] if name.endswith(".next")}   # reopen() makes it now
    for name, window in sorted(found["windows"].items()):
        if name != TIMER and name not in held and name not in making:
            shown.append({"tmux": name, "why": NO_RECORD, "since": window["since"]})
    for kept in ("sessions", "reopened"):
        for name, record in sorted(found[kept].items()):
            if name.endswith(".next"):
                continue
            mark = {"tmux": name, "since": record.get("startedAt") or record.get("openedAt"), "repo": record.get("repo"),
                    "pr": record.get("pr"), "session": record.get("session")}
            if name not in found["windows"]:
                shown.append(dict(mark, why=history.GONE))
            elif kept == "sessions" and overdue(top, config, record, now):
                shown.append(dict(mark, why=OVERDUE))
    sessions = {record.get("session") for kept in ("sessions", "reopened") for record in found[kept].values()} \
        | {record.get("session") for record in dev}
    panes = {window["pid"] for window in found["windows"].values()}
    for process in found["processes"]:
        if not process["server"] and process["session"] not in sessions and process["pid"] not in panes:
            shown.append({"pid": process["pid"], "why": NO_RECORD, "since": process["since"],
                          "session": process["session"]})
    return shown


def own(found: Found) -> List[Row]:
    """PR Watch's own parts that look like sessions: the review timer's window and its tmux server, each said as such."""
    parts = [{"own": TIMER_LABEL, "tmux": TIMER, "since": found["windows"][TIMER]["since"]}] \
        if TIMER in found["windows"] else []
    return parts + [{"own": SERVER_LABEL, "pid": process["pid"], "since": process["since"]}
                    for process in found["processes"] if process["server"]]


def words(rogue: Row) -> str:
    return f"{'tmux ' + rogue['tmux'] if rogue.get('tmux') else 'process ' + str(rogue['pid'])} ({rogue['why']})"


def check(top: Top, config: Dict[str, Any], now: datetime) -> None:
    """Each check: sessions.log kept true (history.tidy()), then the rogue sessions said: one warning in Errors
    while some that the last check found are still there, recovered when none is left; their count kept for the
    dashboard (rogue.json, with what this check saw). Never raises."""
    try:
        found = scan(top, config, now)
        if found is None:
            return
        books = [held_records.home(config, f"{kept}.json") for kept in ("sessions", "reopened")]
        history.tidy(config, now, books, how=top.how_ended)
        path = held_records.home(config, "rogue.json")
        seen, before = rogues(top, config, found, now), set(held_records.load(path, {}).get("seen") or [])
        shown = [rogue for rogue in seen if words(rogue) in before]
        files.write_json(path, {"at": now.strftime(clock.STAMP), "count": len(shown),
                                "shown": [words(rogue) for rogue in shown], "seen": [words(rogue) for rogue in seen]})
        when = now.strftime(clock.STAMP)
        if not shown:
            top.recovered(top.SOURCE, "", group=GROUP, state_dir=config["state_dir"], at=when)
            return
        top.report(top.SOURCE, "warning", f"{len(shown)} rogue session{'s' if len(shown) != 1 else ''}: "
                   + "; ".join(words(rogue) for rogue in shown), detail="\n".join(words(rogue) for rogue in shown),
                   fix_hint="Sessions (beside Activity) shows each as a red row: End it closes it.",
                   group=GROUP, state_dir=config["state_dir"], at=when)
    except Exception as failure:                       # the check must never stop the watcher's cycle
        top.report(top.SOURCE, "warning", f"The look for rogue sessions failed: {one_line(failure)}",
                   state_dir=config["state_dir"])


def count(config: Dict[str, Any]) -> int:
    """The rogue sessions the last check found (background/rogue.json)."""
    kept = held_records.load(held_records.home(config, "rogue.json"), {}).get("count")
    return kept if isinstance(kept, int) else 0


def look(config: Dict[str, Any]) -> Dict[str, Any]:
    """The last check's look: {"at" (None before the first), "shown" (the rogue sessions it counted, in words(): each
    seen by two checks), "group" (the key of their one record in Errors)}."""
    kept = held_records.load(held_records.home(config, "rogue.json"), {})
    shown = kept.get("shown")
    return {"at": kept.get("at"), "shown": [one for one in shown if isinstance(one, str)] if isinstance(shown, list) else [],
            "group": errors.group_key("", GROUP)}


def end_it(top: Top, config: Dict[str, Any], window: Optional[str] = None, pid: Optional[int] = None,
           now: Optional[datetime] = None) -> Tuple[bool, str]:
    """End it on a red row: the rogue session is ended, only while it is still one (a record PR Watch holds again, or
    its own parts, are never touched). A window no record holds is closed, a process stopped; a record whose window
    is gone or that is past its time is ended as Stop or End session end one. Returns (ok, message)."""
    now = now or clock.clock()
    found = scan(top, config, now)
    rogue = next((one for one in rogues(top, config, found, now) if (window and one.get("tmux") == window)
                  or (pid and one.get("pid") == pid)), None) if found else None
    if rogue is None:
        return False, "It is not a rogue session now: nothing was ended."
    if rogue.get("pid"):
        try:
            os.kill(rogue["pid"], signal.SIGTERM)
        except OSError as failure:
            return False, f"Process {rogue['pid']} was not stopped: {failure}"
    elif rogue["why"] == NO_RECORD:
        tmux.kill(rogue["tmux"])
    elif found and rogue["tmux"] in found["sessions"]:
        top.end(config, rogue["repo"], rogue["pr"], by="Sessions")
    else:
        top.close_reopened(config, rogue["tmux"], "End it from Sessions")
        if rogue.get("repo") and rogue.get("pr") and rogue["why"] != history.GONE:   # gone: it ended itself
            top.left(config, rogue["repo"], rogue["pr"], "Sessions")   # what it owed then: not asked again
    said = f"rogue session {words(rogue)} ended from Sessions"
    log_action(config["state_dir"], said)
    return True, said[0].upper() + said[1:]
