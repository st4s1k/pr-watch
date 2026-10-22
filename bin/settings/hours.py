"""The working hours as config.json keeps them: "working_hours" {on, from, to}, local time, 24 h; a config from
before keeps them as auto_review.hours, and Save moves them. Their switch ("on") saved, or, for hours saved before
the switch, on (always working when none are saved)."""
from __future__ import annotations

import re
import sys
from datetime import datetime
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import clock  # noqa: E402
from settings.defaults import DEFAULTS  # noqa: E402

HHMM = re.compile(r"^([01]?[0-9]|2[0-3]):([0-5][0-9])$")
HOURS_RULE = "a time of day, 24 h (HH:MM, e.g. 08:00)"


def hours_of(raw: Dict[str, Any]) -> Dict[str, Any]:
    """The working hours as saved: "working_hours", or from a config before it, "auto_review.hours" ({} for none)."""
    review = raw["auto_review"] if isinstance(raw.get("auto_review"), dict) else {}
    for hours in (raw.get("working_hours"), review.get("hours")):
        if isinstance(hours, dict) and hours:
            return hours
    return {}


def hours_on(raw: Dict[str, Any]) -> bool:
    """Whether the working hours are on: their "on" as saved; without one, on when hours are saved (a config from
    before the switch keeps working as it did), else off (a new install: always working)."""
    hours = hours_of(raw)
    return hours["on"] if isinstance(hours.get("on"), bool) else any(str(hours.get(end) or "").strip()
                                                                     for end in ("from", "to"))


def hours_moved(raw: Any) -> Any:
    """A raw config with the working hours of a config from before (auto_review.hours) under "working_hours", and
    their switch ("on") as it is in force, as Settings shows them and Save writes them."""
    if not isinstance(raw, dict) or not hours_of(raw):
        return raw
    review = raw.get("auto_review")
    moved = dict(raw)
    if isinstance(review, dict) and "hours" in review:
        moved["auto_review"] = {key: value for key, value in review.items() if key != "hours"}
    moved["working_hours"] = dict(hours_of(raw), on=hours_on(raw))
    return moved


def hhmm(text: Any) -> Optional[str]:
    """A 24-hour time of day ("8:05" or "08:05") as "08:05"; None when it is not one."""
    found = HHMM.match(text.strip()) if isinstance(text, str) else None
    return f"{int(found.group(1)):02d}:{found.group(2)}" if found else None


def working_hours(config: Dict[str, Any], now: Optional[datetime] = None) -> Dict[str, Any]:
    """The working hours at `now` (local time; default: the clock in the local time zone):
    {"on", "from", "to", "window" ("08:00–19:00", "all day" when both ends are the same, "always" when off),
    "active", "text" ("active now", "waits until 08:00", "waits until tomorrow 08:00", "all day", "always")}. A
    window may run across midnight (22:00–06:00). Off: always active; from and to are kept for when they go on."""
    start, end = (hhmm(hours_of(config).get(end)) or DEFAULTS["working_hours"][end] for end in ("from", "to"))
    if not hours_on(config):
        return {"on": False, "from": start, "to": end, "window": "always", "active": True, "text": "always"}
    at = (now or clock().astimezone()).strftime("%H:%M")
    if start == end:
        active = True
    elif start < end:
        active = start <= at < end
    else:
        active = at >= start or at < end
    text = ("all day" if start == end else "active now" if active
            else "waits until " + ("tomorrow " if at >= start else "") + start)    # the next start is tomorrow
    return {"on": True, "from": start, "to": end, "window": "all day" if start == end else f"{start}–{end}",
            "active": active, "text": text}
