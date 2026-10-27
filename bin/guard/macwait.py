#!/usr/bin/python3
"""A session that waits for the Mac (bin/buildwait.py) leaves a mark while it waits, so PR Watch's own test runs and the
tools that start work hold for it: <state_dir>/macwait/<pid>.json {"pid", "since" (a stamp), "folder", "key" (the
ticket key the folder names, or null)}. A mark whose process is gone counts as none.

    macwait.py list [--json]     one line per live mark: "ABC-123 waits for the Mac since 13:17 (pid 75681)"
    macwait.py hold              returns once no mark is live, or after 20 min; says once who it waits for (tests/run.sh)

Why: the maintainer, 2026-10-21: a ticket session waited 60 min on the dev pipeline's own test run, and nothing told
that run to hold ("ticket work never waits on the dev pipeline").
"""
import contextlib
import json
import os
import signal
import sys
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from cards.api import ticketkey  # noqa: E402
from core import alive, clock, files  # noqa: E402

FOLDER = "macwait"                                     # in the state folder
HELD = "machold"                                       # in the state folder: the runs that hold, so no build
POLL, LIMIT = 10, 1200                                 # s: how often a run looks, how long it holds at most


def path(state_dir, pid):
    return os.path.join(state_dir, FOLDER, f"{pid}.json")


def key_of(folder):
    """The ticket key a folder's path names (the last one), or None."""
    found = ticketkey.KEY.findall(folder or "")
    return found[-1] if found else None


def leave(state_dir, pid, folder):
    """Keeps the mark of process `pid`, waiting in `folder`."""
    files.write_json(path(state_dir, pid), {"pid": pid, "since": clock.now(), "folder": folder, "key": key_of(folder)})


def remove(state_dir, pid):
    try:
        os.remove(path(state_dir, pid))
    except OSError:
        pass


def mark_hold(state_dir, pid):
    """Keeps the mark of the run `pid`, which holds for a waiting session."""
    files.write_json(os.path.join(state_dir, HELD, f"{pid}.json"), {"pid": pid, "since": clock.now()})


def unmark_hold(state_dir, pid):
    try:
        os.remove(os.path.join(state_dir, HELD, f"{pid}.json"))
    except OSError:
        pass


@contextlib.contextmanager
def _marked(keep, drop):
    """`keep()` runs inside the block and `drop()` after it: done, given up, an error or SIGTERM (which ends the
    process as an exit, so this cleanup runs)."""
    def stop(number, frame):
        raise SystemExit(128 + number)
    before = signal.signal(signal.SIGTERM, stop)
    keep()
    try:
        yield
    finally:
        drop()
        signal.signal(signal.SIGTERM, before)


def waiting(state_dir, pid, folder):
    """The mark of a session that waits: there inside the block, gone after it."""
    return _marked(lambda: leave(state_dir, pid, folder), lambda: remove(state_dir, pid))


def running(marks):
    """The marks whose process runs; one whose process is unknown (ps failed) holds, LIMIT still ends the wait."""
    live = alive.alive_pids({mark.get("pid"): None for mark in marks})
    return [mark for mark in marks if live[mark.get("pid")] is not False]


def holding(state_dir):
    """The pids of the runs that hold and still run: not builds yet (bin/guard/buildprocs.py)."""
    folder = os.path.join(state_dir, HELD) if state_dir else ""
    try:
        names = sorted(os.listdir(folder))
    except OSError:
        return []
    marks = [files.read_json(os.path.join(folder, name)) for name in names if name.endswith(".json")]
    return [mark["pid"] for mark in running(marks)]


def live(state_dir):
    """The marks of processes that still run, oldest first; a dead one's file is left alone."""
    folder = os.path.join(state_dir, FOLDER)
    try:
        names = sorted(os.listdir(folder))
    except OSError:
        return []
    marks = [files.read_json(os.path.join(folder, name)) for name in names if name.endswith(".json")]
    return sorted(running(marks), key=lambda mark: mark.get("since") or "")


def line(mark):
    at = clock.parse_stamp(mark["since"]).astimezone().strftime("%H:%M") if mark.get("since") else "?"
    return f"{who(mark)} waits for the Mac since {at} (pid {mark.get('pid')})"


def who(mark):
    return mark.get("key") or os.path.basename((mark.get("folder") or "").rstrip("/")) or "a session"


def hold(state_dir, say=print, sleep=time.sleep, now=lambda: time.clock_gettime(time.CLOCK_MONOTONIC)):
    """Returns once no mark is live, or after LIMIT s (the run then goes on); says once who it waits for. True when no
    mark was left. While it waits, the run that called it (its parent) is marked as holding."""
    marks = live(state_dir)
    if not marks:
        return True
    run = os.getppid()
    with _marked(lambda: mark_hold(state_dir, run), lambda: unmark_hold(state_dir, run)):
        start = now()
        say(f"waiting: a ticket session waits for the Mac ({', '.join(who(mark) for mark in marks)})")
        while True:
            if now() - start >= LIMIT:
                return False
            sleep(POLL)
            if not live(state_dir):
                return True


def main(argv):
    if not argv or argv[0] not in ("list", "hold") or set(argv[1:]) - {"--json"}:
        print(__doc__)
        return 2
    from core import home
    try:
        if not os.path.isfile(home.config_path()):
            raise SystemExit
        state_dir = home.state_dir()
    except (OSError, KeyError, SystemExit):            # no config here: nothing waits
        return 0 if argv[0] == "hold" else 2
    if argv[0] == "hold":
        hold(state_dir)
        return 0
    marks = live(state_dir)
    if "--json" in argv:
        print(json.dumps(marks))
    else:
        for mark in marks:
            print(line(mark))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
