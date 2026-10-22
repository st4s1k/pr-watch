"""A check's state in one word, red, running or green, the same for every reader: a PR's checks on its card
(bin/cardread.py) and main's own CI (bin/mainred/mainci.py). A check run as GraphQL gives it (status COMPLETED,
conclusion SUCCESS) or as REST does (completed, success), or a commit status (its context and state). And the repos'
own Stale main check, which no reader counts."""
from __future__ import annotations

from typing import Any, Dict, Iterable, Mapping, Optional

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


def stale_main_of(rollup: Optional[Iterable[Mapping[str, Any]]]) -> Optional[Dict[str, Any]]:
    """The repo's own "Stale main" check on a PR's head (a commit status, or a check run, of that name: a workflow in
    the repo, not pr-watch), from gh pr list's statusCheckRollup: {"state": red|pending|green, "text", "at"}, or
    None when the repo has none on this head. It is never CI: red means the author must update the branch. No link:
    the workflow on main posts its own, a run of main (a card links the PR's page, where Update branch is)."""
    for item in rollup or []:
        if str(item.get("context") or item.get("name") or "").strip().lower() != STALE_MAIN:
            continue
        if "context" in item:                             # a commit status: SUCCESS, PENDING, FAILURE, ERROR
            state = {"SUCCESS": "green", "PENDING": "pending", "EXPECTED": "pending"}.get(str(item.get("state") or ""), "red")
        elif item.get("status") != "COMPLETED":
            state = "pending"
        else:
            state = "green" if item.get("conclusion") in ("SUCCESS", "NEUTRAL", "SKIPPED") else "red"
        return {"state": state, "text": (item.get("description") or "")[:200] or None,
                "at": item.get("startedAt") or item.get("completedAt") or item.get("createdAt")}
    return None
