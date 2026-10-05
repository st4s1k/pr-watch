#!/usr/bin/python3
"""Which Claude Code sessions run on this Mac, from Claude Code's own list: one file per session,
~/.claude/sessions/<pid>.json (its name, folder, session id, busy or idle, its tmux pane), which every Claude Code
session writes (2.1.28x on). A file whose pid is dead, or now another process (its start differs), is a session that
ended. No such folder (another Claude Code version): sessions() is None and nobody shows a presence.

The one place that reads that list: a test points FOLDER (under its own HOME) at its own files. watched(): the
channel files a review's watch (channel.py watch <file>, run by its Monitor) looks at now, from ps.
"""
import json
import os
import sys
from datetime import datetime

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402

FOLDER = os.path.join("~", ".claude", "sessions")
TMUX_PREFIX = "pr-watch-"                              # every tmux session pr-watch starts: background.PREFIX


def started(pids):
    """{pid: its start as ps says it ("Sat Oct  3 16:49:30 2026", spaces folded)} in one ps call; {} when ps fails."""
    if not pids:
        return {}
    shown = prwatch.outside(["ps", "-o", "pid=,lstart=", "-p", ",".join(str(pid) for pid in pids)], timeout=5,
                            env=dict(os.environ, LC_ALL="C"))
    if shown.returncode not in (0, 1):                 # 1: none of them runs any more
        return {}
    found = {}
    for line in shown.stdout.splitlines():
        words = line.split()
        if len(words) > 1 and words[0].isdigit():
            found[int(words[0])] = " ".join(words[1:])
    return found


def watched():
    """The channel files a watch (channel.py watch <file>) looks at now, real paths, from one ps call; None when ps
    cannot tell."""
    shown = prwatch.outside(["ps", "-axww", "-o", "args="], timeout=5, env=dict(os.environ, LC_ALL="C"))
    if shown.returncode != 0:
        return None
    found = set()
    for line in shown.stdout.splitlines():
        words = line.split()
        for at, word in enumerate(words[:-2]):
            if os.path.basename(word) == "channel.py" and words[at + 1] == "watch":
                found.add(os.path.realpath(" ".join(words[at + 2:])))
    return found


def moment(text):
    """A process start as ps says it in the C locale ("Sat Oct  3 16:49:30 2026"), or None."""
    try:
        return datetime.strptime(" ".join(str(text or "").split()), "%a %b %d %H:%M:%S %Y")
    except ValueError:
        return None


def same_start(kept, now):
    """True when the start a session's file keeps is the pid's start now. Claude Code writes it in another time zone
    than ours (UTC, seen 3 h apart), so two starts a whole number of quarter hours apart, within a day, are one."""
    apart = abs((kept - now).total_seconds())
    return apart % 900 == 0 and apart <= 26 * 3600


def running(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:                            # another user's process: it runs
        return True
    except OSError:
        return False
    return True


def read(path):
    try:
        with open(path) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) and isinstance(data.get("pid"), int) else None


def sessions(folder=None):
    """[{pid, session, name, cwd, busy, tmux, pr_watch}] of the sessions that run now (busy: anything but idle; tmux:
    its tmux session's name; pr_watch: one pr-watch started), or None with no list on this Mac."""
    path = os.path.expanduser(folder or FOLDER)
    try:
        entries = sorted(name for name in os.listdir(path) if name.endswith(".json"))
    except OSError:
        return None
    files = [data for data in (read(os.path.join(path, name)) for name in entries) if data and running(data["pid"])]
    starts = started([data["pid"] for data in files if moment(data.get("procStart"))])
    found = []
    for data in files:
        kept, now = moment(data.get("procStart")), moment(starts.get(data["pid"]))
        if kept and starts and not (now and same_start(kept, now)):   # the pid is another process now
            continue
        tmux = str(data.get("tmux") or "").split(":")[0]
        found.append({"pid": data["pid"], "session": data.get("sessionId"), "name": str(data.get("name") or ""),
                      "cwd": str(data.get("cwd") or ""), "busy": data.get("status") != "idle", "tmux": tmux,
                      "pr_watch": tmux.startswith(TMUX_PREFIX)})
    return found


def inside(cwd, folder):
    """True when a session's folder is this folder or one under it."""
    cwd, folder = os.path.realpath(cwd), os.path.realpath(folder)
    return cwd == folder or cwd.startswith(folder.rstrip("/") + "/")
