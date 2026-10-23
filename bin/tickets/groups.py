"""The ticket groups of My PRs: one group per ticket the PR cards name, and per story whose PR Watch session runs,
from the tab's answer (view.py). A group is {"key", "story" (the ticket's story, or itself), "title", "url", "now" (what
the row says happens now), "card" (card.py's words while a session holds it, else None), "running" (the story's session
runs), "version" (the ticket's version of its states, from the answer: Stop sends it back)}. A key the read does not have (another team's ticket) keeps a group with its key and its Jira link alone."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed


def rows_of(answer: dict) -> dict:
    """{key: (its row, its story's key)} of every row of the answer's groups, a story's subtasks under it."""
    found = {}
    for shown in answer.get("groups") or []:
        for head in shown.get("rows") or []:
            found[head["key"]] = (head, head["key"])
            for one in head.get("subtasks") or []:
                found[one["key"]] = (one, head["key"])
    return found


def one(key: str, read: dict, site: str, running: bool, version: str = "0.0") -> dict:
    """The group of ticket `key`: its row's words (read: rows_of()'s), or its key and link alone when it is not there;
    "listed": the ticket is on My tickets, so its My PRs card can jump to it."""
    head, story = read.get(key) or ({}, key)
    return {"key": key, "story": story, "title": head.get("title") or "",
            "url": head.get("url") or f"{site}/browse/{key}", "now": head.get("now"), "card": head.get("card"),
            "running": running, "version": version, "listed": key in read}


def groups(answer: dict, started: dict, keys: list, site: str = "") -> dict:
    """{key: group} for each key of `keys` (the tickets the PR cards name), the story of each, and each story of
    `started` (bin/ticketstart.py's started(): the stories whose session runs); `site`: the Jira site, for a ticket not read."""
    read = rows_of(answer)
    stories = [read[key][1] for key in keys if key in read]    # a subtask's story has its group too: its title line
    versions = answer.get("versions") or {}
    return {key: one(key, read, site, key in started, versions.get(key, "0.0")) for key in dict.fromkeys([*keys, *stories, *started])}
