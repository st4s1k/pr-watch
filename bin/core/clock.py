"""The clock: the one place PR Watch reads the time, and says a time and a span as every page does.

PR_WATCH_NOW (an ISO stamp, or a file holding one) fixes it: the tests' clock. A running process sees the time move
when the test rewrites that file. A feature's tests use the fake beside it (core/fakes.py: Clock)."""
import os
from datetime import datetime, timezone

STAMP = "%Y-%m-%dT%H:%M:%SZ"
MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sept Oct Nov Dec".split()   # as the pages write them, in any language
WEEKDAYS = "Mon Tue Wed Thu Fri Sat Sun".split()


def now():
    return datetime.now(timezone.utc).strftime(STAMP)


def parse_stamp(text):
    return datetime.strptime(text, STAMP).replace(tzinfo=timezone.utc)


def clock():
    """Now, or the tests' clock PR_WATCH_NOW: an ISO stamp, or a file holding one (a running process then
    sees the time move when the test rewrites the file)."""
    fixed = os.environ.get("PR_WATCH_NOW")
    if fixed and os.path.isfile(fixed):
        with open(fixed) as source:
            fixed = source.read().strip()
    return parse_stamp(fixed) if fixed else datetime.now(timezone.utc)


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
