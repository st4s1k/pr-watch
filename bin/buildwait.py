#!/usr/bin/env python3
"""Waits until no build of any tool runs on this Mac (bin/buildprocs.py), for a session that starts a repo's full test
run and must not share the machine with another build. It never counts itself or the shell that calls it, and it
gives up after a limit: it cannot hang.

    buildwait.py [--limit SECONDS] [--poll SECONDS]

It also waits while the 1-minute load is above twice the cores ("the Mac is busy: load 151").
Prints "no build running" and exits 0 when none runs and the load is low; after the limit (default 1200 s) prints which build still runs
and exits 1. Run it with a timeout in the tool call, one longer than the limit.
"""
import os
import sys
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import buildprocs  # noqa: E402

LIMIT = 1200
POLL = 10


def listing():
    return buildprocs.listing()


def load():
    return os.getloadavg()[0]


def wait(limit=LIMIT, poll=POLL, sleep=time.sleep, now=time.monotonic, me=None, load=load, cores=None):
    """(True, "no build running") once none runs and the load is at most twice the cores, else (False, the line naming
    what still holds the Mac) when `limit` seconds have passed."""
    start = now()
    cores = cores or os.cpu_count() or 1
    while True:
        builds = buildprocs.running(listing(), me=me)
        busy = load()
        if not builds and busy <= 2 * cores:
            return True, "no build running"
        spent = now() - start
        if spent >= limit:
            if builds:
                names = ", ".join(f"{pid} {command[:60]}" for pid, command in builds[:3])
                return False, f"a build still runs after {round(limit)} s: {names}"
            return False, f"the Mac is busy: load {round(busy)} after {round(limit)} s"
        sleep(min(poll, limit - spent))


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
    done, line = wait(limit=options["--limit"], poll=options["--poll"])
    print(line)
    return 0 if done else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
