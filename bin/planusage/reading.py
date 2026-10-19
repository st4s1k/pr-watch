"""Your plan's numbers for the Usage tab: read through the host's plan (core/planread.py), never while Settings' "Read
my plan's usage" is off, kept 5 minutes in <state_dir>/usage/plan.json (the numbers and when they were read, nothing
else). A failed read is kept the same 5 minutes. A read that fails counts the last reading plus PR Watch's units since for up to an hour; after that the tab
says why, and one line goes to Errors until a read works again."""
import contextlib
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, planread  # noqa: E402
from planusage import share, times  # noqa: E402

FILE = os.path.join("usage", "plan.json")
FAILED = os.path.join("usage", "failed.json")   # the last failed read: when it began, when it was tried, why
KEYS = ("week", "week_reset", "window", "window_reset", "at")
KEPT = 300                                             # seconds a reading is used again
ESTIMATED_FOR = 3600                                   # seconds a failed read is covered by an estimate
MESSAGE = "Can't read your Claude plan's usage"


def on(config):
    """True once the person turned the read on."""
    return (config.get("usage") or {}).get("read") is True


def kept(state_dir):
    """The last good reading ({"week", "week_reset", "window", "window_reset", "at"}), or None."""
    found = files.read_json(os.path.join(state_dir, FILE))
    return found if all(key in found for key in KEYS) else None


def current(host, state_dir, now, passes):
    """The plan's reading now: its numbers with "at" (when they were read) and "estimated" (True when the read failed
    and the numbers are the last ones plus PR Watch's use since, `passes`: share.logged()), or {"failed": {"since",
    "why"}} when it failed for over an hour; None while the read is off (the plan is not touched). A failed read is not
    tried again for 5 minutes."""
    config = host.config()
    if not on(config):
        return None
    last, failure = kept(state_dir), files.read_json(os.path.join(state_dir, FAILED))
    if last and (clock.since(last["at"], now) or KEPT) < KEPT:
        return dict(last, estimated=False)
    if failure and (clock.since(failure.get("at"), now) or KEPT) < KEPT:
        return unread_reading(config, state_dir, now, last, failure, passes)
    try:
        got = (host.plan or planread.read)()
    except planread.Unread as unread:
        failure = {"since": failure.get("since") or times.stamp(now), "at": times.stamp(now), "why": unread.why}
        files.write_json(os.path.join(state_dir, FAILED), failure)
        found = unread_reading(config, state_dir, now, last, failure, passes)
        if "failed" in found:
            host.report("usage", "warning", MESSAGE, detail=unread.why, state_dir=state_dir)
        return found
    reading = dict(got, at=times.stamp(now))
    files.write_json(os.path.join(state_dir, FILE), reading)
    with contextlib.suppress(OSError):
        os.remove(os.path.join(state_dir, FAILED))
    share.learn(state_dir, reading)
    host.recovered("usage", MESSAGE, state_dir=state_dir)
    return dict(reading, estimated=False)


def unread_reading(config, state_dir, now, last, failure, passes):
    """What a failed read gives: the last reading estimated for an hour, then the failure (since the last reading, or
    since the first failed read when there was none)."""
    if last and (clock.since(last["at"], now) or 0) < ESTIMATED_FOR:
        return estimated(state_dir, now, last, passes)
    return {"failed": {"since": last["at"] if last else failure["since"], "why": failure["why"]}}


def estimated(state_dir, now, last, passes):
    """`last` with each period's % grown by PR Watch's units since (over the units a % costs). A period that reset since
    starts again from nothing: the week's next reset is a week on, the window has none until a pass opens one."""
    per_point, found = share.learned(state_dir), dict(last, estimated=True)
    for name, length in share.LENGTHS.items():
        reset = times.moment(last[f"{name}_reset"]) if last[f"{name}_reset"] else None
        gone = bool(reset and reset <= now)
        base, since = (0.0, times.stamp(reset)) if gone else (last[name], last["at"])
        if gone:
            found[f"{name}_reset"] = times.stamp(reset + length) if name == "week" else None
        if per_point[name]:
            base = min(100.0, base + share.total(passes, since) / per_point[name])
        found[name] = base
    return found
