"""The builds' curve and the pause curve (the maintainer, 2026-10-20: "starting slow ... and then gradually becoming
parallel with the calendar line", "the transition from angle to parallel could be smooth", "can we make smoothness
configurable as well"; shape: mockups/usage-buildcurve). Pure: budget.py and usage.py give it the numbers.

The builds' line starts at 0, climbs at "start" % a day, and turns into the calendar less "under" %; the pause line
starts at 0, climbs "pause_start" times the calendar's pace, and turns into the calendar plus the points. Each turn is a
rounded corner (softmax, softmin) of roundness "corner" %; a corner of 0 is the plain max or min. From the free moment
to the reset the builds' line is 100: they may use everything left.
"""
import math
from collections import namedtuple
from datetime import datetime, time, timedelta

# The builds' curve: its start (at0) and reset, its slope at the start (per_sec, % a second), % under the calendar, the
# corner, and the moment the builds are free (None: never). end is None, as a Line's "at the reset" (budget.gate()).
Curve = namedtuple("Curve", "at0 reset per_sec under corner free end")


def softmax(a, b, r):
    """The larger of a and b with a rounded corner of roundness r; the plain max for r of 0 or less."""
    if r <= 0:
        return max(a, b)
    m = max(a, b)                                        # taken out first: exp() cannot overflow
    return m + r * math.log(math.exp((a - m) / r) + math.exp((b - m) / r))


def softmin(a, b, r):
    """The smaller of a and b with a rounded corner of roundness r."""
    return -softmax(-a, -b, r)


def calendar(at0, reset, at):
    """The calendar at `at`, % of the span from `at0` to `reset`."""
    return (at - at0).total_seconds() / (reset - at0).total_seconds() * 100


def free_from(day, hour, reset):
    """The latest moment before `reset` at `hour` o'clock on `day` (1 Monday to 7 Sunday), this Mac's time."""
    end = reset.astimezone().replace(tzinfo=None)
    back = (end.isoweekday() - day) % 7
    moment = datetime.combine(end.date() - timedelta(days=back), time(hour))
    if moment >= end:
        moment -= timedelta(days=7)
    return moment.astimezone()


def builds_at(c, at):
    """The builds' line at `at`, % of the week: 100 from the free moment, else the corner of the start's climb and the
    calendar less `under`."""
    if c.free and at >= c.free:
        return 100.0
    climb = c.per_sec * (at - c.at0).total_seconds()
    return softmax(climb, calendar(c.at0, c.reset, at) - c.under, c.corner)


def pause_at(cal, points, drop, start, corner):
    """The pause line where the calendar is at `cal` %: the corner of the climb at `start` times the calendar and the
    calendar plus `points`, less `drop` (the resume line's), never under 0."""
    return max(0.0, softmin(start * cal, cal + points, corner) - drop)


def first(test, lo, hi):
    """The first moment from `lo` to `hi` (numbers or times) where the rising `test` is true, to a hundredth of a second
    (a number's unit is a second too); None when it is not true at `hi`."""
    if not test(hi):
        return None
    timed = isinstance(lo, datetime)
    span = (hi - lo).total_seconds() if timed else hi - lo
    low, high = 0.0, span
    while high - low > 0.01:
        mid = (low + high) / 2
        if test(lo + timedelta(seconds=mid) if timed else lo + mid):
            high = mid
        else:
            low = mid
    return lo + timedelta(seconds=high) if timed else lo + high
