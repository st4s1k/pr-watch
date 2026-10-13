"""The week's % with tenths (the maintainer, 2026-10-13: "can the extrapolated pause line time be more accurate?").
Anthropic gives the week's % whole: a live 37 % is anywhere from 37.0 to 37.9, which alone moves the Day view's pause
time by about half an hour either way. So each live reading keeps when the whole % last went up ("rose" in
usage-live.json); what this Mac used since then, over the calibration's units per %, gives the tenths. Pure, no files.
"""
import math
from datetime import timedelta

NEAR = timedelta(minutes=10)   # two readings this close: the % went up about halfway between them
TOP = 0.9                      # held below the next whole %: a live 37 % stays 37.0 to 37.9


def risen(was, week, before, seen, rose):
    """When the whole % last went up, from the last reading (`was` %, read at `before`, with its own `rose`) to the new
    one (`week` %, read at `seen`): {"at": ISO, "to": the whole %}. Up: about halfway between the two when they are at
    most 10 min apart, else when it was first seen; the same whole %: the last one's `rose`; down (a new week, a
    refill, a dip): None."""
    was, now = math.floor(was), math.floor(week)
    if now == was:
        return rose
    if now < was:
        return None
    at = before + (seen - before) / 2 if timedelta(0) <= seen - before <= NEAR else seen
    return {"at": at.isoformat(), "to": now}


def finer(week, rose, units, per_pct):
    """The live `week` with tenths: the whole % plus `units` (what this Mac used since it went up to it, rose's "at")
    over `per_pct` (the calibration's units per % of the week), to one decimal, at most x.9. As it is when it is not
    whole, with no rise to this whole % seen, or no calibration."""
    whole = math.floor(week)
    if week != whole or not rose or rose.get("to") != whole or not per_pct:
        return week
    return round(min(week + units / per_pct, whole + TOP), 1)
