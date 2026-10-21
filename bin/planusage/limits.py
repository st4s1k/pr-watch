"""The Usage tab's limits as pure numbers (nothing read, nothing written): the week budget's line over the week, what
a pass needs, and when the line has room for it. Percents are of the whole week unless said. The line is the
maintainer's 2026-10-20 curve: from 0, at twice the calendar's pace, into one day's head start, with a rounded corner."""
import math
import sys
from datetime import datetime, timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

CORNER = 1.0                                           # roundness of the line's turn, in % of the week
HEAD_START = 100 / 7                                   # one day of the week, in % of it
HOURS_A_GAP = 8                                        # the default gap: what the line climbs in about 8 hours
WEEK_HOURS = 168


def softmin(a, b, roundness):
    """The smaller of a and b with a rounded corner."""
    top = max(-a, -b)                                  # taken out first: exp() cannot overflow
    return -(top + roundness * math.log(math.exp((-a - top) / roundness) + math.exp((-b - top) / roundness)))


def first(test, low, high):
    """The first moment from `low` to `high` (datetimes) where the rising `test` is true, to a hundredth of a second;
    None when it is not true at `high`."""
    if not test(high):
        return None
    near, far = 0.0, (high - low).total_seconds()
    while far - near > 0.01:
        mid = (near + far) / 2
        near, far = (near, mid) if test(low + timedelta(seconds=mid)) else (mid, far)
    return low + timedelta(seconds=far)


def calendar(start, reset, at):
    """Where `at` is in the week from `start` to `reset`, in %."""
    return (at - start).total_seconds() / (reset - start).total_seconds() * 100


def budget_at(budget, start, reset, at):
    """The budget line at `at`, in % of the week: `budget` % of the week, spread over it."""
    cal = min(100.0, max(0.0, calendar(start, reset, at)))
    return budget / 100 * max(0.0, min(100.0, softmin(2 * cal, cal + HEAD_START, CORNER)))


def default_gap(budget):
    """The resume row's gap under the line when none is set: the line's climb in about 8 hours, to 0.1 (1.0 at 20 %)."""
    return round(budget * HOURS_A_GAP / WEEK_HOURS, 1)


def fits(use, running, one, line):
    """True when PR Watch's use so far, what the running passes still cost and one more pass stay under `line`."""
    return use + running + one <= line


def until_line(budget, start, reset, need):
    """The first moment the budget line reaches `need` % of the week, else the reset."""
    return first(lambda at: budget_at(budget, start, reset, at) >= need, start, reset) or reset


NUMBERS = ("week", "window", "stop_week", "stop_window", "gap")


def settings(usage):
    """The "usage" block of config.json with its numbers as numbers: the page saves a limit it picked from a list as text
    ("20"); a number, a whole one as an int, or None for none and for what does not read."""
    found = dict(usage)
    for key in NUMBERS:
        try:
            value = float(usage.get(key))
            found[key] = int(value) if value.is_integer() else value
        except (TypeError, ValueError):
            found[key] = None
    return found
