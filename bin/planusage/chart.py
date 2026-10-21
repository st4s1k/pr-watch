"""The Usage tab's chart, as numbers for the page to draw (ui/usagechart/): PR Watch's use of the week against its
week budget, in two views, the week and the day (from this Mac's midnight). Each view's x is 0 to 100 across it and y
is in % of the week used; its lines are the budget line, the go-on line (the resume row's, when on), the use so far,
and the zig-zag from now at PR Watch's usual pace (zigzag.py), with where the week runs out and where the budget line
catches up with the use if nothing more is used. The words under it are said here, in the page's words (writing-std)."""
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from planusage import limits, share, times, words, zigzag  # noqa: E402

WEEK = share.LENGTHS["week"]

FREE_HOURS = 12                                        # the week's last hours, where the shares hold nothing (hold.py)
LOOK = 0.5                                             # x between two points of a line, in % of the week's time


class Week:
    """The week the chart is of: its start and reset, the budget and the gap, and what one more pass costs."""

    def __init__(self, usage, found, now, one):
        self.reset, self.budget, self.resume = times.moment(found["week_reset"]), usage["week"], bool(usage.get("resume"))
        self.start, self.one = self.reset - WEEK, one
        self.gap = usage.get("gap") or limits.default_gap(self.budget)
        self.free = 100 - FREE_HOURS * zigzag.HOUR

    def x(self, at):
        return (at - self.start) / WEEK * 100

    def at(self, x):
        return self.start + WEEK * (x / 100)

    def line(self, x):
        """The budget line at x."""
        return limits.budget_at(self.budget, self.start, self.reset, self.at(x))

    def pause(self, x):
        """Where a pass is held: the budget line (the resume row on), else the line less one more pass."""
        return self.line(x) if self.resume else max(0.0, self.line(x) - self.one)

    def go_on(self, x):
        """Where a held pass goes on: the resume line; with the row off, as soon as the pause line is over the use."""
        return max(0.0, self.line(x) - self.gap) if self.resume else self.pause(x)

    def curve(self, call):
        steps = int(100 / LOOK)
        return [(i * LOOK, call(i * LOOK)) for i in range(steps + 1)]


def cut(points, low, high):
    """The part of the path `points` from x `low` to `high`, with the points where it crosses them."""
    found = []
    for a, b in zip(points, points[1:]):
        for edge in (low, high):
            if (a[0] < edge < b[0]):
                found.append((edge, a[1] + (b[1] - a[1]) * (edge - a[0]) / (b[0] - a[0])))
        found += [p for p in (a, b) if low <= p[0] <= high and p not in found]
    return sorted(set(found))


def hours(span):
    """"about 3 h", "under 1 h"."""
    return "under 1 h" if span < 1 else f"about {round(span)} h"


def percent_hour(rate):
    return f"{rate:.1f}".rstrip("0").rstrip(".") if rate < 10 else str(round(rate))


def turn_words(week, zig, now):
    """("passes run about 3 h, then wait about 8 h" or "", the day's sentence's parts: [pause time, wait, go-on time])
    from the zig-zag's first full turn."""
    turns = zig["turns"]
    stamp = lambda x: words.at(times.stamp(week.at(x)), now)  # noqa: E731
    pause = next(((kind, x) for kind, x in turns if kind == "pause"), None)
    back = next(((kind, x) for kind, x in turns if kind == "go on" and pause and x > pause[1]), None)
    again = next(((kind, x) for kind, x in turns if kind == "pause" and back and x > back[1]), None)
    wait = (back[1] - pause[1]) / zigzag.HOUR if back else None
    run = (again[1] - back[1]) / zigzag.HOUR if again else None
    cycle = f"passes run {hours(run)}, then wait {hours(wait)}" if run is not None and wait is not None else ""
    return cycle, [stamp(pause[1]) if pause else None, hours(wait) if wait is not None else None,
                   stamp(back[1]) if back else None]


def ticks_of_week(week):
    """The days as the row under the week names them: [{"x", "label"}], the week's start then each midnight of this Mac."""
    first = week.start.astimezone()
    found = [{"x": 0.0, "label": first.strftime("%a")}]
    for n in range(1, 8):
        midnight = first.replace(hour=0, minute=0, second=0, microsecond=0) + timedelta(days=n)
        if week.x(midnight) < 100:
            found.append({"x": round(week.x(midnight), 3), "label": midnight.strftime("%a")})
    return found


def ticks_of_day():
    """The hours as the row under the day names them, every 3 hours: [{"x", "label"}] across 0 to 100."""
    return [{"x": round(hour / 24 * 100, 3), "label": f"{hour:02d}"} for hour in range(0, 24, 3)]


def scaled(points, low, high):
    """`points` cut to x `low` to `high` and drawn 0 to 100 across it."""
    return [[round((x - low) / (high - low) * 100, 3), round(y, 3)] for x, y in cut(points, low, high)]


def mark_in(mark, low, high):
    return dict(mark, x=round((mark["x"] - low) / (high - low) * 100, 3)) if mark and low <= mark["x"] <= high else None


def view(name, week, series, zig, marks, texts, window, xticks):
    """One view: the lines cut to `window` (x from, to; 0, 100 for the week) and drawn 0 to 100 across it."""
    low, high = window
    lines = {"budget": scaled(week.curve(week.line), low, high), "used": scaled(series, low, high),
             "resume": scaled(week.curve(week.go_on), low, high) if week.resume else None,
             "zig": scaled(zig["path"], low, high) if zig else None}
    shown = [y for part in lines.values() if part for _, y in part]
    low_y = 0 if name == "Week" else min(shown)
    top = max(shown + [week.budget if name == "Week" else 0])
    step = next(n for n in (1, 2, 5, 10, 20, 50) if (top - low_y) / n <= 4)
    bottom = int(low_y // step * step)                 # the ticks are whole steps: 0, 5, 10
    ymax = bottom + step * (int((top - bottom) / step - 1e-9) + 1)
    here = series[-1]
    return {"name": name, "ymin": bottom, "ymax": ymax, "yticks": list(range(bottom, ymax + 1, step)), "xticks": xticks, **lines,
            "now": [round((here[0] - low) / (high - low) * 100, 3), round(here[1], 3)] if low <= here[0] <= high else None,
            "rings": [{"x": round((x - low) / (high - low) * 100, 3), "y": round(y, 3), "kind": kind}
                      for kind, x, y in marks["rings"] if low <= x <= high],
            "out": mark_in(marks["out"], low, high), "catch": mark_in(marks["catch"], low, high), "texts": texts}


def build(usage, found, points, now, use, one, minutes, running, held):
    """{"week": view, "day": view} for the Usage tab, or None without a week budget, a pace read or a point. usage:
    limits.settings(); found: the plan's reading; points: [(stamp, % of the week used)] (series.py); use: now;
    one: % of the week of one more pass; minutes: how long one takes, or None; running: what the running ones still cost;
    held: waiting now."""
    if usage.get("week") is None or not found.get("week_reset") or len(points) < 2 or times.moment(found["week_reset"]) <= now:
        return None                                    # a reset past (a failed read still counts the old week): no chart
    week = Week(usage, found, now, one)
    series = [(week.x(times.moment(stamp)), y) for stamp, y in points] + [(week.x(now), use)]
    here, rate = series[-1], zigzag.usual_pace(series)
    fits = use + running + one <= week.line(here[0])
    zig = zigzag.zigzag(here, rate, week.pause, week.go_on, week.budget, week.free,
                        held or (use + running > week.pause(here[0]) and here[0] < week.free), not week.resume) if rate else None
    caught = next((x for x, _ in week.curve(week.line) if x > here[0] and week.line(x) >= use), None) \
        if use > week.line(here[0]) else None
    out = zig["out"] if zig else None
    stamp = lambda x: words.at(times.stamp(week.at(x)), now)  # noqa: E731
    marks = {"out": {"x": out, "time": stamp(out)} if out else None,
             "catch": {"x": caught, "y": use, "time": stamp(caught)} if caught and (not out or caught <= out) else None,
             "rings": [(kind, x, week.pause(x) if kind == "pause" else week.go_on(x)) for kind, x in (zig["turns"] if zig else [])]}
    cycle, said = turn_words(week, zig, now) if zig else ("", [None] * 3)
    midnight = now.astimezone().replace(hour=0, minute=0, second=0, microsecond=0)
    window = (max(0.0, week.x(midnight)), min(100.0, week.x(midnight + timedelta(days=1))))
    out_text = [f"runs out · {stamp(out)} · at its usual pace, {percent_hour(rate)} % an hour" + (f": {cycle}" if cycle else "")] \
        if out else []
    catch_text = [f"catches up · {marks['catch']['time']} · if PR Watch uses nothing more"] if marks["catch"] else []
    day_text = [f"At its usual pace: passes pause about {said[0]}, wait {said[1]}, go on about {said[2]}." if all(said)
                else f"At its usual pace: passes keep to the budget line from about {said[0]}." if said[0] and not week.resume
                else "At its usual pace: no pause today."] if zig else []
    room = [] if week.resume else [f"next pass {'fits' if fits else 'does not fit'} · about {words.percent(one)} %"
                                   + (f" · {round(minutes)} min" if minutes else "")
                                   + f" · {'under' if fits else 'over'} the budget line"]
    return {"week": view("Week", week, series, zig, marks, out_text + catch_text, (0, 100), ticks_of_week(week)),
            "day": view("Day", week, series, zig, marks, day_text + room, window, ticks_of_day())}
