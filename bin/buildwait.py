#!/usr/bin/env python3
"""Waits until no build of any tool runs on this Mac (bin/buildprocs.py), for a session that starts a repo's full test
run and must not share the machine with another build. It never counts itself or the shell that calls it, and it
gives up after a limit: it cannot hang.

    buildwait.py [--limit SECONDS] [--poll SECONDS]

Prints "no build running" and exits 0 when none runs; after the limit (default 1200 s) prints which build still runs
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


def wait(limit=LIMIT, poll=POLL, sleep=time.sleep, now=time.monotonic, me=None):
    """(True, "no build running") once none runs, else (False, the line naming the build still running) when `limit`
    seconds have passed."""
    start = now()
    while True:
        builds = buildprocs.running(listing(), me=me)
        if not builds:
            return True, "no build running"
        spent = now() - start
        if spent >= limit:
            names = ", ".join(f"{pid} {command[:60]}" for pid, command in builds[:3])
            return False, f"a build still runs after {round(limit)} s: {names}"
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
