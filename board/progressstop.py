"""progressstop.py: the dev board's Stop as progress.py reads it. runner/stop.sh writes state/STOPPED: its first line
"<time> now|after", a "waits: <what>" line for each wait, "ended <time>" once everything ended; Start removes it.
While it is there, a runner that does not run was stopped by you: no red stop, no toast, no Stuck row."""
from progressbase import paths


def stop():
    """{"how": "now" | "after", "since": "HH:MM", "waits": what it waits for now ("" once ended), "ended": "HH:MM" or
    ""}, or None when nothing was stopped."""
    try:
        with open(paths.STOPPED) as f:
            lines = f.read().splitlines()
    except OSError:
        return None
    first = (lines[0] if lines else "").split(" ")
    waits = [l[len("waits: "):] for l in lines if l.startswith("waits: ")]
    ended = [l[len("ended "):] for l in lines if l.startswith("ended ")]
    return {"how": "after" if first[-1] == "after" else "now", "since": first[0][11:16],
            "waits": "" if ended or not waits else waits[-1], "ended": ended[-1][11:16] if ended else ""}


def quiet(data):
    """Stopped by you: each runner's own stop is no alarm, and one that ended says "off" (the board says the stop once,
    in amber)."""
    for r in (data["runner"], (data.get("bugs") or {}).get("runner"), (data.get("tools") or {}).get("runner")):
        if r:
            r["stopped"] = None
            if r.get("state") == "stopped":
                r["state"] = "off"


def words(st):
    """The stop in one plain line, for /progress."""
    if st["ended"]:
        return (f"Stopped by you at {st['ended']}: nothing runs (the runners, the tests job, the errors loop, the health "
                "check, the watchdog). Start (run-queue.sh start) starts it all again; interrupted items build again.")
    how = "now" if st["how"] == "now" else "after the current items"
    return f"Stopping {how} (pressed at {st['since']})" + (f": waits for {st['waits']}." if st["waits"] else ".")
