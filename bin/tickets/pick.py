"""The repo PR Watch's session on a ticket works in, picked at Start, one of the watched repos, by the first clue that
names one: the most PRs and branches of the ticket's parent and its other children (who.py's facts: your PRs,
your teammates', the branches on origin); then a watched repo named by the title's leading [tag], then by the ticket's
Jira component, case ignored ("[Trading] …": trading); then by a watched repo's full name or GitHub link in the
description; then the one watched repo whose clone at origin's main holds a
file the title names (clonefiles.py); the same three in the ticket's story (its title, its text; "Orders |" counts like "[Orders]"); with two or more repos watched, then the one where the most of the parent's and
linked tickets are merged (PRs found by `gh search prs`), then the one holding the most code names (snake_case,
CamelCase, a /path/{id}) of the title and description (`gh search code`), a tie or a failed search no clue. Else the only repo watched; else the first, and the session checks it and asks
you (skills/pr-implement). Its why goes into the session's first prompt and the plan's "Why this repo:"."""
from __future__ import annotations

import re
import sys
from collections import Counter
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

FROM_PARENT, ONLY, FIRST = "from the parent's PRs", "the only repo PR Watch watches", \
    "no clue in the ticket: the first repo PR Watch watches; it checks and asks you"
NAMES_ONE, NAMES_MANY = "the ticket names {repo}", "two repos named: {repos}; it checks and asks you"
MERGED_IN, CODE_IN = "{keys} merged in {repo}", "{repo} holds {names}"
TITLE, COMPONENT, HOLDS, TEXT = "the title names {repo}", "its Jira component names {repo}", "{repo} holds {file}", "its text names {repo}"
LEADING = re.compile(r"^\s*(?:\[[^\]]*\]\s*)+")        # the title's leading tags: "[BE] [Trading] "
BARRED = re.compile(r"^\s*([^|\[\]]{1,40}?)\s*\|")      # a leading "Name |" counts like a [Name]
STORY = "its story's {why}"
TAG = re.compile(r"\[([^\]]*)\]")
LEAD = re.compile(r"^\s*(\w+)\b")                    # a title starting with the service: "Orders log lines …"
DEPLOYABLE = re.compile(r"\b[\w]+-svc-([\w]+)\b")   # a deployable: orders-orders names orders
NAMED = re.compile(r"\b[A-Z][A-Z0-9]*[a-z][a-z0-9]*[A-Z][A-Za-z0-9]*\b")   # a CamelCase name: a class, a test
SHAPES = re.compile(r"\b[a-z][a-z0-9]*(?:_[a-z0-9]+)+\b|(?<!\w)/[\w-]+(?:/[\w{}-]+)+|" + NAMED.pattern)   # snake_case, a path, CamelCase
NAMES_MAX = 12                                         # code names looked up at most: gh's search is rate limited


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
    """The words of the title's leading [tags]: "[BE] [Trading] Retry" gives ["BE", "Trading"], "Orders | Retry" ["Orders"]."""
    leading, barred = LEADING.match(title), BARRED.match(title)
    return (TAG.findall(leading.group(0)) if leading else []) + ([barred.group(1)] if barred else [])


def by_name(watched: list, row: dict) -> tuple | None:
    """The watched repo the title's leading [tag] or first word names, else one the ticket's Jira component names,
    else a deployable ("orders-orders") its text names, case ignored."""
    lower = {name.lower(): name for name in watched}
    title, lead = row.get("title") or "", LEAD.match(row.get("title") or "")
    deployed = DEPLOYABLE.findall(f"{title} {row.get('description') or ''}")
    for words, why in ((tags(title) + ([lead.group(1)] if lead else []), TITLE), (row.get("components") or [], COMPONENT),
                       (deployed, TEXT)):
        named = next((lower[word.strip().lower()] for word in words if word.strip().lower() in lower), None)
        if named:
            return named, why.format(repo=named)
    return None


def story_of(row: dict, rows: list) -> dict | None:
    """The ticket's parent as a row: its read row, else only the title the ticket's own row holds; None with no parent."""
    parent = row.get("parent") or {}
    held = next((one for one in rows if one.get("key") == parent.get("key")), None) if parent.get("key") else None
    return held or ({"title": parent.get("title") or ""} if parent.get("key") else None)


def full_names(config: dict) -> dict:
    """{name: "owner/name"} of the watched repos: by_description()'s `full`."""
    return {one["name"]: one["repo"] for one in config.get("repos") or []}


def by_description(watched: list, row: dict, full: dict) -> tuple | None:
    """The watched repo whose full name ("owner/name", so in a GitHub link too) the description holds, as a whole
    word, case ignored. Two or more: the first in Settings' order, and the why says so."""
    text = row.get("description") or ""
    named = [name for name in watched if full.get(name) and re.search(
        rf"(?<![\w.-]){re.escape(full[name])}(?![\w-]|\.\w)", text, re.IGNORECASE)]
    if not named:
        return None
    return named[0], (NAMES_ONE.format(repo=named[0]) if len(named) == 1 else
                      NAMES_MANY.format(repos=", ".join(named)))


def by_file(watched: list, row: dict, files: Callable[[str], set | None]) -> tuple | None:
    """The one watched repo whose clone holds a file the title names (a CamelCase name, its extension aside); two
    such repos, or none, is no clue."""
    named = set(NAMED.findall(row.get("title") or ""))
    if not named:
        return None                                       # no name in the title: no clone is read
    held = {repo: sorted(one for one in files(repo) or () if one.partition(".")[0] in named) for repo in watched}
    holding = [repo for repo in watched if held[repo]]
    return (holding[0], HOLDS.format(repo=holding[0], file=held[holding[0]][0])) if len(holding) == 1 else None


def most(counts: dict | None) -> str | None:
    """The key of `counts` ({repo: [what it has]}) with the most, None for no counts or a tie at the top."""
    ranked = sorted(((len(have), repo) for repo, have in (counts or {}).items() if have), reverse=True)
    return ranked[0][1] if ranked and (len(ranked) == 1 or ranked[0][0] > ranked[1][0]) else None


def by_merged(row: dict, merged: Callable[[list], dict | None]) -> tuple | None:
    """The watched repo where most of the ticket's parent and linked tickets have a merged PR (merged(keys) gives
    {repo: [keys]}, None when the search failed)."""
    keys = list(dict.fromkeys([(row.get("parent") or {}).get("key"), *(row.get("linked") or [])]))
    keys = [key for key in keys if key]
    counts = (merged(keys) if keys else None) or {}
    repo = most(counts)
    return (repo, MERGED_IN.format(keys=", ".join(counts[repo]), repo=repo)) if repo else None


def by_code(row: dict, holds: Callable[[list], dict | None]) -> tuple | None:
    """The watched repo whose code holds the most names the title and description use (holds(names) gives
    {repo: [names found]}, None when the search failed)."""
    names = list(dict.fromkeys(SHAPES.findall(f"{row.get('title') or ''} {row.get('description') or ''}")))[:NAMES_MAX]
    counts = (holds(names) if names else None) or {}
    repo = most(counts)
    return (repo, CODE_IN.format(repo=repo, names=", ".join(counts[repo]))) if repo else None


def of_story(clue: tuple | None) -> tuple | None:
    """A clue found in the story's text, its why saying so."""
    return (clue[0], STORY.format(why=clue[1].removeprefix("the "))) if clue else None


def pick(watched: list, row: dict, rows: list, found: dict, files: Callable[[str], set | None],
         full: dict | None = None, merged: Callable | None = None, holds: Callable | None = None) -> tuple:
    """(repo name, why) for ticket `row` (read.py's row): watched, the watched repos' names in Settings' order; rows,
    every ticket read; found, who.facts(); files, a watched repo's file names at origin's main, None with no clone
    (clonefiles.lister()); full, full_names(); merged and holds, repoclues.py's two searches, only with two or more repos watched. Raises ValueError when no repo is watched."""
    if not watched:
        raise ValueError("PR Watch watches no repo")
    story = story_of(row, rows) or {}
    clues = (lambda: by_parent(watched, row, rows, found), lambda: by_name(watched, row),
             lambda: by_description(watched, row, full or {}), lambda: by_file(watched, row, files),
             lambda: of_story(by_name(watched, story)), lambda: of_story(by_description(watched, story, full or {})),
             lambda: of_story(by_file(watched, story, files)),
             lambda: by_merged(row, merged) if merged and len(watched) > 1 else None,
             lambda: by_code(row, holds) if holds and len(watched) > 1 else None)   # in order: the first that names a repo picks it
    return next((picked for picked in (clue() for clue in clues) if picked), None) \
        or (watched[0], ONLY if len(watched) == 1 else FIRST)
