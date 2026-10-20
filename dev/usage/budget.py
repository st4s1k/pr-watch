"""The builds' lines and the gate's modes (the maintainer, 2026-10-14: "will builds still happen the whole week alongside with
my own use?", then "A" to mockups/usage-builds-budget, with a 40 % budget; 2026-10-15: "maybe a dropdown with usage
modes ... put them together somehow beautifully", then "yes" to mockups/usage-onemode; 2026-10-19: "controlling the rate
of change for the usage build line would be nice", then "yes, speed limit, fold it in"). Before the budget the gate
capped only the week's total, so the runners spent about 30 % of the week in their first 16 h and then stopped.

gate.json's "mode" is one of whole (builds never wait), workdays (keep "keep_day" % of the week for each work day left),
share (keep "keep" %), calendar (the pause line: usage.py), budget, rate and auto (the maintainer's average work day,
learned over 4 weeks by workday.py, in place of "keep_day"; the builds' rate is what is left over the time to the reset).
Every number stays when the mode changes:
points, gap, resume, keep, keep_day, budget (40 by default) and rate (5 by default). A gate.json with no valid "mode"
(one the board wrote before it) maps once: "budget" a number: budget; "on" not false: calendar; "keep" a number and
"keep_on" not false: share; else whole. The file is not rewritten: the board's first write adds "mode".

The builds' own line is one line from a start point at a slope (line_from). Budget: 0 where the pace line starts (the
week's start, or a refill) to the budget at the reset. Rate: each day it starts at the builds' own use at the day's start
(the reset's hour) and climbs at the rate a day; a quiet day is not carried over. Auto: curve.py's curve, free from Fri
17:00. Auto (daily): the same as the rate, its rate what is left of
the week at the day's start, less the learned day × the work days left, spread evenly to the reset. A build waits while
the builds' own use (builds.py: the runners' sessions) plus what the builds running still spend and its own cost is over
the line now, or while the week's total plus those would pass 100 % (auto-daily: 100 % less what is kept); never in the
week's last 12 h (auto and auto-daily wait then too). The maintainer's own sessions and PR Watch's are never held. Pure: usage.py reads the
files and says the words.
"""
from collections import namedtuple
import importlib.util
import os
import sys
from datetime import timedelta

try:
    import curve
except ImportError:                                      # a test loads this file by its path: curve.py is beside it
    _spec = importlib.util.spec_from_file_location("curve", os.path.join(os.path.dirname(os.path.abspath(__file__)), "curve.py"))
    curve = importlib.util.module_from_spec(_spec)
    sys.modules["curve"] = curve
    _spec.loader.exec_module(curve)
Curve = curve.Curve

MODES = ("whole", "workdays", "share", "calendar", "budget", "rate", "auto", "auto-daily")
DEFAULTS = {"keep_day": 8, "keep": 20, "budget": 40, "rate": 5,   # each choice's number before gate.json has one
            "start": 5, "under": 5, "pause_start": 2, "corner": 1, "free_day": 5, "free_hour": 17}
TOPS = {"corner": 10, "free_day": 7, "free_hour": 23}             # the most each curve number may be (100 if not here)
DAY = 86400                                              # seconds
WORK_DAYS = 5                                            # Mon-Fri: weekday() under it

# A line: its start (at0) and use there (y0, % of the week), its slope (per_sec, % a second), and where it ends (None:
# at the reset)
Line = namedtuple("Line", "at0 y0 per_sec end")


def is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def mode_of(rule):
    """gate.json's mode: a valid "mode" wins; else the old file's words map to one (see the top)."""
    if rule.get("mode") in MODES:
        return rule["mode"]
    if is_number(rule.get("budget")):
        return "budget"
    if rule.get("on") is not False:
        return "calendar"
    return "share" if is_number(rule.get("keep")) and rule.get("keep_on") is not False else "whole"


def number(rule, key, top=None):
    """gate.json's `key`, 0 to `top` (TOPS, else 100); its default (DEFAULTS) when it has none or it is not a number."""
    value = rule.get(key)
    top = TOPS.get(key, 100) if top is None else top
    low = 1 if key == "free_day" else 0
    return float(max(low, min(top, value))) if is_number(value) else float(DEFAULTS[key])


def day_start(now, reset):
    """The latest moment up to `now` at the reset's hour and minute, this Mac's time: where a rate's day starts."""
    local, at = now.astimezone().replace(tzinfo=None), reset.astimezone()
    start = local.replace(hour=at.hour, minute=at.minute, second=0, microsecond=0)
    return (start - timedelta(days=1) if start > local else start).astimezone()    # naive: this Mac's time, DST aware


def workdays_left(now, reset):
    """The work days (Mon-Fri) from today on whose date is before the reset's date, this Mac's time: Thu with a Monday
    reset gives Thu and Fri; the reset's own Monday never counts."""
    day, last, count = now.astimezone().date(), reset.astimezone().date(), 0
    while day < last:
        count += day.weekday() < WORK_DAYS
        day += timedelta(days=1)
    return count


def kept(rule, now, reset, day=None):
    """The share of the week kept for the maintainer's own work, %: workdays "keep_day" (8) a work day left, at most 100;
    auto-daily the learned work day `day` (workday.py; "keep_day" before there is one) the same way; share "keep" (20);
    auto's curve keeps none: it is the line that holds the builds back."""
    mode = mode_of(rule)
    if mode == "auto":
        return 0.0
    if mode == "auto-daily":
        return min(100.0, (day if day is not None else DEFAULTS["keep_day"]) * workdays_left(now, reset))
    if mode == "workdays":
        return min(100.0, number(rule, "keep_day") * workdays_left(now, reset))
    return number(rule, "keep")


def line_from(at0, y0, per_sec, at):
    """A line from the start point (`at0`, `y0`) at a slope, at `at`, in % of the week."""
    return y0 + per_sec * (at - at0).total_seconds()


def budget_line(budget, start, reset):
    """The budget's line: 0 at `start`, `budget` at `reset`."""
    return Line(start, 0.0, budget / (reset - start).total_seconds(), None)


def own_at(walk, at):
    """The builds' own use at `at`, from their course (`walk`: [(moment, % used)]): its last point up to then, 0 before."""
    y = 0.0
    for moment, used in walk:
        if moment > at:
            break
        y = used
    return y


def rate_line(rate, walk, at, reset):
    """The rate's line for the day that holds `at`: from the builds' own use at the day's start, `rate` % a day, ending
    where the next day starts."""
    day = day_start(at, reset)
    return Line(day, own_at(walk, day), rate / DAY, day_start(day + timedelta(hours=36), reset))   # the next day: 23 to 25 h on


def auto_line(day, walk, week_walk, at, reset):
    """Auto's line for the day that holds `at`: from the builds' own use at the day's start (`walk`), up by what the week
    has left then (`week_walk`: the week's course) less the share kept for the maintainer (`day` × the work days left),
    spread evenly over the time to the reset; the day's end as the rate's."""
    day0 = day_start(at, reset)
    room = max(0.0, 100 - own_at(week_walk, day0) - kept({"mode": "auto-daily"}, day0, reset, day))
    left = (reset - day0).total_seconds()                # not over after the reset (a reading kept a few minutes past it)
    return Line(day0, own_at(walk, day0), room / left if left > 0 else 0.0, day_start(day0 + timedelta(hours=36), reset))


def line_maker(mode, rule, walk, start, reset, week_walk=None, day=None):
    """A function from a moment to the builds' line there: the budget's one line, auto's curve, or the rate's or
    auto-daily's line of that moment's day (auto-daily: `week_walk` the week's course, `day` the learned work day)."""
    if mode == "rate":
        rate = number(rule, "rate")
        return lambda at: rate_line(rate, walk, at, reset)
    if mode == "auto":
        free = curve.free_from(int(number(rule, "free_day")), int(number(rule, "free_hour")), reset)
        fixed = Curve(start, reset, number(rule, "start") / DAY, number(rule, "under"), number(rule, "corner"), free, None)
        return lambda _at: fixed
    if mode == "auto-daily":
        return lambda at: auto_line(day, walk, week_walk or [], at, reset)
    fixed = budget_line(number(rule, "budget"), start, reset)
    return lambda _at: fixed


def pause_at(cal, points, drop, rule):
    """The pause line where the calendar is at `cal` %, less `drop` (the resume line's): curve.py's, from 0."""
    return curve.pause_at(cal, points, drop, number(rule, "pause_start"), number(rule, "corner"))


def line_at(line, at):
    """A Line or the curve at `at`, in % of the week."""
    if isinstance(line, Curve):
        return curve.builds_at(line, at)
    return line_from(line.at0, line.y0, line.per_sec, at)


def reaches(line, used):
    """When the line reaches `used` %: None when it never does (a slope of 0, or past the line's end); a use under its
    start gives its start. The curve: its first moment there, up to where the builds are free."""
    if isinstance(line, Curve):
        free = line.free if line.free and line.free > line.at0 else line.reset
        return curve.first(lambda at: curve.builds_at(line, at) >= used, line.at0, free)
    if line.per_sec <= 0:
        return None
    at = line.at0 + timedelta(seconds=max(0.0, used - line.y0) / line.per_sec)
    return None if line.end and at > line.end else at


def gate(own, used, line, now, opens, need=0.0, top=100):
    """What the gate does now with the builds' own `line`. `own`: the builds' own use, `used`: the week's total, `need`:
    what the builds running still spend and this one's cost, all in % of the week; `top`: where the week may go (100,
    auto: less what is kept).
    {"line": the line now, "over": the builds over it, "full": the week would pass 100 %, "waits", "free": the week's
    last 12 h, "back": when the line reaches own + need (None when the week would be full, or not before `opens`; a
    rate's, when the next day's line has climbed `need` from the builds' use), "opens"}"""
    now_line = line_at(line, now)
    free = now >= opens
    over, full = own + need > now_line, used + need > top
    back = None
    if over and not full:
        back = reaches(line, own + need)
        if back is None and isinstance(line, Line) and line.end and line.per_sec > 0:        # a rate's day ends: the next line starts at their use,
            back = line.end + timedelta(seconds=need / line.per_sec)   # so the build's cost has to climb first
    return {"line": now_line, "over": over, "full": full, "waits": (over or full) and not free, "free": free,
            "back": back if back and back < opens else None, "opens": opens}


def waited(walk, line_for, opens):
    """When the builds' wait now began, walking their course (`walk`: [(moment, % used)], usage.py's course()) as the
    pause line's waited() walks the week's: a wait runs while they are over their line there (`line_for`: a moment's
    Line), none in the week's last 12 h; None when they are under it now."""
    since = None
    for at, y in walk:
        if at < opens and y > line_at(line_for(at), at):
            since = since or at
        else:
            since = None
    return since
