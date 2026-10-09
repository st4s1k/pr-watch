"""The clock: the one place PR Watch reads the time, and says a time and a span as every page does.

PR_WATCH_NOW (an ISO stamp, or a file holding one) fixes it: the tests' clock. A running process sees the time move
when the test rewrites that file. A feature's tests use the fake beside it (core/fakes.py: Clock). awake() is the
Mac's other clock, the one that stands still while it sleeps (PR_WATCH_AWAKE: the tests')."""
import os
import time
from datetime import datetime, timezone

STAMP = "%Y-%m-%dT%H:%M:%SZ"
MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sept Oct Nov Dec".split()   # as the pages write them, in any language
WEEKDAYS = "Mon Tue Wed Thu Fri Sat Sun".split()


def now():
    return datetime.now(timezone.utc).strftime(STAMP)


def fixed(name):
    """The tests' value of the variable `name`: its text, or the text of the file it names; None when unset."""
    value = os.environ.get(name)
    if value and os.path.isfile(value):
        with open(value) as source:
            value = source.read().strip()
    return value or None


def parse_stamp(text):
    return datetime.strptime(text, STAMP).replace(tzinfo=timezone.utc)


def since(stamp, now):
    """Seconds from `stamp` to `now` (a datetime), or None for no stamp or one that does not read."""
    try:
        return (now - parse_stamp(stamp)).total_seconds()
    except (TypeError, ValueError):
        return None


def failing_since(before, now):
    """When a read's failures began, for one that failed `now`: the last record's failedAt while it held an error
    already, else now."""
    before = before or {}
    return (before.get("failedAt") if before.get("error") else None) or now


def clock():
    """Now, or the tests' clock PR_WATCH_NOW: an ISO stamp, or a file holding one (a running process then
    sees the time move when the test rewrites the file)."""
    stamp = fixed("PR_WATCH_NOW")
    return parse_stamp(stamp) if stamp else datetime.now(timezone.utc)


def awake():
    """Seconds the Mac was awake since it started: CLOCK_UPTIME_RAW, which stands still while it sleeps. The tests'
    PR_WATCH_AWAKE (seconds, or a file holding them); with only their clock PR_WATCH_NOW, that clock's seconds: their
    Mac never sleeps unless a test says so."""
    seconds = fixed("PR_WATCH_AWAKE")
    if seconds:
        return float(seconds)
    if fixed("PR_WATCH_NOW"):
        return clock().timestamp()
    return time.clock_gettime(getattr(time, "CLOCK_UPTIME_RAW", time.CLOCK_MONOTONIC))


def slept():
    """The wall clock's seconds less awake(): it grows only while the Mac sleeps (or when its clock is set)."""
    return clock().timestamp() - awake()


def when(stamp, now=None):
    """A time as every page says it, in local time: "14:41" today, "yesterday 14:41" ("tomorrow 08:00"), "Sat 14:41"
    within a week, then "26 Sept 14:41" (with the year when it is another). The dashboard's when() is the same rule."""
    moment, today = parse_stamp(stamp).astimezone(), (now or clock()).astimezone()
    days, at = (today.date() - moment.date()).days, moment.strftime("%H:%M")
    if not days:
        return at
    if abs(days) == 1:
        return ("yesterday " if days > 0 else "tomorrow ") + at
    if abs(days) < 7:
        return f"{WEEKDAYS[moment.weekday()]} {at}"
    year = f" {moment.year}" if moment.year != today.year else ""
    return f"{moment.day} {MONTHS[moment.month - 1]}{year} {at}"


def day(moment, now=None):
    """A day as the pages say it, in local time: "Tue 14 Oct", with the year when it is another ("Tue 14 Oct 2027").
    moment: a datetime with its zone."""
    moment, today = moment.astimezone(), (now or clock()).astimezone()
    year = f" {moment.year}" if moment.year != today.year else ""
    return f"{WEEKDAYS[moment.weekday()]} {moment.day} {MONTHS[moment.month - 1]}{year}"


def span(seconds):
    """A span as every page says it: "42 s", "25 min", "3 h", "2 d", then whole weeks ("18 w"), never months (they
    vary). Rounded as the dashboard's span(), never "60 min", "24 h" or "7 d": those are "1 h", "1 d", "1 w"."""
    seconds = max(0, int(seconds))
    if seconds < 60:
        return f"{seconds} s"
    for size, unit, top in ((60, "min", 60), (3600, "h", 24), (86400, "d", 7)):
        count = int(seconds / size + 0.5)
        if count < top:
            return f"{count} {unit}"
    return f"{int(seconds / 604800 + 0.5)} w"
