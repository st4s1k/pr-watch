"""A check's state in one word, red, running or green, the same for every reader: a PR's checks on its card
(bin/cardread.py) and main's own CI (bin/mainred/mainci.py). A check run as GraphQL gives it (status COMPLETED,
conclusion SUCCESS) or as REST does (completed, success), or a commit status (its context and state). And the repos'
own Stale main check, which no reader counts."""
from __future__ import annotations

from typing import Any, Dict, Iterable, List, Mapping, Optional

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


def contexts(pr: Optional[Mapping[str, Any]]) -> List[Dict[str, Any]]:
    """The checks of a PR as one part of cardread's CHECKS answers them: its head commit's statusCheckRollup contexts."""
    nodes = ((pr or {}).get("commits") or {}).get("nodes")
    rollup = (nodes or [{}])[0].get("commit", {}).get("statusCheckRollup") or {}
    return (rollup.get("contexts") or {}).get("nodes") or []


def ci_of(contexts: Optional[Iterable[Mapping[str, Any]]]) -> Dict[str, Any]:
    """The checks of a PR head (contexts() of its part of checks_of): "failing", one entry per failing check {name,
    required, url (its Details on GitHub), at}, required first; "state": red (a check GitHub requires fails: the author
    must fix it), running, amber (only checks it does not require fail), green or none; "running": how many still run;
    "runningChecks": each one that runs {name, required, url, since (its start)}, the oldest first, one not started
    last; "passed": how many passed. The repo's Stale main check is left out: it shows on its own (stale_main_of)."""
    newest: Dict[Any, Any] = {}                           # a run again (a new event, a re-run) leaves the old one
    for item in contexts or []:                           # listed: the newest per workflow and name counts
        name = str(item.get("context") or item.get("name") or "").strip()
        if not name or name.lower() == STALE_MAIN:
            continue
        workflow = (((item.get("checkSuite") or {}).get("workflowRun") or {}).get("workflow") or {}).get("name")
        started = item.get("startedAt") or item.get("createdAt") or ""
        if (workflow, name) in newest and newest[(workflow, name)][0] > started:
            continue
        newest[(workflow, name)] = (started, {
            "name": name, "state": of(item), "required": bool(item.get("isRequired")),
            "url": item.get("detailsUrl") or item.get("targetUrl"), "since": started or None,
            "at": item.get("completedAt") or item.get("startedAt") or item.get("createdAt")})
    checks = [check for _, check in newest.values()]
    failing = sorted((dict(name=c["name"], required=c["required"], url=c["url"], at=c["at"])
                      for c in checks if c["state"] == "red"), key=lambda c: not c["required"])
    runs = sorted((dict(name=c["name"], required=c["required"], url=c["url"], since=c["since"])
                   for c in checks if c["state"] == "running"), key=lambda c: (not c["since"], c["since"] or ""))
    required = [c for c in failing if c["required"]]
    state = "none" if not checks else "red" if required else "running" if runs else "amber" if failing else "green"
    return {"state": state, "failing": failing, "running": len(runs), "runningChecks": runs,
            "passed": sum(c["state"] == "green" for c in checks), "redAt": required[0]["at"] if required else None}
