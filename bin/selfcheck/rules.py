"""The self-check's rules: facts in, problems out, one function each. A problem is
{"rule", "what", "since" (a stamp or None), "detail", "owner" ("app" or "you"), "line"}; its line is
"<what>[ since HH:MM UTC][: <detail>] · <owner> · <rule>". The check loop and the logins come from the health
lines (setup.health); the flow rules are flow.py's. Pure: no clock, no files."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Any, Dict, List, Optional, Set

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402

Problem = Dict[str, Any]
Verdict = Dict[str, Any]

GREEN = "PR Watch: green"
ERROR_MINUTES = 60                                     # an error failing this long, since it was first seen
SEEN_MINUTES = 30                                      # ... and seen again within this long
WAIT_MINUTES = 30                                      # a live session waits for PR Watch this long


def problem(rule: str, what: str, since: Optional[str] = None, detail: str = "", owner: str = "app") -> Problem:
    """One problem and its line."""
    said = what + (f" since {since[11:16]} UTC" if since else "") + (f": {detail}" if detail else "")
    return {"rule": rule, "what": what, "since": since, "detail": detail, "owner": owner,
            "line": f"{said} · {owner} · {rule}"}


def minutes_since(stamp: Any, now: datetime) -> Optional[float]:
    """Minutes from `stamp` to `now`, or None for a stamp that does not read."""
    seconds = clock.since(stamp, now)
    return None if seconds is None else seconds / 60


def checks(lines: List[Dict[str, Any]]) -> List[Problem]:
    """Each red line of the health check but a repo's (the steps rule says what a failing step is): the watcher,
    the logins, the state folder, the config."""
    return [problem(line["id"].split(":")[0], line["name"], None, line["text"],
                    "you" if line["id"].startswith("login:") else "app")
            for line in lines if line.get("level") == "red" and not line["id"].startswith("repo:")]


def steps(health: Dict[str, Any]) -> List[Problem]:
    """Each step health.json keeps as failing; none while paused for the network (a pause, not errors)."""
    if health.get("paused"):
        return []
    return [problem("step", f"{key} failing", record.get("since"), str(record.get("error") or ""))
            for key, record in sorted((health.get("failing") or {}).items())]


def errors(records: List[Dict[str, Any]], now: datetime, apart: str) -> List[Problem]:
    """Each open error (severity above info, not recovered) first seen over an hour ago and seen in the last 30
    minutes, acknowledged or not. Left out: the health check's own records, and the one whose key ends with `apart`
    (the rogue sessions' group: the rogue rule says it)."""
    found = []
    for record in records:
        first, last = minutes_since(record.get("firstSeen"), now), minutes_since(record.get("lastSeen"), now)
        if (record.get("severity") == "info" or record.get("recoveredAt") or record.get("source") == "health"
                or str(record.get("key") or "").endswith(apart) or first is None or last is None
                or first <= ERROR_MINUTES or last > SEEN_MINUTES):
            continue
        found.append(problem("error", "error", record["firstSeen"], str(record.get("message") or "")))
    return found


def rogue(count: int, seen: List[str], record: Optional[Dict[str, Any]], at: str) -> List[Problem]:
    """Each rogue session the last look saw, while the look has found one twice (`count`); since the rogue
    group's error began (`record`), else `at`, the time of the look."""
    since = (record or {}).get("firstSeen") or at
    return [problem("rogue", "rogue session", since, one) for one in seen] if count > 0 else []


def waits(lines: Dict[str, Dict[str, Any]], live: Optional[Set[str]], now: datetime) -> List[Problem]:
    """Each live session whose line (session-now.json) waits on PR Watch for over 30 minutes. `live`: the ids of
    the sessions that run; None (no session list here) is unknown, so no problem."""
    if live is None:
        return []
    return [problem("waits", f"session {key} waits for PR Watch", line["at"], str(line.get("waits") or ""))
            for key, line in sorted(lines.items())
            if str(line.get("on") or "").lower() == "pr watch" and line.get("session") in live
            and (minutes_since(line.get("at"), now) or 0) > WAIT_MINUTES]


def verdict(problems: List[Problem], at: str) -> Verdict:
    """The answer: green, or the problems in the order given."""
    return {"green": not problems, "problems": problems, "at": at}


def text(found: Verdict) -> str:
    """The answer in words: "PR Watch: green", or one line per problem."""
    return GREEN if found["green"] else "\n".join(one["line"] for one in found["problems"])
