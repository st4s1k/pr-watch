"""The two searches pick.py's last clues ask GitHub for, over the watched repos ({name, repo: "owner/name", host}):
merged(): where the parent's and linked tickets have a merged PR; holds(): where the code holds the names the ticket
uses. One `gh search` per repo (the clones are blobless, so a `git grep` would fetch every file). A repo whose search
fails is left out, and when every search fails the answer is None: no clue."""
from __future__ import annotations

import re
from typing import Callable

TIMEOUT = 30                                           # s per search


def each(host, config: dict, ask: Callable[[dict], list]) -> dict | None:
    """{repo name: what ask(repo) found} for the repos it found something in, None when every search failed."""
    found, failed = {}, 0
    for repo in config.get("repos") or []:
        try:
            got = ask(repo)
        except Exception:                              # gh failed: this repo is no clue
            failed += 1
            continue
        if got:
            found[repo["name"]] = got
    return None if failed and failed == len(config.get("repos") or []) else found


DOCS = re.compile(r"(?:(?:^|/)(?:results|docs?)/)|(?:\.(?:md|txt|rst)$)", re.I)   # a results or docs file: no code


def changes_code(host, repo: dict, number: int) -> bool:
    """Whether PR `number` of `repo` touches a file that is not a results or docs file."""
    shown = host.github.gh(repo["host"], "pr", "view", str(number), "--repo", repo["repo"], "--json", "files",
                           timeout=TIMEOUT) or {}
    return any(not DOCS.search(one["path"]) for one in shown.get("files") or [])


def merged(host, config: dict) -> Callable[[list], dict | None]:
    """pick.pick()'s `merged`: the keys a PR merged in each repo mentions, by repo name; a PR that only adds results
    or docs files (a sweep's) is no clue."""
    def has_code_pr(repo: dict, key: str) -> bool:
        found = host.github.gh(repo["host"], "search", "prs", key, "--merged", "--repo", repo["repo"], "--json",
                               "number", "--limit", "5", timeout=TIMEOUT) or []
        return any(changes_code(host, repo, one["number"]) for one in found)

    def search(keys: list) -> dict | None:
        return each(host, config, lambda repo: [key for key in keys if has_code_pr(repo, key)])
    return search


def holds(host, config: dict) -> Callable[[list], dict | None]:
    """pick.pick()'s `holds`: the names the code of each repo holds, by repo name."""
    def search(names: list) -> dict | None:
        return each(host, config, lambda repo: [name for name in names if host.github.gh(
            repo["host"], "search", "code", name, "--repo", repo["repo"], "--json", "path", "--limit", "1",
            timeout=TIMEOUT)])
    return search
