"""A waiting PR that Auto review takes again once what held it has gone (the pure part; the watcher, bin/pr-watchd.py
again(), decides and queues). A PR whose last events.log decision was "notify only (off | repo off | rule | over N
lines | daily limit N reached)" keeps its line in Your turn; when the switch goes on, the rule goes or the day changes
it is decided again at the next check, with no new event (DECISIONS: "A teammate's PR is in one band by who moves it
on: Queued is the app's, Your turn is yours"). Never taken again: a last decision "auto" (taken once already, its pass
stopped), the first look, outside the working hours (already queued) and a repo not configured."""
from __future__ import annotations

import json
import os
import re
import sys
from typing import Any, Callable, Collection, Dict, List, Mapping, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from logs import api as logs  # noqa: E402

Key = Tuple[str, int]
Candidate = Tuple[str, int, Optional[int], str]

HELD = (("off", "switch"), ("repo off", "switch"), ("rule", "rule"), ("over ", "size limit"), ("daily limit", "daily limit"))
LOGGED = re.compile(r"^\S+ (\S+) PR (\d+)\b")
DECISION = " · review: "
NOTIFY_ONLY = "notify only ("


def last_decisions(config: Mapping[str, Any]) -> Dict[Key, str]:
    """{(repo name, PR number): its last decision in events.log}: "auto", "notify only (...)" or "". Its kept days
    and today's lines: the daily move (bin/logs/) leaves a log only today."""
    last = {}
    today = clock.clock().astimezone().date()
    for line in logs.read_days(config["state_dir"], "events.log", config.get("keep_logs_days", logs.KEEP_DAYS), today):
        found = LOGGED.match(line)
        decision = line.partition(DECISION)[2].strip()
        if found and (decision == "auto" or decision.startswith(NOTIFY_ONLY)):   # not a short pass's line
            last[(found.group(1), int(found.group(2)))] = decision
    return last


def held(decision: Optional[str]) -> Optional[str]:
    """What held the PR ("switch", "rule", "size limit", "daily limit") when its decision was a hold that can lift,
    else None."""
    text = decision or ""
    if not text.startswith(NOTIFY_ONLY):
        return None
    why = text[len(NOTIFY_ONLY):]
    return next((what for key, what in HELD if why.startswith(key)), None)


def busy(state_dir: str) -> Set[Key]:
    """{(repo name, PR number)} queued, or with a session whose pass has not ended: not for a second entry."""
    found: Set[Key] = set()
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


def number_of(line: str) -> Optional[int]:
    """The PR number of an event line ("PR 47 (215 lines): ..."), or None."""
    return int(line.split()[1]) if line.startswith("PR ") else None


def candidates(name: str, current: List[str], fresh: List[str], last: Mapping[Key, str], skip: Collection[Key],
               size: Callable[[str], Optional[int]]) -> List[Candidate]:
    """[(line, number, lines, what held it)] of the repo's waiting lines to decide again: one per PR (its first line),
    none fresh (those are decided already), none in `skip`; smallest first, as the queue goes. size: a line's PR size
    (prwatch.lines_in)."""
    found: List[Candidate] = []
    seen: Set[int] = set()
    for line in current:
        number = number_of(line)
        if number is None or number in seen or (name, number) in skip:
            continue
        what = held(last.get((name, number)))
        if not what:
            continue
        seen.add(number)
        if not any(number_of(new) == number for new in fresh):
            found.append((line, number, size(line), what))
    return sorted(found, key=lambda item: (item[2] is None, item[2] or 0, item[1]))


def line_of(number: int, lines: Optional[int]) -> str:
    """The event line written when a PR is taken again: its own reason, not a copy of the old "pushed ..." line."""
    return f"PR {number}{'' if lines is None else f' ({lines} lines)'}: Auto review on again"
