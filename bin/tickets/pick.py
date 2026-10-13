"""The repo PR Watch's session on a ticket works in, picked at Start, one of the watched repos, by the first clue that
names one: the most PRs and branches of the ticket's parent and its other children (who.py's facts: your PRs,
your teammates', the branches on origin); then a watched repo named by the title's leading [tag], then by the ticket's
Jira component, case ignored ("[Trading] …": trading); then the one watched repo whose clone at origin's main holds a
file the title names (clonefiles.py). Else the only repo watched; else the first, and the session checks it and asks
you (skills/pr-implement). Its why goes into the session's first prompt and the plan's "Why this repo:"."""
from __future__ import annotations

import re
import sys
from collections import Counter
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

FROM_PARENT, ONLY, FIRST = "from the parent's PRs", "the only repo PR Watch watches", \
    "no clue in the ticket: the first repo PR Watch watches; it checks and asks you"
TITLE, COMPONENT, HOLDS = "the title names {repo}", "its Jira component names {repo}", "{repo} holds {file}"
LEADING = re.compile(r"^\s*(?:\[[^\]]*\]\s*)+")        # the title's leading tags: "[BE] [Trading] "
TAG = re.compile(r"\[([^\]]*)\]")
NAMED = re.compile(r"\b[A-Z][A-Za-z0-9]*[a-z][A-Za-z0-9]*[A-Z][A-Za-z0-9]*\b")   # a CamelCase name: a class, a test


def watched(config: dict, name: str | None) -> dict | None:
    """The watched repo named `name` ({name, repo: "owner/name", host}), or None when it is no longer watched."""
    return next((one for one in config.get("repos") or [] if one["name"] == name), None)


def repos_of(facts: dict) -> list:
    """The repos one ticket's facts name: its PRs' (yours, a teammate's) and its branches'."""
    found = [facts[kind]["repo"] for kind in ("pr", "teammate") if kind in facts]
    return found + [one["repo"] for one in facts.get("branch") or []]


def by_parent(watched: list, row: dict, rows: list, found: dict) -> tuple | None:
    """The watched repo with the most PRs and branches of the ticket's parent and its other children, the first of a
    tie."""
    parent = (row.get("parent") or {}).get("key")
    kin = [parent] + [one["key"] for one in rows if (one.get("parent") or {}).get("key") == parent] if parent else []
    counted = Counter(repo for key in kin for repo in repos_of(found.get(key) or {}) if repo in watched)
    return (max(watched, key=lambda name: (counted[name], -watched.index(name))), FROM_PARENT) if counted else None


def tags(title: str) -> list:
    """The words of the title's leading [tags]: "[BE] [Trading] Retry" gives ["BE", "Trading"]."""
    leading = LEADING.match(title)
    return TAG.findall(leading.group(0)) if leading else []


def by_name(watched: list, row: dict) -> tuple | None:
    """The watched repo the title's leading [tag] names, else one the ticket's Jira component names, case ignored."""
    lower = {name.lower(): name for name in watched}
    for words, why in ((tags(row.get("title") or ""), TITLE), (row.get("components") or [], COMPONENT)):
        named = next((lower[word.strip().lower()] for word in words if word.strip().lower() in lower), None)
        if named:
            return named, why.format(repo=named)
    return None


def by_file(watched: list, row: dict, files: Callable[[str], set | None]) -> tuple | None:
    """The one watched repo whose clone holds a file the title names (a CamelCase name, its extension aside); two
    such repos, or none, is no clue."""
    named = set(NAMED.findall(row.get("title") or ""))
    if not named:
        return None                                       # no name in the title: no clone is read
    held = {repo: sorted(one for one in files(repo) or () if one.partition(".")[0] in named) for repo in watched}
    holding = [repo for repo in watched if held[repo]]
    return (holding[0], HOLDS.format(repo=holding[0], file=held[holding[0]][0])) if len(holding) == 1 else None


def pick(watched: list, row: dict, rows: list, found: dict, files: Callable[[str], set | None]) -> tuple:
    """(repo name, why) for ticket `row` (read.py's row): watched, the watched repos' names in Settings' order; rows,
    every ticket read; found, who.facts(); files, a watched repo's file names at origin's main, None with no clone
    (clonefiles.lister()). Raises ValueError when no repo is watched."""
    if not watched:
        raise ValueError("PR Watch watches no repo")
    clues = (lambda: by_parent(watched, row, rows, found), lambda: by_name(watched, row),
             lambda: by_file(watched, row, files))   # in order: the first that names a repo picks it
    return next((picked for picked in (clue() for clue in clues) if picked), None) \
        or (watched[0], ONLY if len(watched) == 1 else FIRST)
