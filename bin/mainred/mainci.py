"""Main's own CI in each repo, for the dot before its name on the Repos list (dashboard/ui/cidot/) and the notifications
when main goes red or green again (api.py, turns.py): green, or red since when and which check. The cards' read
(bin/cardread.py) reads it at each check through the api (main_ci), beside the PRs, and keeps it with the repo's
cards as "mainCi":

    {"state": green, red, running, none (no check runs) or unknown (never read well), "sha": the commit read (7
     characters), "commit": its full sha (the dot's link to its checks page), "failing": [{name, url (its Details
     page), at}] the earliest to fail first, "running": how many still run, "redSince": when main went red, kept across
     checks until it settles green, else None, "readAt": when it last read well, "error": what the last read met, else
     None, and then "failedAt": when its reads began to fail}

One read per repo: the check runs on the default branch's newest commit, GitHub's latest of each name. A plain REST
read through the reader the cards' read gives (its gh), so it goes with the ETag of its last answer
(bin/core/ghreads.py): an unchanged main costs no rate. A read that fails keeps the last state and says so (error).
Commit statuses (the older API) are not read, nor the repo's Stale main check, as on the cards, nor Dependabot's jobs (dependency upkeep, not main's build).
"""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, List, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import checkstate, clock, log  # noqa: E402

Ci = Dict[str, Any]                                    # main's CI, as the docstring says
Reader = Callable[..., Any]                            # gh(host, *args): GitHub's answer, read as JSON (cardread.gh)

RUNS = ("[.check_runs[] | {name: .name, status: .status, conclusion: .conclusion, url: .details_url, sha: .head_sha, "
        "started: .started_at, completed: .completed_at}]")
NOT_MAINS = (checkstate.STALE_MAIN, "dependabot")      # checks that are not main's build: Dependabot's upkeep jobs (their
#                                                        run's event, `dynamic`, is not in the check-runs read: the name)
PER_PAGE = 100                                         # check runs on one commit: no repo has more
UNREAD = {"state": "unknown", "sha": None, "commit": None, "failing": [], "running": 0, "redSince": None,
          "readAt": None}


def ask(repo: Mapping[str, Any], branch: str, gh: Reader) -> List[Dict[str, Any]]:
    """The check runs on `branch`'s newest commit, as RUNS picks them."""
    found = gh(repo["host"], "api", f"repos/{repo['repo']}/commits/{branch}/check-runs?per_page={PER_PAGE}",
               "--jq", RUNS)
    return found if isinstance(found, list) else []


def red_since(state: str, failing: List[Dict[str, Any]], before: Optional[Mapping[str, Any]]) -> Optional[str]:
    """When main went red: its first red, kept across checks (a new commit, a run again) until main settles green."""
    kept = (before or {}).get("redSince")
    if state == "red":
        return kept or failing[0]["at"]
    return None if state == "green" else kept


def of(runs: List[Dict[str, Any]], before: Optional[Mapping[str, Any]], now: str) -> Ci:
    """Main's CI from its check runs as read now (ask()); before: the last check's (None: not read yet)."""
    runs = [run for run in runs if str(run.get("name") or "").strip().lower() not in NOT_MAINS]
    states = [(checkstate.of(run), run) for run in runs]
    failing = sorted(({"name": run.get("name"), "url": run.get("url"), "at": run.get("completed") or now}
                      for state, run in states if state == "red"), key=lambda check: check["at"])
    running = sum(state == "running" for state, _ in states)
    state = "none" if not runs else "red" if failing else "running" if running else "green"
    commit = str(runs[0].get("sha") or "") if runs else ""
    return {"state": state, "sha": commit[:7] or None, "commit": commit or None, "failing": failing, "running": running,
            "redSince": red_since(state, failing, before), "readAt": now, "error": None}


def failed(before: Optional[Mapping[str, Any]], text: str, now: str) -> Ci:
    """Main's CI as the last check read it, with what this read met (error) and when its reads began to fail."""
    kept = before if isinstance(before, dict) and before.get("state") else UNREAD
    return dict(kept, error=text, failedAt=clock.failing_since(kept, now))


def read(repo: Mapping[str, Any], branch: str, before: Optional[Mapping[str, Any]], now: str, gh: Reader) -> Ci:
    """Main's CI now: one read (ask()), or the last state with what the read met. Never raises: the cards stand.
    repo: {"host", "repo"}; branch: its default branch; before: the last check's (None: not read yet)."""
    try:
        return of(ask(repo, branch, gh), before, now)
    except Exception as failure:
        return failed(before, log.one_line(failure, 200), now)
