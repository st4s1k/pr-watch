#!/usr/bin/env python3
"""Waits until no build of any tool runs on this Mac (bin/guard/buildprocs.py), for a session that starts a repo's full test
run and must not share the machine with another build. It never counts itself or the shell that calls it, and it
gives up after a limit: it cannot hang.

    buildwait.py [--limit SECONDS] [--poll SECONDS]

It also waits while the 1-minute load is above twice the cores ("the Mac is busy: load 151").
Prints "no build running" and exits 0 when none runs and the load is low; after the limit (default 540 s) prints which build still runs
and exits 1. While it waits it leaves a mark (bin/guard/macwait.py: pr-watch-ctl.sh mac-waits), so PR Watch's own test runs hold.
While it waits it says, one line each time what holds the Mac changes ("waits for: 4242 <its command> …"), so a call moved to
the background still shows it. Run it with a timeout of 600000 ms (a Bash call's most): it gives up before, run it again
while it still names a build.
"""
import contextlib
import os
import sys
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from guard.api import buildprocs  # noqa: E402
from guard.api import macwait  # noqa: E402

LIMIT = 540                                            # under a Bash call's 600 s
POLL = 10


def awake():
    """Seconds on the clock that counts the time the Mac sleeps: the limit is a person's wait, on the wall (time.monotonic
    stops while the Mac sleeps, so a 60 min wait counted 19)."""
    return time.clock_gettime(time.CLOCK_MONOTONIC)


def listing():
    return buildprocs.listing()


def load():
    return os.getloadavg()[0]


def say_now(line):
    print(line, flush=True)


def wait(limit=LIMIT, poll=POLL, sleep=time.sleep, now=awake, me=None, load=load, cores=None, say=say_now,
         state_dir=None):
    """(True, "no build running") once none runs and the load is at most twice the cores, else (False, the line naming
    what still holds the Mac) when `limit` seconds have passed.
    A test run that holds for a waiting session (macwait.holding in `state_dir`) is no build. `say` gets one line each time what holds the Mac changes."""
    start = now()
    cores = cores or os.cpu_count() or 1
    holder = None
    while True:
        builds = buildprocs.running(listing(), me=me, held=macwait.holding(state_dir))
        busy = load()
        if not builds and busy <= 2 * cores:
            return True, "no build running"
        key = builds[0] if builds else "busy"
        if key != holder:
            holder = key
            say(f"waits for: {builds[0][0]} {builds[0][1][:60]}" if builds else f"waits for: the Mac is busy: load {round(busy)}")
        spent = now() - start
        if spent >= limit:
            if builds:
                names = ", ".join(f"{pid} {command[:60]}" for pid, command in builds[:3])
                return False, f"a build still runs after {round(limit)} s: {names}"
            return False, f"the Mac is busy: load {round(busy)} after {round(limit)} s"
        sleep(min(poll, limit - spent))


def state_folder():
    """The state folder, or None when it is not known."""
    try:
        import prwatch
        return prwatch.load()["state_dir"]
    except Exception:                                  # a wait must never fail for its folder
        return None


def marked(state_dir):
    """While it waits, the mark of macwait (bin/guard/macwait.py); none when the state folder is not known."""
    if not state_dir:
        return contextlib.nullcontext()
    return macwait.waiting(state_dir, os.getpid(), os.getcwd())


def main(argv):
    options = {"--limit": LIMIT, "--poll": POLL}
    try:
        while argv:
            name, value, argv = argv[0], argv[1], argv[2:]
            if name not in options:
                raise ValueError(name)
            options[name] = float(value)
    except (IndexError, ValueError):
        print(__doc__)
        return 2
    state_dir = state_folder()
    with marked(state_dir):
        done, line = wait(limit=options["--limit"], poll=options["--poll"], state_dir=state_dir)
    print(line)
    return 0 if done else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
