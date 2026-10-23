"""The two searches pick.py's last clues ask GitHub for, over the watched repos ({name, repo: "owner/name", host}):
merged(): where the parent's and linked tickets have a merged PR; holds(): where the code holds the names the ticket
uses. One `gh search` per repo (the clones are blobless, so a `git grep` would fetch every file). A repo whose search
fails is left out, and when every search fails the answer is None: no clue."""
from __future__ import annotations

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


def merged(host, config: dict) -> Callable[[list], dict | None]:
    """pick.pick()'s `merged`: the keys a PR merged in each repo mentions, by repo name."""
    def search(keys: list) -> dict | None:
        return each(host, config, lambda repo: [key for key in keys if host.github.gh(
            repo["host"], "search", "prs", key, "--merged", "--repo", repo["repo"], "--json", "number", "--limit", "1",
            timeout=TIMEOUT)])
    return search


def holds(host, config: dict) -> Callable[[list], dict | None]:
    """pick.pick()'s `holds`: the names the code of each repo holds, by repo name."""
    def search(names: list) -> dict | None:
        return each(host, config, lambda repo: [name for name in names if host.github.gh(
            repo["host"], "search", "code", name, "--repo", repo["repo"], "--json", "path", "--limit", "1",
            timeout=TIMEOUT)])
    return search
