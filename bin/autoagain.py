"""A waiting PR that Auto review takes again once what held it has gone (the pure part; the watcher, bin/pr-watchd.py
again(), decides and queues). A PR whose last events.log decision was "notify only (off | repo off | rule | over N
lines | daily limit N reached)" keeps its line in Your turn; when the switch goes on, the rule goes or the day changes
it is decided again at the next check, with no new event (DECISIONS: "A teammate's PR is in one band by who moves it
on: Queued is the app's, Your turn is yours"). Never taken again: a last decision "auto" (taken once already, its pass
stopped), the first look, outside the working hours (already queued) and a repo not configured."""
import json
import os
import re
import sys
from collections import deque

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402

HELD = (("off", "switch"), ("repo off", "switch"), ("rule", "rule"), ("over ", "size limit"), ("daily limit", "daily limit"))
LOGGED = re.compile(r"^\S+ (\S+) PR (\d+)\b")
DECISION = " · review: "
NOTIFY_ONLY = "notify only ("


def last_decisions(state_dir, count=4000):
    """{(repo name, PR number): its last decision in events.log}: "auto", "notify only (...)" or ""."""
    last = {}
    try:
        with open(os.path.join(state_dir, "events.log")) as log:
            for line in deque(log, maxlen=count):
                found = LOGGED.match(line)
                decision = line.partition(DECISION)[2].strip()
                if found and (decision == "auto" or decision.startswith(NOTIFY_ONLY)):   # not a short pass's line
                    last[(found.group(1), int(found.group(2)))] = decision
    except OSError:
        pass
    return last


def held(decision):
    """What held the PR ("switch", "rule", "size limit", "daily limit") when its decision was a hold that can lift,
    else None."""
    if not (decision or "").startswith(NOTIFY_ONLY):
        return None
    why = decision[len(NOTIFY_ONLY):]
    return next((what for key, what in HELD if why.startswith(key)), None)


def busy(state_dir):
    """{(repo name, PR number)} queued, or with a session whose pass has not ended: not for a second entry."""
    found = set()
    for name in ("queue.json", "sessions.json"):
        try:
            with open(os.path.join(state_dir, "background", name)) as records:
                entries = json.load(records)
        except (OSError, ValueError):
            continue
        for entry in entries.values() if isinstance(entries, dict) else entries:
            if isinstance(entry, dict) and not entry.get("passEndedAt") and entry.get("repo") and entry.get("pr"):
                found.add((entry["repo"], int(entry["pr"])))
    return found


def number_of(line):
    """The PR number of an event line ("PR 47 (215 lines): ..."), or None."""
    return int(line.split()[1]) if line.startswith("PR ") else None


def candidates(name, current, fresh, last, skip):
    """[(line, number, lines, what held it)] of the repo's waiting lines to decide again: one per PR (its first line),
    none fresh (those are decided already), none in `skip`; smallest first, as the queue goes."""
    found, seen = [], set()
    for line in current:
        number = number_of(line)
        what = held(last.get((name, number)))
        if number is None or number in seen or (name, number) in skip or not what:
            continue
        seen.add(number)
        if not any(number_of(new) == number for new in fresh):
            found.append((line, number, prwatch.lines_in(line), what))
    return sorted(found, key=lambda item: (item[2] is None, item[2] or 0, item[1]))


def line_of(number, lines):
    """The event line written when a PR is taken again: its own reason, not a copy of the old "pushed ..." line."""
    return f"PR {number}{'' if lines is None else f' ({lines} lines)'}: Auto review on again"
