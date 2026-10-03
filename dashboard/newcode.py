"""A dashboard runs the code on disk, never an older one. Its own loop restarts it once that code changes (an update's
swap, a git pull), with no page open and also while phone access keeps it up; a start never reuses a dashboard that
runs other code: it stops that one and takes its place. The run file (.dashboard.json) names the code each one runs."""
import json
import os
import signal
import socket
import time
import urllib.request

TURN = float(os.environ.get("PR_WATCH_CODE_TURN") or 15)   # s between two looks at the code on disk
HANDOVER_WAIT = 3                                        # s a start waits for a restart the stopped one began


def watch(started, running, may, restart, turn=TURN):
    """Restarts the server (restart()) once running() names other code than `started`, when may() lets it (not while
    an update still runs: it looks again a turn later). A look that fails is tried again a turn later."""
    while True:
        time.sleep(turn)
        try:
            now = running()
        except Exception:
            continue
        if now and now != started and may():
            restart()
            return


def reusable(runfile, pids, repo, running):
    """The address of this copy's running dashboard when it runs the code on disk and answers, else None. One on other
    code (or from before the run file named it) is stopped first, never asked anything (a read would make it restart
    by itself, a second new server), and only when it is one of this install's (`pids`: .dashboard-pids/<pid>); the
    start that asked takes its port. One that handed over meanwhile to a server on this code is reused."""
    info = run_file(runfile)
    if info.get("repo", repo) != repo:                   # another copy's server: that one shows its own files
        return None
    code = current(running)
    if info.get("pid") and info.get("code") != code and os.path.exists(os.path.join(pids, str(info["pid"]))):
        stop(info["pid"], info.get("port"))
        return handed_over(runfile, info["pid"], code)
    return info["url"] if info.get("url") and info.get("code") == code and answers(info) else None


def handed_over(runfile, old, code, wait=HANDOVER_WAIT):
    """The server the stopped one was already restarting on (its own loop or a page's read had asked), once it names
    itself in the run file within `wait` s; None: none, the start goes on and takes the port."""
    for _ in range(int(wait / 0.1)):
        info = run_file(runfile)
        if info.get("pid") not in (None, old) and info.get("code") == code and answers(info):
            return info["url"]
        time.sleep(0.1)
    return None


def run_file(runfile):
    try:
        with open(runfile) as run:
            return json.load(run)
    except (OSError, ValueError):
        return {}


def answers(info):
    """Its pid lives and its status answers (the same code: a read starts no restart)."""
    try:
        os.kill(info["pid"], 0)
        with urllib.request.urlopen(info["url"].replace("/?t=", "/api/status?t="), timeout=30) as answer:
            return answer.status == 200
    except Exception:
        return False


def current(running):
    try:
        return running()
    except Exception:                                    # neither a git checkout nor the app
        return None


def stop(pid, port, wait=10.0):
    """SIGTERM: the server shuts down; waits (up to `wait` s) until its port no longer answers, so the start that
    stopped it can take that port."""
    try:
        os.kill(pid, signal.SIGTERM)
    except OSError:
        return
    for _ in range(int(wait / 0.1)):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.5).close()
        except (OSError, TypeError):                     # refused: it is gone (no port named: nothing to wait for)
            return
        time.sleep(0.1)
