"""The Jira comments of a story's opened card on My tickets: what was posted to Jira under your account, for the story
and for each of its subtasks, so the card shows what went up and where (the maintainer, 2026-10-16: "wanna be able to
track the comments posted related to the ticket"). listed() reads Jira when the card opens, one call per key (a page of
100 comments at a time), keeps those your account wrote, newest first, each with the link to it. Read only: it writes
nothing to Jira and keeps nothing; a Jira that does not answer is said in the part ("Can't read Jira comments: …"),
not in the Errors panel."""
from __future__ import annotations

import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, jira  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import family, keys, left, move, read  # noqa: E402

PAGE = 100                                             # comments in one Jira answer
CANT = "Can't read Jira comments: {why}"
BLOCKS = {"paragraph", "heading", "blockquote", "listItem", "codeBlock", "rule", "panel", "tableRow"}   # each ends a line
INLINE = {"mention": "text", "emoji": "text", "inlineCard": "url"}   # an inline node's text: its attrs' value


def keys_of(data: dict, key: str) -> list:
    """`key` and every subtask of the story it heads (family.units()), yours and theirs; just `key` for any other."""
    for head, yours, theirs in family.units(data):
        if head["key"] == key:
            return [key] + [one["key"] for one in [*yours, *theirs]]
    return [key]


def first_line(body) -> tuple:
    """(the first line with a word in it, the whole text) of a comment's body: Jira's rich text (its text, mentions,
    emoji and links; a break or the end of a block starts a new line), or a plain text taken as it is."""
    if isinstance(body, str):
        whole = body
    else:
        lines = [""]
        _walk(body or {}, lines)
        whole = "\n".join(lines).strip("\n")
    return next((line.strip() for line in whole.split("\n") if line.strip()), ""), whole


def _walk(node: dict, lines: list) -> None:
    kind = node.get("type")
    if kind == "text":
        lines[-1] += node.get("text") or ""
    elif kind in INLINE:
        lines[-1] += (node.get("attrs") or {}).get(INLINE[kind]) or ""
    elif kind == "hardBreak":
        lines.append("")
    for child in node.get("content") or []:
        _walk(child, lines)
    if kind in BLOCKS and lines[-1]:
        lines.append("")


def stamp(text: str) -> datetime:
    """Jira's time, "2026-10-16T17:20:00.000+0300"."""
    return datetime.strptime(text, "%Y-%m-%dT%H:%M:%S.%f%z")


def said(moment: datetime, now: datetime) -> str:
    """A time in local words, "16 Oct 17:20" (the year added when it is not this year)."""
    here, today = moment.astimezone(), now.astimezone()
    year = f" {here.year}" if here.year != today.year else ""
    return f"{here.day} {clock.MONTHS[here.month - 1]}{year} {here:%H:%M}"


def edited(created: datetime, updated: datetime, now: datetime) -> str:
    """"" for a comment never changed; else "edited 17:31" on its day, "edited 17 Oct 09:02" on another."""
    if updated == created:
        return ""
    when = said(updated, now)
    return "edited " + (when.rsplit(" ", 1)[1] if updated.astimezone().date() == created.astimezone().date() else when)


def listed(host: Host, state_dir: str, key: str) -> tuple:
    """(status, answer) of GET /api/tickets/comments for `key`: {"ok": True, "rows"} of your comments on it and its
    subtasks, newest first, each {"key", "id", "at", "edited", "line", "text", "url"}; {"ok": False,
    "message"} when Jira cannot be read; 400 for no Jira key."""
    try:
        keys.checked(key)
    except ValueError as failure:
        return 400, {"ok": False, "message": str(failure)}
    config = dict(host.config(), state_dir=state_dir)
    if not read.signed(host, config):
        return 200, {"ok": False, "message": CANT.format(why="no Jira login")}
    site, now = read.site_of(config), host.clock()
    try:
        me = host.jira.call(site, left.ME)["accountId"]
        rows = [(stamp(found["created"]), _row(site, one, found, now)) for one in keys_of(read.kept(state_dir), key)
                for found in _comments(host, site, one) if (found.get("author") or {}).get("accountId") == me]
    except (jira.Failed, OSError, KeyError, ValueError, TypeError, AttributeError) as failure:   # an answer of another shape
        return 200, {"ok": False, "message": CANT.format(why=failure)}
    return 200, {"ok": True, "rows": [row for _, row in sorted(rows, key=lambda one: one[0], reverse=True)]}


def _comments(host: Host, site: str, key: str):
    """Every comment on ticket `key`, page by page."""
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
    created, line_text = stamp(found["created"]), first_line(found.get("body"))
    return {"key": key, "id": found["id"], "at": said(created, now),
            "edited": edited(created, stamp(found.get("updated") or found["created"]), now),
            "line": line_text[0], "text": line_text[1], "url": f"{site}/browse/{key}?focusedCommentId={found['id']}"}
