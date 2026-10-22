"""The shortest path of Jira transitions from a ticket's status to a target status (move.py walks it): breadth-first,
at most DEPTH steps, through no done, Won't Do, Blocked, Closed or Reopened status but the target itself. What a
status offers is read live from a ticket of the project that sits in it (one search per level of the path finds one
ticket per status, one read of its transitions each); a status no ticket sits in is a dead end. Nothing is kept
between calls."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import search  # noqa: E402

AVOID = ("won't do", "blocked", "closed", "reopened")  # statuses a path never passes through (lower case)
DEPTH = 4                                              # most steps a path has


def _same(first: str, second: str) -> bool:
    return _plain(first) == _plain(second)


def _plain(name: str | None) -> str:
    return (name or "").replace("’", "'").strip().lower()


def allowed(to: dict, target: str) -> bool:
    """Whether a transition to status `to` ({"name", "statusCategory"}) may be on a path to `target`: the target itself
    always, any other only when it is not in Jira's done category and not in AVOID."""
    name = (to or {}).get("name") or ""
    if _same(name, target):
        return True
    return ((to.get("statusCategory") or {}).get("key") != search.DONE) and _plain(name) not in AVOID


def shortest(host: Host, site: str, project: str, kind: str | None, start: str, offered: list,
             target: str) -> list | None:
    """The status names from `start` to `target` (the target last), the fewest steps, each step offered by the status
    before it, as `offered` (the ticket's own transitions) and the project's other tickets show; None for no path of
    DEPTH steps or fewer. Raises core/jira.py's Failed."""
    parent: dict[str, str | None] = {_plain(start): None}
    edges, names, level = {_plain(start): offered}, {_plain(start): start}, [_plain(start)]
    for depth in range(DEPTH):
        new = []
        for status in level:
            for one in edges.get(status) or []:
                to = one.get("to") or {}
                name = to.get("name") or ""
                if _plain(name) in parent or not allowed(to, target):
                    continue
                parent[_plain(name)], names[_plain(name)] = status, name
                if _same(name, target):
                    return _route(parent, names, _plain(name))
                new.append(_plain(name))
        if depth == DEPTH - 1 or not new:
            return None
        edges.update(_offered_by(host, site, project, kind, [names[one] for one in new]))
        level = new
    return None


def _route(parent: dict, names: dict, last: str) -> list:
    """The names from the start (left out) to `last`, by the parents kept."""
    way = []
    while parent[last] is not None:
        way.append(names[last])
        last = parent[last]
    return way[::-1]


def _offered_by(host: Host, site: str, project: str, kind: str | None, statuses: list) -> dict:
    """{lower-case status: its transitions} for each of `statuses` a ticket of the project sits in (one search for a
    sample of each, one read of the sample's transitions); a status no ticket sits in is left out."""
    quoted = ", ".join('"' + name.replace('"', '\\"') + '"' for name in statuses)
    jql = f'project = "{project}" AND status in ({quoted})' + (f' AND issuetype = "{kind}"' if kind else "")
    page = host.jira.call(site, search.SEARCH, {"jql": jql, "fields": ["status"], "maxResults": search.PAGE})
    wanted, samples = {_plain(name) for name in statuses}, {}
    for found in page.get("issues") or []:
        status = _plain((((found.get("fields") or {}).get("status")) or {}).get("name"))
        if status in wanted:
            samples.setdefault(status, found["key"])
    return {status: host.jira.call(site, f"/rest/api/3/issue/{sample}/transitions").get("transitions") or []
            for status, sample in samples.items()}
