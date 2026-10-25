"""The failing steps of a check, in health.json's "failing" records: one log line for a step that fails (again at most
every REMIND_SECONDS), one for a step that works again, and the hosts a check reached. The watcher
(bin/pr-watchd.py) writes the lines and the records."""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, github  # noqa: E402

REMIND_SECONDS = 30 * 60                               # a failure that goes on is logged again at most this often


def failure_line(failing: Dict[str, Any], previous: Dict[str, Any], key: str, text: str, at: str) -> Optional[str]:
    """The actions.log line for one failing step this cycle, or None, and its record in `failing`.
    key: "api watch"; previous: the "failing" records of the last cycle; at: now (a stamp)."""
    old = previous.get(key)
    if old and old.get("error") == text and old.get("since") and old.get("loggedAt"):
        record = dict(old, count=int(old.get("count") or 1) + 1)
        failing[key] = record
        if (clock.parse_stamp(at) - clock.parse_stamp(old["loggedAt"])).total_seconds() < REMIND_SECONDS:
            return None
        record["loggedAt"] = at
        return f"{key} still failing since {old['since'][11:16]} UTC: {text}"
    failing[key] = {"error": text, "since": at, "loggedAt": at, "count": 1}
    return f"{key} failed: {text}"


def reached_hosts(repos: List[Dict[str, Any]], ran_ok: Set[str], failing: Dict[str, Any]) -> List[str]:
    """The hosts a step reached this cycle (it ran fine) and none failed to reach (offline, down or rate limited)."""
    host_of = {repo["name"]: repo["host"] for repo in repos}
    reached = {host_of.get(key.split(" ", 1)[0]) for key in ran_ok}
    missed = {host_of.get(key.split(" ", 1)[0]) for key, record in failing.items()
              if github.failure_kind(record.get("error") or "") in ("offline", "down", "rate")}
    return sorted(host for host in reached - missed if host)


def recovery_lines(previous: Dict[str, Any], failing: Dict[str, Any], ran_ok: Set[str]) -> List[Tuple[str, str]]:
    """(step, line) for each step that failed in the last cycle and ran fine in this one. A step that did not
    run (the repo was dropped) is forgotten without a line."""
    return [(key, f"{key} recovered (failing since {old.get('since', '')[11:16]} UTC)")
            for key, old in sorted(previous.items()) if key not in failing and key in ran_ok]
