"""The maintainer's average work day, for the "auto" choice of "Builds may use" (the maintainer, 2026-10-15: "is there an
auto mode as well that calculates how much to distribute in percentages"): the last 28 whole days before today (this
Mac's time), Monday to Friday, the replies that are not the runners' (their own sessions and PR Watch's), in % of the
week. Worked out once a day and kept in usage/usage-workday.json, so the gate does not read 4 weeks of logs at each ask.
Pure but learned(), which reads and writes that file.
"""
import json
import os
from datetime import timedelta

import builds

HERE = os.path.dirname(os.path.abspath(__file__))
FILE = os.path.join(HERE, "usage-workday.json")
DAYS = 28                                                # the weeks it learns from
WORK_DAYS = 5                                            # Mon-Fri: weekday() under it


def average(rows, root, ids, per_pct, now):
    """The average work day in % of the week: the units of `rows` ((time, units, output, path) each) that are not the
    runners' (`ids`, builds.py), on Mon-Fri of the last 28 days before today, over `per_pct` (units in 1 % of the week),
    over the work days counted from the first row's date (at most 28 days back). None with no rows there or no `per_pct`."""
    today = now.astimezone().date()
    first = today - timedelta(days=DAYS)
    seen = [r for r in rows if first <= r[0].astimezone().date() < today]
    if not seen or not per_pct:
        return None
    begin = min(r[0].astimezone().date() for r in seen)
    days = sum((begin + timedelta(days=i)).weekday() < WORK_DAYS for i in range((today - begin).days))
    spent = sum(r[1] for r in seen
                if r[0].astimezone().weekday() < WORK_DAYS and not builds.is_runner(r[3], root, ids))
    return spent / per_pct / days if days else None


def learned(now, compute):
    """The work day (%) as of today: the file's when it is from today's date (this Mac's time), else `compute()`'s,
    written to the file (tmp + replace: the gate and the board's run may write at once) when it is a number."""
    today = f"{now.astimezone():%Y-%m-%d}"
    try:
        with open(FILE) as f:
            kept = json.load(f)
        if kept["date"] == today and isinstance(kept["day"], (int, float)):
            return float(kept["day"])
    except (OSError, ValueError, KeyError, TypeError):
        pass
    day = compute()
    if day is not None:
        tmp = f"{FILE}.{os.getpid()}.tmp"
        with open(tmp, "w") as out:
            json.dump({"date": today, "day": day}, out)
        os.replace(tmp, FILE)
    return day
