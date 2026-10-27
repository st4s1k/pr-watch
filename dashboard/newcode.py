"""A dashboard runs the code on disk, never an older one, nor a mix of the two. Once that code changes (an update's
swap, a git pull) it restarts: at its own loop's turn (with no page open, also while phone access keeps it up), at
the update's signal (bin/updaterestart.py) and at its next request; a restart begun while an update runs starts the
new server only once the update is done (Restart). A start never reuses a dashboard that runs other code: it
stops that one and takes its place. The run file (.dashboard.json) names the code each one runs."""
import os
import signal
import socket
import sys
import threading
import time
import urllib.request

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import updaterestart  # noqa: E402
from core import alive  # noqa: E402

TURN = float(os.environ.get("PR_WATCH_CODE_TURN") or 15)   # s between two looks at the code on disk
LOOK = float(os.environ.get("PR_WATCH_CODE_LOOK") or 1)    # s a request's look holds (a checkout's is a git process)
UPDATE_TURN = 0.5                                        # s between two looks at whether an update still runs
HANDOVER_WAIT = 3                                        # s a start waits for a restart the stopped one began


def follow(started, running, may, restart):
    """A server started on `started` restarts on new code (restart(), when may() lets it): its loop, the update's
    signal (set here: call it from the main thread). Returns what each request calls."""
    how = (started, running, may, restart)
    if not started:                                      # neither a git checkout nor the app: no restart
        return nothing
    threading.Thread(target=watch, args=how, daemon=True).start()
    signal.signal(updaterestart.SIGNAL,
                  lambda *_: threading.Thread(target=restart_if_moved, args=how, daemon=True).start())
    return Requests(*how)


def nothing():
    """What a request calls on a server that cannot restart on new code (before its start, or no code to tell)."""


def restart_if_moved(started, running, may, restart):
    """restart() when running() names other code than `started` and may() lets it; True when it did. A look that
    fails is no new code."""
    if moved(started, running) and may():
        restart()
        return True
    return False


def moved(started, running):
    """True when the code on disk is told and is not `started`, the code this process started on."""
    now = current(running)
    return bool(started and now and now != started)


def watch(started, running, may, restart, turn=TURN):
    """Its own loop: restart_if_moved every `turn` s, until it restarted."""
    while True:
        time.sleep(turn)
        if restart_if_moved(started, running, may, restart):
            return


UPDATING_PAGE = (b'<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="1">'
                 b"<title>PR Watch</title><p style=\"font:16px system-ui;margin:3em\">PR Watch is updating. "
                 b"This page reloads by itself.")


def page_or_wait(started, running, build):
    """(code, body, headers) of a page: build()'s while this server runs the code on disk, else a short page that
    reloads itself (503, Retry-After) until the new server takes over: its lists are the old code's, the files it
    would read the new, a mix that fails to start."""
    if moved(started, running):
        return 503, UPDATING_PAGE, {"Retry-After": "1"}
    return 200, build(), {}


class Requests:
    """A request to a server on older code restarts it: restart_if_moved at most once per `every` s."""

    def __init__(self, *how, every=LOOK, clock=time.monotonic):
        self.how, self.every, self.clock, self.looked = how, every, clock, None

    def __call__(self):
        now = self.clock()
        if self.looked is None or now - self.looked >= self.every:
            self.looked = now
            restart_if_moved(*self.how)


class Restart:
    """This server's one restart on new code. Begun once (its loop, the update's signal, a request and Update now may
    ask at one moment), it waits for the running update's end, then hands over (hand_over(): this server stops and the
    next one starts on its port and token); a stop meanwhile (SIGTERM: a start took its place, or Quit) cancels it."""

    def __init__(self, installing, hand_over, turn=UPDATE_TURN):
        self.installing, self.hand_over, self.turn = installing, hand_over, turn
        self.once = threading.Lock()
        self.requested, self.handed_over, self.stopped = threading.Event(), threading.Event(), threading.Event()

    def may(self):
        """Not twice."""
        return not self.requested.is_set()

    def begin(self):
        with self.once:
            if self.requested.is_set():
                return
            self.requested.set()
        threading.Thread(target=self.go, daemon=True).start()

    def go(self):
        wait_for_update_end(self.installing, self.turn)
        if not self.stopped.is_set():
            self.hand_over()
            self.handed_over.set()

    def stop(self):
        self.stopped.set()

    def before_exit(self, wait=15):
        """Once the server stopped: waits for the hand-over that runs (the new server started), unless it was stopped
        from outside (no hand-over comes then)."""
        if self.requested.is_set() and not self.stopped.is_set():
            self.handed_over.wait(timeout=wait)


def wait_for_update_end(installing, turn=UPDATE_TURN):
    """Returns once no update runs (installing() is false; one that cannot be told counts as none): a restart begun
    before the update's swap, or after it, starts the new server only once the update is done, never on files still
    being replaced, nor in the middle of a re-apply (Update now runs it in this very server)."""
    while True:
        try:
            if not installing():
                return
        except Exception:
            return
        time.sleep(turn)


def reusable(runfile, pids, repo, running):
    """The address of this copy's running dashboard when it runs the code on disk and answers, else None. One on other
    code (or from before the run file named it) is stopped first, never asked anything (a read would make it restart
    by itself, a second new server), and only when it is one of this install's (`pids`: .dashboard-pids/<pid>); the
    start that asked takes its port. One that handed over meanwhile to a server on this code is reused."""
    info = updaterestart.run_file(runfile)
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
        info = updaterestart.run_file(runfile)
        if info.get("pid") not in (None, old) and info.get("code") == code and answers(info):
            return info["url"]
        time.sleep(0.1)
    return None


def answers(info):
    """Its pid lives and its status answers (the same code: a read starts no restart)."""
    try:
        if alive.alive_pid(info["pid"]) is False:
            return False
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
