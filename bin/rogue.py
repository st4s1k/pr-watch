"""Rogue sessions, looked for at every check (background.tick()) and on the Sessions sheet (dashboard/sessionsheet.py):
  - a window of this install's (its PR_WATCH_CONFIG: every install on the Mac shares PR Watch's tmux server, and so
    can you) that no record holds (background/sessions.json, reopened.json);
  - a Claude Code process started with this install's settings (its hook, `background.py why`, in its own jobs folder)
    whose session no record holds, outside every window;
  - a record whose window is gone;
  - a window older than its time limit plus its time open for questions (one someone has open stays).
Each is a red row on the Sessions sheet with End it, and together one warning in Errors once a check finds it again
(a window that closes as the check looks, a process that ends a moment after its window, is no warning), marked
recovered when none is left. PR Watch's own tmux server and the timer are said as such, never rogue: ps shows the
server as "tmux new-session -s pr-watch-billing-72", the name of the first window it ever made, not a session. The
count of the last check is kept in background/rogue.json for the dashboard's Sessions link and the panel.
"""
import os
import re
import signal
import sys
from datetime import datetime, timedelta, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import devhands  # noqa: E402
import sessionend  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
import reviewowes  # noqa: E402
from reviews import api as reviews  # noqa: E402

GROUP = "rogue sessions"                               # one warning in Errors, whatever it lists
HOOK = re.compile(r"background\.py'? why")            # in the --settings of every session PR Watch starts (quoted)
SESSION_ID = re.compile(r"--(?:session-id|resume)[ =]([0-9a-f]{8}-[0-9a-f-]{27})")
GRACE = timedelta(minutes=2)                           # the timer's turn comes every minute
NO_RECORD = "no record holds it"
OVERDUE = "older than its time limit and its time open for questions"
SERVER_LABEL = "PR Watch's tmux server"
TIMER_LABEL = "the review timer"
ELAPSED = re.compile(r"^(?:(?:(\d+)-)?(\d+):)?(\d+):(\d+)$")   # ps's etime: [[dd-]hh:]mm:ss


def stamp(seconds):
    return datetime.fromtimestamp(seconds, timezone.utc).strftime(prwatch.STAMP)


def windows():
    """{tmux name: {"since", "pid" (its pane's process)}} on PR Watch's own server ({} when it does not run), or
    None when tmux cannot tell."""
    listed = background.tmux("list-panes", "-a", "-F", "#{session_name}|#{session_created}|#{pane_pid}")
    if listed.returncode != 0:
        said = listed.stderr or ""
        return {} if "no server running" in said or "error connecting" in said else None
    found = {}
    for line in listed.stdout.splitlines():
        name, created, pid = (line.split("|") + ["", ""])[:3]
        if name and name not in found:
            found[name] = {"since": stamp(int(created)) if created.isdigit() else None,
                           "pid": int(pid) if pid.isdigit() else None}
    return found


def elapsed(text):
    """ps's etime in seconds, or None."""
    parts = ELAPSED.match(text or "")
    if not parts:
        return None
    days, hours, minutes, seconds = (int(part or 0) for part in parts.groups())
    return ((days * 24 + hours) * 60 + minutes) * 60 + seconds


def processes(config, now):
    """[{"pid", "since", "command", "server", "session"}] of the processes that are PR Watch's: its tmux server and
    the Claude Code sessions this install started (its hook in their settings, from its own jobs folder, and a
    session id: not the hook's own runs, nor another install's sessions); [] when ps cannot tell."""
    listed, jobs = prwatch.outside(["ps", "-axww", "-o", "pid=,etime=,command="], timeout=30), jobfiles.home(config)
    found = []
    for line in listed.stdout.splitlines() if listed.returncode == 0 else []:
        pid, age, command = (line.split(None, 2) + ["", ""])[:3]
        words = command.split()
        server = bool(words) and os.path.basename(words[0]) == "tmux" \
            and f"-L {background.SERVER} new-session" in command
        claude = HOOK.search(command) and SESSION_ID.search(command) and os.path.join(jobs, "") in command
        if not pid.isdigit() or not (server or claude):
            continue
        seconds = elapsed(age)
        found.append({"pid": int(pid), "command": command, "server": server,
                      "since": (now - timedelta(seconds=seconds)).strftime(prwatch.STAMP) if seconds is not None
                      else None, "session": None if server else SESSION_ID.search(command).group(1)})
    return found


def scan(config, now):
    """What runs now and what PR Watch holds: {"windows", "processes", "sessions" (sessions.json), "reopened"
    (reopened.json)}; None when tmux is not there or cannot tell."""
    if not background.tool("tmux"):
        return None
    try:
        found = windows()
    except Exception:                                  # a tmux call that hangs: the next check looks again
        return None
    if found is None:
        return None
    held = records(config)
    known = set(held["sessions"]) | {name.removesuffix(".next") for name in held["reopened"]} | {background.TIMER}
    found = {name: window for name, window in found.items() if name in known or ours(name)}
    return dict(held, windows=found, processes=processes(config, now))


def ours(name):
    """True for a window this install started (its PR_WATCH_CONFIG is this config): another install's, or one of
    yours, on the same server is never this one's to end."""
    said = background.tmux("show-environment", "-t", f"={name}", "PR_WATCH_CONFIG")
    return said.returncode == 0 and said.stdout.strip() == f"PR_WATCH_CONFIG={prwatch.config_path()}"


def records(config):
    """{"sessions": sessions.json's records, "reopened": reopened.json's}, by tmux name."""
    return {kept: {name: record for name, record in background.load(background.home(config, f"{kept}.json"), {})
                   .items() if isinstance(record, dict)} for kept in ("sessions", "reopened")}


def overdue(config, record, now):
    """A pass's window past its time limit and its time open for questions; one someone has open (sessionend.busy()),
    one your session replies to (sessionend.replied(): its time open counts from your last message), or one that owes
    your session an answer (sessionend.owes(): it stays until it answers), stays."""
    try:
        late = prwatch.parse_stamp(record["startedAt"]) + timedelta(minutes=int(record["limit"]) + int(record["stay"]))
    except (KeyError, TypeError, ValueError):
        return False
    last = sessionend.replied(config, record)[0]
    late = max(late, last + timedelta(minutes=int(record["stay"]))) if last else late
    return now > late + GRACE and not sessionend.busy(config, record, record.get("name"), background.SERVER,
                                                      background.tmux) and not sessionend.owes(config, record)


def rogues(config, found, now):
    """[{"tmux" or "pid", "why", "since", "repo", "pr", "session"}] of `found` (scan())."""
    shown = []
    held = set(found["sessions"]) | {name for name in found["reopened"] if not name.endswith(".next")}
    making = {name[:-len(".next")] for name in found["reopened"] if name.endswith(".next")}   # reopen() makes it now
    for name, window in sorted(found["windows"].items()):
        if name != background.TIMER and name not in held and name not in making:
            shown.append({"tmux": name, "why": NO_RECORD, "since": window["since"]})
    for kept in ("sessions", "reopened"):
        for name, record in sorted(found[kept].items()):
            if name.endswith(".next"):
                continue
            mark = {"tmux": name, "since": record.get("startedAt") or record.get("openedAt"), "repo": record.get("repo"),
                    "pr": record.get("pr"), "session": record.get("session")}
            if name not in found["windows"]:
                shown.append(dict(mark, why=reviews.WINDOW_GONE))
            elif kept == "sessions" and overdue(config, record, now):
                shown.append(dict(mark, why=OVERDUE))
    sessions = {record.get("session") for kept in ("sessions", "reopened") for record in found[kept].values()}
    panes = {window["pid"] for window in found["windows"].values()}
    for process in found["processes"]:
        if not process["server"] and process["session"] not in sessions and process["pid"] not in panes:
            shown.append({"pid": process["pid"], "why": NO_RECORD, "since": process["since"],
                          "session": process["session"]})
    return shown


def own(found):
    """PR Watch's own parts that look like sessions: the review timer's window and its tmux server, each said as such."""
    parts = [{"own": TIMER_LABEL, "tmux": background.TIMER, "since": found["windows"][background.TIMER]["since"]}] \
        if background.TIMER in found["windows"] else []
    return parts + [{"own": SERVER_LABEL, "pid": process["pid"], "since": process["since"]}
                    for process in found["processes"] if process["server"]]


def words(rogue):
    return f"{'tmux ' + rogue['tmux'] if rogue.get('tmux') else 'process ' + str(rogue['pid'])} ({rogue['why']})"


def check(config, now):
    """Each check: sessions.log kept true (reviews.tidy_history()), then the rogue sessions said: one warning in Errors
    while some that the last check found are still there, recovered when none is left; their count kept for the
    dashboard (rogue.json, with what this check saw). Never raises."""
    try:
        found = scan(config, now)
        if found is None:
            return
        books = [background.home(config, f"{kept}.json") for kept in ("sessions", "reopened")]
        reviews.tidy_history(config, now, books, how=devhands.how_ended)
        path = background.home(config, "rogue.json")
        seen, before = rogues(config, found, now), set(background.load(path, {}).get("seen") or [])
        shown = [rogue for rogue in seen if words(rogue) in before]
        prwatch.write_json(path, {"at": now.strftime(prwatch.STAMP), "count": len(shown),
                                  "seen": [words(rogue) for rogue in seen]})
        when = now.strftime(prwatch.STAMP)
        if not shown:
            prwatch.recovered(background.SOURCE, "", group=GROUP, state_dir=config["state_dir"], at=when)
            return
        prwatch.report(background.SOURCE, "warning", f"{len(shown)} rogue session{'s' if len(shown) != 1 else ''}: "
                       + "; ".join(words(rogue) for rogue in shown), detail="\n".join(words(rogue) for rogue in shown),
                       fix_hint="Sessions (beside Activity) shows each as a red row: End it closes it.",
                       group=GROUP, state_dir=config["state_dir"], at=when)
    except Exception as failure:                       # the check must never stop the watcher's cycle
        prwatch.report(background.SOURCE, "warning", f"The look for rogue sessions failed: {prwatch.one_line(failure)}",
                       state_dir=config["state_dir"])


def count(config):
    """The rogue sessions the last check found (background/rogue.json)."""
    kept = background.load(background.home(config, "rogue.json"), {}).get("count")
    return kept if isinstance(kept, int) else 0


def end_it(config, tmux=None, pid=None, now=None):
    """End it on a red row: the rogue session is ended, only while it is still one (a record PR Watch holds again, or
    its own parts, are never touched). A window no record holds is closed, a process stopped; a record whose window
    is gone or that is past its time is ended as Stop or End session end one. Returns (ok, message)."""
    now = now or prwatch.clock()
    found = scan(config, now)
    rogue = next((one for one in rogues(config, found, now) if (tmux and one.get("tmux") == tmux)
                  or (pid and one.get("pid") == pid)), None) if found else None
    if rogue is None:
        return False, "It is not a rogue session now: nothing was ended."
    if rogue.get("pid"):
        try:
            os.kill(rogue["pid"], signal.SIGTERM)
        except OSError as failure:
            return False, f"Process {rogue['pid']} was not stopped: {failure}"
    elif rogue["why"] == NO_RECORD:
        background.kill(rogue["tmux"])
    elif rogue["tmux"] in found["sessions"]:
        background.end(config, rogue["repo"], rogue["pr"], by="Sessions")
    else:
        background.close_reopened(config, rogue["tmux"], "End it from Sessions")
        if rogue.get("repo") and rogue.get("pr") and rogue["why"] != reviews.WINDOW_GONE:   # gone: it ended itself
            reviewowes.left(config, rogue["repo"], rogue["pr"], "Sessions")   # what it owed then: not asked again
    said = f"rogue session {words(rogue)} ended from Sessions"
    prwatch.log_action(config["state_dir"], said)
    return True, said[0].upper() + said[1:]
