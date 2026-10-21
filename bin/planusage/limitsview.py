"""What the Usage tab shows of the limits (planusage/routes.py): the limits as set, PR Watch's use against them in one
line, and what holds it now."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from planusage import chart, hold, limits, series, share, times, words  # noqa: E402

KEYS = ("week", "window", "stop_week", "stop_window", "resume", "gap")
SHARES = (5, 10, 20, 30, 50)                           # what PR Watch may use of the week or the window, in %
STOPS = (70, 80, 90)                                   # where it stops, in % of your plan


def line_now(usage, found, now):
    """The week budget line now, in % of the week; None while no budget is set."""
    budget = usage.get("week")
    if budget is None:
        return None
    return limits.budget_at(budget, share.period_start(found, "week"), times.moment(found["week_reset"]), now)


def of(usage, line=None):
    """The limits as the tab draws them: the settings as set, "gap" what the resume row shows (the one set, else the
    default of the budget), "gaps" the default gap of each budget the dropdown offers, and "resumeAt" the resume line
    now (the budget line `line` less the gap), None without a line."""
    given = {key: usage.get(key) for key in KEYS}
    given["gap"] = usage.get("gap") or (limits.default_gap(given["week"]) if given["week"] else None)
    resume = None if line is None or given["gap"] is None else round(max(0.0, line - given["gap"]), 1)
    return dict(given, resumeAt=resume, gaps={str(budget): limits.default_gap(budget) for budget in SHARES})


def head(usage, found, passes, per_point, now):
    """PR Watch's use against its limits ("PR Watch: week 6 % of its 20 % · ahead (by now 4 %) · window 8 % of its
    30 %"), "" while none is set or the units a % costs are not learned."""
    parts, week, window = [], usage.get("week"), usage.get("window")
    if week is not None and per_point["week"]:
        start, reset = share.period_start(found, "week"), times.moment(found["week_reset"])
        use = share.total(passes, times.stamp(start)) / per_point["week"]
        parts.append(words.week_part(use, week, limits.budget_at(week, start, reset, now)))
    if window is not None and per_point["window"]:
        start = share.period_start(found, "window")
        parts.append(words.window_part(share.total(passes, times.stamp(start)) / per_point["window"] if start else 0,
                                       window))
    return words.limits_head(parts)


def waits(state_dir, now):
    """"Waits: week budget · goes on about Tue 23:30" while a limit holds a pass (the soonest to go on), else ""."""
    held = [one for one in files.read_json(os.path.join(state_dir, hold.WAITS)).values()
            if times.moment(one["until"]) > now]
    return words.waits(min(held, key=lambda one: one["until"]), now) if held else ""


def drawn(config, usage, found, passes, per_point, use, now):
    """The chart's numbers (chart.build()): the week and the day, None while there is no week budget, no reading of the
    week's use or no pace yet."""
    if usage.get("week") is None or not per_point["week"] or use is None:
        return None
    last7 = times.stamp(now - share.LENGTHS["week"])
    rows = share.by_kind(passes, last7)
    state_dir = config["state_dir"]
    return chart.build(usage, found, series.read(state_dir), now, use, hold.average_all(rows) / per_point["week"],
                       share.average_minutes(passes, last7), hold.owed_units(config, rows) / per_point["week"],
                       bool(files.read_json(os.path.join(state_dir, hold.HELD)).get("week")))
