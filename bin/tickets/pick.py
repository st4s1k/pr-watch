"""The repo PR Watch's session on a ticket works in, picked at Start, one of the watched repos: the one that holds
the most PRs and branches of the ticket's parent and its other children (who.py's facts: your PRs, your teammates',
the branches on origin); else the only repo watched; else the first, and the session checks it and asks you
(skills/pr-implement). Its why goes into the session's first prompt and the plan's "Why this repo:"."""
from __future__ import annotations

import sys
from collections import Counter

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

FROM_PARENT, ONLY, FIRST = "from the parent's PRs", "the only repo PR Watch watches", \
    "no clue in the ticket: the first repo PR Watch watches; it checks and asks you"


def watched(config: dict, name: str | None) -> dict | None:
    """The watched repo named `name` ({name, repo: "owner/name", host}), or None when it is no longer watched."""
    return next((one for one in config.get("repos") or [] if one["name"] == name), None)


def repos_of(facts: dict) -> list:
    """The repos one ticket's facts name: its PRs' (yours, a teammate's) and its branches'."""
    found = [facts[kind]["repo"] for kind in ("pr", "teammate") if kind in facts]
    return found + [one["repo"] for one in facts.get("branch") or []]


def pick(watched: list, row: dict, rows: list, found: dict) -> tuple:
    """(repo name, why) for ticket `row` (read.py's row): watched, the watched repos' names in Settings' order; rows,
    every ticket read; found, who.facts(). Raises ValueError when no repo is watched."""
    if not watched:
        raise ValueError("PR Watch watches no repo")
    parent = (row.get("parent") or {}).get("key")
    kin = [parent] + [one["key"] for one in rows if (one.get("parent") or {}).get("key") == parent] if parent else []
    counted = Counter(repo for key in kin for repo in repos_of(found.get(key) or {}) if repo in watched)
    if counted:
        return max(watched, key=lambda name: (counted[name], -watched.index(name))), FROM_PARENT
    return watched[0], ONLY if len(watched) == 1 else FIRST
