"""Which limit holds a pass of PR Watch's own, and until when (the host's pass.start point). The limits are Settings'
"usage" block: PR Watch's share of the week (`week`, a budget spread over the week as limits.budget_at() draws it) and
of the 5-hour window (`window`, a plain cap), and the two stops (`stop_week`, `stop_window`) at which your whole plan,
every session of yours too, is too full for PR Watch to start more. The first that holds wins, in this order: week
stop, 5 h stop, week budget (not in the week's last 12 hours), 5 h window.

A pass starts when its use so far, what the passes that run are still expected to cost, and one average pass of its
kind (the last 7 days') stay under the limit. With the resume row on, the week budget works the other way: the passes
stop at the line and go on once PR Watch's use is under the line less the gap; no pass cost is counted.
Needs the read on, a reading, and the units a % costs learned (share.py); until then nothing is held.

What it keeps in <state_dir>/usage/: waits.json (the answer per kind, for the tab's head), held.json (the resume
row's hold), told.json (the day the person was told)."""
import os
import sys
from collections import namedtuple
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from planusage import limits, reading, share, times, words  # noqa: E402

LAST_HOURS = 12                                        # the week's end, where the shares stop holding (the stops hold)
WAITS, HELD, TOLD = (os.path.join("usage", name) for name in ("waits.json", "held.json", "told.json"))
DEFAULT_ON = {"week": 20, "window": None, "stop_week": 90, "stop_window": 90}   # the first read's limits

STOPS = {"week": "week stop", "window": "5 h stop"}    # a stop's name on the card

# One period of the plan, in % of it: the plan's own use, PR Watch's, what the running passes still cost, one more
# pass; its reset (a stamp, None for an idle window) and start.
Period = namedtuple("Period", "plan use running one reset start")


def average(rows, kind):
    """Units of one average pass of `kind` in the last 7 days (share.by_kind rows); a kind with no pass takes the
    average of every kind, and 0 when no pass ran."""
    own = next((row for row in rows if row["kind"] == share.kind_key(kind)), None)
    chosen = [own] if own else rows
    passes = sum(row["passes"] for row in chosen)
    return sum(row["units"] for row in chosen) / passes if passes else 0.0


def average_all(rows):
    """Units of one average pass of any kind in the last 7 days (share.by_kind rows); 0 when none ran."""
    passes = sum(row["passes"] for row in rows)
    return sum(row["units"] for row in rows) / passes if passes else 0.0


def owed_units(config, rows):
    """What the passes that run now are still expected to cost, in units: each one's kind's average less its units so
    far, never under 0."""
    return sum(max(0.0, average(rows, record.get("kind")) - share.units_of(path, record["startedAt"]))
               for record, path in share.open_passes(config))


def periods(host, config, state_dir, now, kind):
    """{"week": Period, "window": Period} for the periods whose units a % costs are learned; None while the read is
    off or has no reading."""
    passes = share.logged(config)
    found = reading.current(host, state_dir, now, passes)
    if found is None or "failed" in found:
        return None
    rows = share.by_kind(passes, times.stamp(now - share.LENGTHS["week"]))
    owed, one = owed_units(config, rows), average(rows, kind)
    learned, found_periods = share.learned(state_dir), {}
    for name in share.LENGTHS:
        per_point, start = learned[name], share.period_start(found, name)
        if per_point:
            use = share.total(passes, times.stamp(start)) if start else 0.0
            found_periods[name] = Period(found[name], use / per_point, owed / per_point, one / per_point,
                                         found[f"{name}_reset"], start)
    return found_periods


def stop_hold(usage, name, period):
    """The stop of `name` when the plan's use, the running passes and one more pass reach it."""
    stop = usage.get(f"stop_{name}")
    return stop is not None and period.reset and period.plan + period.running + period.one >= stop and \
        {"limit": STOPS[name], "until": period.reset}


def last_hours(week, now):
    """True in the week's last 12 hours, where the shares stop holding (`week`: its Period, None without one)."""
    return bool(week) and times.moment(week.reset) - now <= timedelta(hours=LAST_HOURS)


def budget_hold(usage, period, state_dir, now):
    """The week budget's hold, as the resume row picks."""
    budget, kept = usage.get("week"), files.read_json(os.path.join(state_dir, HELD))
    reset, start = times.moment(period.reset), period.start
    if budget is None or last_hours(period, now):
        files.write_json(os.path.join(state_dir, HELD), {})
        return None
    line = limits.budget_at(budget, start, reset, now)
    if not usage.get("resume"):
        files.write_json(os.path.join(state_dir, HELD), {})
        if limits.fits(period.use, period.running, period.one, line):
            return None
        need = period.use + period.running + period.one
    else:
        gap = usage.get("gap") or limits.default_gap(budget)
        stopped = period.use >= line or (kept.get("week") and period.use >= line - gap)
        files.write_json(os.path.join(state_dir, HELD), {"week": True} if stopped else {})
        if not stopped:
            return None
        need = period.use + gap
    until = min(limits.until_line(budget, start, reset, need), reset - timedelta(hours=LAST_HOURS))   # then it is free
    return {"limit": "week budget", "until": times.stamp(until)}


def decide(host, config, state_dir, kind, now):
    """The limit that holds a pass of `kind` now, {"limit", "until"}, or None."""
    usage = limits.settings(config.get("usage") or {})
    if not reading.on(config) or not (found := periods(host, config, state_dir, now, kind)):
        return None
    week, window = found.get("week"), found.get("window")
    return (week and stop_hold(usage, "week", week)) or (window and stop_hold(usage, "window", window)) \
        or (week and budget_hold(usage, week, state_dir, now)) \
        or (window and window.reset and usage.get("window") is not None and not last_hours(week, now)
            and not limits.fits(window.use, window.running, window.one, usage["window"])
            and {"limit": "5 h window", "until": window.reset}) or None


def check(host, config, kind, now):
    """The pass.start hook: {"limit", "until"} (a stamp) when a limit holds a pass of `kind`, else None. Keeps the
    answer for the tab, and tells the person once a day."""
    state_dir = config["state_dir"]
    answer = decide(host, config, state_dir, kind, now)
    if answer:
        answer = dict(answer, until=times.stamp(times.moment(answer["until"])))
    waits = files.read_json(os.path.join(state_dir, WAITS))
    if answer:
        waits[kind] = answer
    else:
        waits.pop(kind, None)
    files.write_json(os.path.join(state_dir, WAITS), waits)
    if answer:
        tell(host, config, state_dir, answer, now)
    return answer


def tell(host, config, state_dir, answer, now):
    """One notification a day: PR Watch waits, for which limit and until about when."""
    day = now.astimezone().strftime("%Y-%m-%d")
    if files.read_json(os.path.join(state_dir, TOLD)).get("day") != day:
        files.write_json(os.path.join(state_dir, TOLD), {"day": day})
        host.notify(config, words.waits_told(answer, now), state_dir=state_dir)


def on_read_turned_on(host, config, changed):
    """save.done: the read went off → on with no limit set (and none changed in the same save): week 20 %, no 5 h cap,
    both stops 90 %."""
    from settings import api as settings
    if not any(key == "usage.read" and after is True and before is not True for key, before, after in changed) \
            or any(key.startswith("usage.") and key != "usage.read" for key, _, _ in changed):   # the save set limits itself
        return
    raw = settings.read_raw()
    usage = raw.setdefault("usage", {})
    if any(limits.settings(usage)[key] is not None for key in DEFAULT_ON):
        return
    usage.update(DEFAULT_ON)
    settings.save_config(host, raw, by="dashboard: Usage read turned on")
