"""<state_dir>/pulse.log: what moved, one JSON line each (moves.line: at, repo, pr, kind, who, mine, check), oldest
first, kept 14 days. A file of its own, not events.log: several parts read events.log, and no line here may start a
review. Its times are when a check saw the move, not when it happened on GitHub."""
import json
import os
import sys
from datetime import datetime, timedelta, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402

NAME = "pulse.log"
KEEP = timedelta(days=14)


def path(state_dir):
    return os.path.join(state_dir, NAME)


def text(lines):
    """Lines as the file holds them: one JSON object each."""
    return "".join(json.dumps(line, sort_keys=True) + "\n" for line in lines)


def add(state_dir, lines):
    """The check's lines, at the end of the file."""
    if lines:
        with open(path(state_dir), "a", encoding="utf-8") as log:
            log.write(text(lines))


def parsed(raw):
    """One line of the file, or None for one that does not read (half written while a page read it)."""
    try:
        found = json.loads(raw)
    except ValueError:
        return None
    return found if isinstance(found, dict) and isinstance(found.get("at"), str) else None


def read(state_dir):
    """Every line kept, oldest first."""
    try:
        with open(path(state_dir), encoding="utf-8") as log:
            return [found for found in map(parsed, log) if found]
    except OSError:
        return []


def prune(state_dir, now):
    """The lines older than 14 days go: the file is written again, whole, only when its first line is that old (or
    does not read). Only that line is read otherwise."""
    oldest = (now - KEEP).strftime(clock.STAMP)
    try:
        with open(path(state_dir), encoding="utf-8") as log:
            first = log.readline()
    except OSError:
        return
    if first and ((parsed(first) or {}).get("at") or "") < oldest:
        files.write_text(path(state_dir), text(line for line in read(state_dir) if line["at"] >= oldest))


def day_start(now):
    """The start of `now`'s day in local time, as a stamp (in UTC, as every line's). Midnight's own offset: on the
    day the clocks change it is not the one of `now`."""
    local = now.astimezone()
    return datetime(local.year, local.month, local.day).astimezone(timezone.utc).strftime(clock.STAMP)


def summary(state_dir, since, now):
    """What the page shows of the log, from one read: {"counts": {kind: how many lines since `since` (a stamp; None:
    since the day began)}, "today": [today's lines, newest first]}."""
    lines, start, counts = read(state_dir), day_start(now), {}
    for line in lines:
        if line["at"] >= (since or start):
            counts[line["kind"]] = counts.get(line["kind"], 0) + 1
    return {"counts": counts, "today": [line for line in reversed(lines) if line["at"] >= start]}
