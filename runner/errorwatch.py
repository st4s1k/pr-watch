#!/usr/bin/python3
"""errorwatch.py: the installed PR Watch's new error records, for the dev board to hand to the session it is open in
(the maintainer, 2026-10-06: "I want actually the devboard to monitor the error log and notify the session it is
opened in when new errors arrive", then "yes").

  errorwatch.py --take       the records to tell now, as JSON, marked told; [] when there is nothing to tell yet
  errorwatch.py --ack ID…    handed over: acknowledged in PR Watch's own Errors, so its panel shows only what the board
                             did not catch (the maintainer: "can the devboard ack the errors so that I would see what
                             errors were not caught by the devboard?"); prints how many, 0 while PR Watch has no command

The board depends on PR Watch, never the other way (the maintainer: "it's important that PR Watch doesn't depend on
devboard, devboard is for development only"): it uses the installed app's own code (bin/prwatch.py: load,
read_errors, acknowledge, with their lock and record format); PR Watch knows nothing of the board.
"""
import datetime
import fcntl
import json
import os
import sys

T = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP_BIN = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
STATE = os.path.join(T, ".errors-told.json")
HEALTH = os.path.join(T, "health.json")
EVERY = 600                                             # s: at most one message per 10 min
SEVERE = ("warning", "error", "critical")


def app():
    """The installed PR Watch's prwatch module, or None when it is not installed."""
    if APP_BIN not in sys.path:
        sys.path.insert(0, APP_BIN)
    try:
        import prwatch
    except ImportError:
        return None
    return prwatch


def state_dir():
    """The installed PR Watch's state folder, from its own config."""
    try:
        return app().load()["state_dir"]
    except Exception:                                   # not installed, no config yet
        return ""


def records(sd):
    try:
        return app().read_errors(sd)
    except Exception:
        return []


def is_open(r):
    failing, recovered = r.get("failingSince") or r.get("firstSeen") or "", r.get("recoveredAt") or ""
    return r.get("severity") in SEVERE and not r.get("acknowledged") and (not recovered or recovered < failing)


def green(now):
    try:
        h = json.load(open(HEALTH))
        fresh = (now - datetime.datetime.fromisoformat(h["at"])).total_seconds() < 300
    except (OSError, ValueError, KeyError):
        return True                                     # no health loop: nothing to hold for
    return h.get("green", True) or not fresh


def load():
    try:
        return json.load(open(STATE))
    except (OSError, ValueError):
        return None


def save(state):
    tmp = STATE + ".tmp"
    with open(tmp, "w") as f:
        json.dump(state, f)
    os.replace(tmp, STATE)


def shown(r):
    return {k: (str(r.get(k))[:600] if r.get(k) is not None else None) for k in
            ("id", "severity", "source", "message", "detail", "fixHint", "link", "firstSeen", "failingSince", "count")}


def take(now, sd):
    state = load()
    found = [r for r in records(sd) if r.get("id")]
    if state is None:                                   # the first run: what is there is known, nothing is said
        save({"told": {r["id"]: r.get("failingSince") or r.get("firstSeen") for r in found}, "sent": None})
        return []
    if not green(now):
        return []
    new = [r for r in found if is_open(r) and state["told"].get(r["id"]) != (r.get("failingSince") or r.get("firstSeen"))]
    sent = state.get("sent")
    if not new or (sent and (now - datetime.datetime.fromisoformat(sent)).total_seconds() < EVERY):
        return []
    for r in new:
        state["told"][r["id"]] = r.get("failingSince") or r.get("firstSeen")
    state["sent"] = now.isoformat(timespec="seconds")
    save(state)
    return [shown(r) for r in new]


def ack(sd, ids):
    """Acknowledged through PR Watch's own acknowledge: how many (a record that fails again later is no longer
    acknowledged there, and is told again here)."""
    try:
        return app().acknowledge(sd, set(ids)) or 0
    except Exception:
        return 0


def untake(ids):
    state = load()
    if state:
        for i in ids:
            state["told"].pop(i, None)
        state["sent"] = None
        save(state)


def main(argv, now=None, sd=None):
    now = now or datetime.datetime.now()
    with open(STATE + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if argv[:1] == ["--take"]:
            sd = sd if sd is not None else state_dir()
            print(json.dumps(take(now, sd) if sd else []))
        elif argv[:1] == ["--ack"]:
            sd = sd if sd is not None else state_dir()
            print(ack(sd, argv[1:]) if sd and argv[1:] else 0)
        elif argv[:1] == ["--untake"]:
            untake(argv[1:])
        else:
            sys.exit(__doc__.strip().splitlines()[0])


if __name__ == "__main__":
    main(sys.argv[1:])
