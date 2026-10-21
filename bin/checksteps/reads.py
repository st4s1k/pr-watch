"""The read step's words: what GitHub gave for each repo, from the cards the check wrote, and each repo's time: when its
read ran, the gh calls in it (merged by name) and which are slow."""
import statistics
import sys
from datetime import datetime
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from checksteps.changes import line  # noqa: E402
from checksteps.steps import seconds  # noqa: E402

SLOW_TIMES, SLOW_SECONDS = 2, 3                        # a repo is slow when it took this many times the others' median
                                                       # and this many seconds more
Repo = Dict[str, Any]


def taken(start: str, end: str) -> float:
    return (datetime.fromisoformat(end) - datetime.fromisoformat(start)).total_seconds()


def merged(calls: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
    """One call per name, in the order they began: the first start, the last end and the tries added up: a second call
    of the name is no try again (the look and the cards both list the PRs), so only what each one retried is added."""
    one: Dict[str, Dict[str, Any]] = {}
    for call in sorted(calls, key=lambda call: call["start"]):
        if call["name"] not in one:
            one[call["name"]] = dict(call)
            continue
        one[call["name"]]["end"] = max(one[call["name"]]["end"], call["end"])
        one[call["name"]]["tries"] += call["tries"] - 1
    return list(one.values())


def repo_of(name: str, error: Any, calls: List[Dict[str, Any]], span: Any) -> Repo:
    calls = merged(calls)
    start, end = span if span else (calls[0]["start"], max(call["end"] for call in calls)) if calls else (None, None)
    return {"name": name, "start": start, "end": end, "error": error or None, "slow": False, "calls": calls}


def mark_slow(repos: List[Repo]) -> None:
    """Sets "slow" on a repo that took far over the others and, in it, on its longest call; and on each call that was tried
    again, wherever it is."""
    took = {repo["name"]: taken(repo["start"], repo["end"]) for repo in repos if repo["start"]}
    for repo in repos:
        others = [seconds for name, seconds in took.items() if name != repo["name"]]
        if others and repo["name"] in took:
            median = statistics.median(others)
            repo["slow"] = took[repo["name"]] >= SLOW_TIMES * median and took[repo["name"]] >= median + SLOW_SECONDS
        longest = max(repo["calls"], key=lambda call: taken(call["start"], call["end"]), default=None)
        for call in repo["calls"]:
            call["slow"] = call["tries"] > 1 or (repo["slow"] and call is longest)


def of(cards: Dict[str, Any], errors: Dict[str, Any], calls: Optional[Dict[str, Any]] = None,
       spans: Optional[Dict[str, Any]] = None) -> Tuple[str, List[Dict[str, Any]], List[Repo]]:
    """("4 repos, 23 PRs", one line per repo, one entry per repo): "api: 5 PRs · 3 s" (its read's seconds), amber
    "web: failed: why" for a repo that failed. cards: {repo name: cards read this check}; errors: {repo name: what
    failed}; calls: {repo name: its gh calls {name, start, end, tries}}; spans: {repo name: (start, end) of its read}."""
    lines, count, repos = [], 0, []
    for name in sorted(set(cards) | {name for name, why in errors.items() if why}):
        repos.append(repo_of(name, errors.get(name), (calls or {}).get(name) or [], (spans or {}).get(name)))
        if errors.get(name):
            lines.append(line(f"{name}: failed: {errors[name]}", True))
            continue
        found = cards[name]
        total = len(found.get("prs") or []) + len(found.get("mine") or [])
        count += total
        lines.append(line(f"{name}: {total} PR{'' if total == 1 else 's'} · "
                          f"{seconds(found.get('readFrom'), found.get('fetchedAt') or '')} s"))
    mark_slow(repos)
    return f"{len(lines)} repo{'' if len(lines) == 1 else 's'}, {count} PRs", lines, repos
