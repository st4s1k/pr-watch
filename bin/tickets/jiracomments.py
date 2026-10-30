"""The Jira comments of a story's opened card on My tickets: everyone's comments on the story and on each of its
subtasks, so the card shows the whole talk (the maintainer, 2026-10-16: "wanna be able to track the comments posted
related to the ticket"). listed() reads Jira when the card opens, one call per key (a page of 100 comments at a time),
oldest first, each with the link to it and the body kept in Jira's own format (the page draws it). Read only: it writes
nothing to Jira and keeps nothing; a Jira that does not answer is said in the part ("Can't read Jira comments: …"),
not in the Errors panel."""
from __future__ import annotations

import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, jira  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import family, keys, move, read  # noqa: E402

PAGE = 100                                             # comments in one Jira answer
CANT = "Can't read Jira comments: {why}"


def keys_of(data: dict, key: str) -> list:
    """`key` and every subtask of the story it heads (family.units()), yours and theirs; just `key` for any other."""
    for head, yours, theirs in family.units(data):
        if head["key"] == key:
            return [key] + [one["key"] for one in [*yours, *theirs]]
    return [key]


def stamp(text: str) -> datetime:
    """Jira's time, "2026-10-16T17:20:00.000+0300"."""
    return datetime.strptime(text, "%Y-%m-%dT%H:%M:%S.%f%z")


def listed(host: Host, state_dir: str, key: str) -> tuple:
    """(status, answer) of GET /api/tickets/comments for `key`: {"ok": True, "rows"} of everyone's comments on it and
    its subtasks, oldest first, each {"key", "id", "who", "ago", "full", "body", "url"}; {"ok": False, "message"} when
    Jira cannot be read; 400 for no Jira key."""
    try:
        keys.checked(key)
    except ValueError as failure:
        return 400, {"ok": False, "message": str(failure)}
    config = dict(host.config(), state_dir=state_dir)
    if not read.signed(host, config):
        return 200, {"ok": False, "message": CANT.format(why="no Jira login")}
    site, now = read.site_of(config), host.clock()
    try:
        rows = [(stamp(found["created"]), _row(site, one, found, now)) for one in keys_of(read.kept(state_dir), key)
                for found in comments(host, site, one)]
    except (jira.Failed, OSError, KeyError, ValueError, TypeError, AttributeError) as failure:   # an answer of another shape
        return 200, {"ok": False, "message": CANT.format(why=failure)}
    return 200, {"ok": True, "rows": [row for _, row in sorted(rows, key=lambda one: one[0])]}


def comments(host: Host, site: str, key: str):
    """Every comment on ticket `key`, newest first, page by page."""
    start = 0
    while True:
        got = host.jira.call(site, f"{move.issue(key)}/comment?startAt={start}&maxResults={PAGE}&orderBy=-created")
        found = got.get("comments") or []
        yield from found
        start += len(found)
        total = got.get("total")
        if not found or (start >= total if total is not None else len(found) < PAGE):
            return


def _row(site: str, key: str, found: dict, now: datetime) -> dict:
    """One comment: who wrote it, how long ago, the day and time (and the edit's day), Jira's body as it came."""
    created = stamp(found["created"])
    seconds = max(0, int((now - created).total_seconds()))
    full = f"{clock.day(created, now)}, {created.astimezone():%H:%M}"
    updated = stamp(found.get("updated") or found["created"])
    if updated != created:
        full += f" · edited {clock.day(updated, now)}"
    return {"key": key, "id": found["id"], "who": (found.get("author") or {}).get("displayName") or "Someone",
            "ago": "just now" if seconds < 10 else f"{clock.span(seconds)} ago", "full": full,
            "body": found.get("body"), "url": f"{site}/browse/{key}?focusedCommentId={found['id']}"}
