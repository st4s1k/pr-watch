"""A check's state in one word, red, running or green, the same for every reader: a PR's checks on its card
(bin/cardread.py) and main's own CI (bin/mainred/mainci.py). A check run as GraphQL gives it (status COMPLETED,
conclusion SUCCESS) or as REST does (completed, success), or a commit status (its context and state). And the repos'
own Stale main check, which no reader counts."""
from __future__ import annotations

from typing import Any, Mapping

PASSED = ("SUCCESS", "NEUTRAL", "SKIPPED")             # a finished check run's conclusions that are no failure
STATUSES = {"SUCCESS": "green", "PENDING": "running", "EXPECTED": "running"}   # a commit status's; FAILURE, ERROR: red
STALE_MAIN = "stale main"                              # the repos' own check (a workflow's commit status), any case


def of(item: Mapping[str, Any]) -> str:
    """red, running or green, for a check run (status, conclusion: any case) or a commit status (state)."""
    if "context" in item:
        return STATUSES.get(item.get("state") or "", "red")
    if str(item.get("status") or "").upper() != "COMPLETED":
        return "running"
    return "green" if str(item.get("conclusion") or "").upper() in PASSED else "red"
