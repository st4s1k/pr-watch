"""Claude Code's own answer that the Claude plan's limit is reached, read for bin/planlimit.py: met() finds it, the
last thing a pass's session said, and reset_at() reads when the plan's window resets.

Its log has it as an answer of Claude Code's own (isApiErrorMessage, error "rate_limit"): "You've hit your session
limit · resets 9pm (Europe/Chisinau)", "You've hit your weekly limit · resets Oct 12 at 8am (Europe/Chisinau)",
"You've reached your Fable limit. Run /usage-credits …", an older "Claude AI usage limit reached|1760000000". Its
screen shows the same line under "⎿"; it is read only for a session with no log yet."""
import json
import os
import re
import sys
from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from health import api as health  # noqa: E402
import netpasses  # noqa: E402

TAIL = 64 * 1024                                       # the end of a session's log: its last answer is there
LAST_LINES = 15                                        # the end of its screen, the prompt box and its footer too
NO_TIME = timedelta(hours=1)                           # an answer that names no reset: tried again 1 h after it
LONGEST = timedelta(days=8)                            # a week's limit at most: a later time is misread
SAYS = re.compile(r"\b(?:hit|reached) your\b.*\blimit\b|\blimit reached\b", re.I)
STARTS = re.compile(r"you've (?:hit|reached) your\b|[\w-]+(?: [\w-]+)? limit reached\b", re.I)   # a screen line
RESETS = re.compile(r"\bresets?\s+(?:at\s+)?(?:(?P<month>[a-z]{3})[a-z]*\.?\s+(?P<day>\d{1,2}),?\s+(?:at\s+)?)?"
                    r"(?P<hour>\d{1,2})(?::(?P<minute>\d\d))?\s*(?P<half>am|pm)\b(?:\s*\((?P<zone>[^)]+)\))?", re.I)
EPOCH = re.compile(r"\|(\d{10})\b")                    # "Claude AI usage limit reached|1760000000"
MONTHS = "jan feb mar apr may jun jul aug sep oct nov dec".split()


def met(record, name):
    """(Claude Code's answer, when its log wrote it or None) when the plan's limit is the last thing the session of
    pass `name` said, else None: read from its log, or from the end of its screen when it has none."""
    path = health.transcript(record.get("session") or "")
    if path:
        return from_log(path)
    said = from_screen(netpasses.screen(name))
    return (said, None) if said else None


def from_log(path):
    """(the limit answer, when it was written) when it is the session's last message (an assistant's or a user's; a
    tool's answer counts as a user's), else None. Claude's own words that name a limit are no answer of Claude
    Code's: those have no isApiErrorMessage."""
    try:
        with open(path, "rb") as log:
            log.seek(max(0, os.path.getsize(path) - TAIL))
            lines = log.read().decode("utf-8", "replace").splitlines()
    except OSError:
        return None
    for line in reversed(lines):
        try:
            entry = json.loads(line)
        except ValueError:                                # the first line, cut by the seek
            continue
        if not isinstance(entry, dict) or entry.get("type") not in ("assistant", "user"):
            continue
        text = words_of((entry.get("message") or {}).get("content"))
        limit = entry.get("isApiErrorMessage") and (entry.get("error") == "rate_limit" or SAYS.search(text))
        return (text, written(entry)) if limit else None
    return None


def words_of(content):
    if isinstance(content, list):
        return " ".join(str(part.get("text") or "") for part in content if isinstance(part, dict)).strip()
    return str(content or "").strip()


def written(entry):
    """When the log wrote this entry (its "timestamp", UTC), or None."""
    try:
        return datetime.fromisoformat(str(entry["timestamp"]).replace("Z", "+00:00")).astimezone(timezone.utc)
    except (KeyError, ValueError):
        return None


def from_screen(screen):
    """The limit line near the end of the session's screen, Claude Code's own: under "⎿", starting with it ("⎿  You've
    hit your session limit · resets 9pm"); else None. Claude's own words ("⏺ …") and a diff's lines are not so."""
    lines = [line.strip() for line in str(screen or "").splitlines() if line.strip()][-LAST_LINES:]
    for line in reversed(lines):
        said = line[1:].strip().replace("’", "'") if line.startswith("⎿") else ""
        if said and STARTS.match(said) and SAYS.search(said):
            return said
    return None


def reset_at(said, since):
    """When the plan's window resets, read from Claude Code's answer written at `since` (aware); since + 1 h when it
    names no time, or one past a week (misread). It may be past already: an answer read late."""
    epoch = EPOCH.search(said)
    found = RESETS.search(said)
    at = datetime.fromtimestamp(int(epoch.group(1)), timezone.utc) if epoch else named(found, since) if found else None
    return at if at and since < at <= since + LONGEST else since + NO_TIME


def named(found, since):
    """The time a "resets 9pm (Europe/Chisinau)" or "resets Oct 12 at 8am (…)" names, in UTC: the first one after
    `since`; None when it does not read. No zone named: this Mac's."""
    try:
        zone = ZoneInfo(found.group("zone").strip()) if found.group("zone") else since.astimezone().tzinfo
    except (ValueError, KeyError, OSError):              # ZoneInfoNotFoundError is a KeyError
        zone = since.astimezone().tzinfo
    hour, minute = int(found.group("hour")), int(found.group("minute") or 0)
    if not 1 <= hour <= 12 or minute > 59:
        return None
    hour = hour % 12 + (12 if found.group("half").lower() == "pm" else 0)
    here = since.astimezone(zone)
    try:
        if found.group("month"):
            at = here.replace(month=MONTHS.index(found.group("month").lower()) + 1, day=int(found.group("day")),
                              hour=hour, minute=minute, second=0, microsecond=0)
            at = at.replace(year=at.year + 1) if at < here - timedelta(days=1) else at   # "Jan 2" read on 30 Dec
        else:
            at = here.replace(hour=hour, minute=minute, second=0, microsecond=0)
            at = at + timedelta(days=1) if at <= here else at
    except ValueError:                                    # "Feb 30", a month it does not know
        return None
    return at.astimezone(timezone.utc)
