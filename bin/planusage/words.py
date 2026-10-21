"""What the Usage tab says, in plain words (writing-std): the head lines, PR Watch's share, a row per kind."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from planusage import times  # noqa: E402

TURN_ON = "Turn on the read to see your plan and this in %."
SPEND = "Spend less: Sonnet costs about 0.6 of Opus"


def percent(value):
    """A % as the tab says it: whole from 1 up, one decimal below, "under 0.1" for a trace, "0" for none."""
    if value >= 1:
        return str(int(value + 0.5))
    if value <= 0:
        return "0"
    return f"{value:.1f}".rstrip("0").rstrip(".") if value >= 0.05 else "under 0.1"


def passes(count):
    return "1 pass" if count == 1 else f"{count} passes"


def units(count):
    """Units as a short number: "980", "5 K", "2.1 M"."""
    if count < 1000:
        return f"{round(count)} units"
    if count < 1000000:
        return f"{round(count / 1000)} K units"
    return f"{count / 1000000:.1f} M units"


def at(stamp, now):
    """A time in local time: "01:20" today, "Mon 07:59" another day."""
    moment, today = times.moment(stamp).astimezone(), now.astimezone()
    return moment.strftime("%H:%M") if moment.date() == today.date() else moment.strftime("%a %H:%M")


def head(reading, now):
    """"Your whole week: 37 % used · resets Mon 07:59 · 5 h window 52 % · read 01:20"; a reading made of the last one
    says so."""
    came = f"estimated from the read at {at(reading['at'], now)}" if reading["estimated"] else \
        f"read {at(reading['at'], now)}"
    return (f"Your whole week: {percent(reading['week'])} % used · resets {at(reading['week_reset'], now)} · "
            f"5 h window {percent(reading['window'])} % · {came}")


def share_line(week, window):
    """"PR Watch: about 6 % of your week on this Mac, 2 % of the window"; the parts it can tell (None: unknown yet)."""
    parts = [text for text in (week is not None and f"about {percent(week)} % of your week on this Mac",
                               window is not None and f"{percent(window)} % of the window") if text]
    return "PR Watch: " + ", ".join(parts) if parts else None


def kind_row(kind, per_point=None):
    """{"label": "Full review of others' PRs", "facts": "14 passes · Opus", "share": "4 %"}; no share until a reading
    taught the units a %."""
    facts = " · ".join(part for part in (passes(kind["passes"]), " / ".join(kind["models"])) if part)
    return {"label": kind["label"], "facts": facts, "share": f"{percent(kind['units'] / per_point)} %" if per_point else ""}


def off_lines(rows):
    """Read off: what PR Watch used in the last 7 days, and how to see it in %."""
    if not rows:
        return ["PR Watch ran no pass this week on this Mac.", TURN_ON]
    return [f"PR Watch this week on this Mac: {passes(sum(row['passes'] for row in rows))} · "
            f"{units(sum(row['units'] for row in rows))}", TURN_ON]


def failed(failure, now):
    """"Can't read your plan since 14:20: HTTP 401"."""
    return f"Can't read your plan since {at(failure['since'], now)}: {failure['why']}"


def waits_told(held, now):
    """The notification when a limit holds PR Watch: "PR Watch waits for its week budget until about Tue 23:30"."""
    return f"PR Watch waits for its {held['limit']} until about {at(held['until'], now)}"


def waits(held, now):
    """The tab's line while a limit holds PR Watch: "Waits: week budget · goes on about Tue 23:30"."""
    return f"Waits: {held['limit']} · goes on about {at(held['until'], now)}"


def limits_head(parts):
    """PR Watch's use against its limits, from (text, ...) parts: "PR Watch: week 6 % of its 20 % · ahead (by now 4 %)
    · window 8 % of its 30 %"; "" for none."""
    return "PR Watch: " + " · ".join(parts) if parts else ""


def week_part(use, budget, line):
    """"week 6 % of its 20 % · ahead (by now 4 %)": PR Watch's use of the week, its budget, and whether the use is
    above the budget line or under it; `line` is the line's % now."""
    return (f"week {percent(use)} % of its {percent(budget)} % · {'ahead' if use > line else 'under'} "
            f"(by now {percent(line)} %)")


def window_part(use, cap):
    """"window 8 % of its 30 %"."""
    return f"window {percent(use)} % of its {percent(cap)} %"
