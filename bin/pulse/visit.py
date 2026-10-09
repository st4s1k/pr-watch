"""When you last looked at the dashboard on this Mac: <state_dir>/pulse/visit.json, {"at": a stamp}, written when the
dashboard opens or shows again on the Mac itself (never the panel, the pulse page or the phone). The pulse page counts
what moved since then; before the day's first visit, since the working hours' start."""
import json
import os
import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from pulse import logfile, record  # noqa: E402

FILE = "visit.json"


def stamp(moment):
    return moment.astimezone(timezone.utc).strftime(clock.STAMP)


def path(state_dir):
    return os.path.join(state_dir, record.FOLDER, FILE)


def seen(state_dir, now):
    """The dashboard was looked at `now`."""
    files.write_json(path(state_dir), {"at": stamp(now)})


def last(state_dir):
    """The last visit's stamp, or None (none yet, or a file that does not read)."""
    try:
        with open(path(state_dir), encoding="utf-8") as source:
            found = json.load(source)
    except (OSError, ValueError):
        return None
    return found.get("at") if isinstance(found, dict) and isinstance(found.get("at"), str) else None


def hours_start(hours_from, now):
    """Today's start of the working hours ("08:00", local time) as a stamp in UTC; None when it does not read."""
    try:
        hour, minute = (int(part) for part in hours_from.split(":"))
        local = now.astimezone()
        return stamp(datetime(local.year, local.month, local.day, hour, minute).astimezone())
    except (AttributeError, ValueError):
        return None


def since(last_at, hours_from, now):
    """Where the pulse page's counts start: the last visit when it was today; else today's working hours' start
    (hours_from, None while they are off) once it has come; else the day's start. Never before the day began: the
    counts are always of today's moves."""
    day, at = logfile.day_start(now), stamp(now)
    if last_at and day <= last_at <= at:
        return last_at
    start = hours_start(hours_from, now) if hours_from else None
    return start if start and day <= start <= at else day
