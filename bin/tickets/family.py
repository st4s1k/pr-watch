"""A ticket and its subtasks, one unit of My tickets: view.py draws it as the ticket's row with every subtask under it,
whoever's, and Start and Plan act on the unit (storystart.py, autoplan.py). A subtask of yours sits under its story.
The story's row is yours, the family read's (search.family(): someone else's, grey with whose it is), or one made from
the subtask's parent field (stub()), when the story was not read. Under it come your subtasks, then its other
subtasks, a teammate's or nobody's: listed only, PR Watch starts nothing on them and writes nothing to them, but
the nobody's of a story nobody has worked on, which triage.py sorts and assigns to you when they are yours.
What may start (opened()), plain rules (the maintainer, 2026-10-15: "basically any ticket in my tickets should list
all it's subtasks, even if the're not mine, but implement only mine"): a story of yours starts its open subtasks of
yours, one at a time; a ticket of yours with no subtasks at all starts as itself; a story with subtasks, none of them
yours and open, starts nothing ("No subtask of yours"); a story someone else has starts nothing, even your subtask of
it ("Story is Ana Lopes's"): it is theirs (held()). A story in testing with a tester is still yours: the read has it
among your rows (testing.py)."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import search  # noqa: E402


def stub(sub: dict) -> dict:
    """The story's row made from subtask `sub`'s parent field, when the read has none: its key, title and link."""
    parent = sub["parent"]
    site = sub["url"].rsplit("/browse/", 1)[0]
    return {"key": parent["key"], "title": parent.get("title") or "", "url": f"{site}/browse/{parent['key']}",
            "status": "", "category": "", "type": "", "subtask": False, "priority": "", "parent": None,
            "points": None, "sprint": None, "past": None, "blockedBy": [], "assignee": "", "stub": True}


def units(read: dict) -> list:
    """[(head, yours, theirs)], one per story of your subtasks and per other ticket of yours, in rank order (where
    its first row of yours is): head, the story's row (yours, the family read's, or stub()) or the ticket's own;
    yours, your subtasks of it, in rank order; theirs, its other subtasks the family read has, in rank order."""
    rows = read.get("rows") or []
    mine = {one["key"] for one in rows}
    others = [one for one in read.get("family") or [] if one["key"] not in mine]   # a kept family may be older
    found = {one["key"]: one for one in others}
    found.update({one["key"]: one for one in rows})
    heads, subs = [], {}
    for row in rows:
        head = search.story(row) or row["key"]
        if head not in subs:
            heads.append(head)
            subs[head] = []
        if search.story(row):
            subs[head].append(row)
    theirs = {}
    for row in others:
        if search.story(row) in subs:
            theirs.setdefault(search.story(row), []).append(row)
    return [(found.get(head) or stub(subs[head][0]), subs[head], theirs.get(head) or []) for head in heads]


NONE_OF_YOURS = "No subtask of yours"                  # a story with subtasks, none of them yours and open
NOT_READ = "Story not read from Jira yet"              # a story the family read does not have: nothing starts
UNREAD = "Its subtasks not read from Jira yet"         # its family search failed: a ticket may have subtasks


def whose(read: dict, head: dict) -> str:
    """"" for a ticket of yours; else whose it is, the row's words: "Story is Ana Lopes's", "Story is nobody's", or
    NOT_READ for one the read does not have (stub())."""
    if head["key"] in {row["key"] for row in read.get("rows") or []}:
        return ""
    if head.get("stub"):
        return NOT_READ
    return f"Story is {head['assignee']}'s" if head.get("assignee") else "Story is nobody's"


def foreign(read: dict) -> set:
    """The keys of the stories that are not yours (whose()): PR Watch writes nothing to them or their subtasks."""
    return {head["key"] for head, _, _ in units(read) if whose(read, head)}


def held(read: dict) -> dict:
    """{key: why} of the units that start nothing: a story someone else has (whose()), one with subtasks, none of
    them yours and open (NONE_OF_YOURS), and a ticket of yours with no subtask known whose family search failed last
    (the read's "familyUnread"; UNREAD: it may have some); the Done ones left out. In rank order."""
    found, unread = {}, set(read.get("familyUnread") or [])
    for head, yours, theirs in units(read):
        other = whose(read, head)
        if other:
            if search.not_done(yours):
                found[head["key"]] = other
        elif not search.done(head) and not search.not_done(yours) and (yours or theirs):
            found[head["key"]] = NONE_OF_YOURS
        elif not search.done(head) and not yours and head["key"] in unread:
            found[head["key"]] = UNREAD
    return found


def listed(read: dict) -> list:
    """[(head, your subtasks of it not done)] of the units with a ticket of yours not done: a ticket of yours not done,
    a story with a subtask of yours not done, whoever's. Your own session may take any (mysession.py). In rank
    order."""
    mine, shown = {row["key"] for row in read.get("rows") or []}, []
    for head, yours, _ in units(read):
        left = search.not_done(yours)
        if left or (head["key"] in mine and not search.done(head)):
            shown.append((head, left))
    return shown


def opened(read: dict) -> list:
    """[(head, your subtasks of it not done)] of the units PR Watch may start on, of listed(): a story of yours with
    a subtask of yours not done, and a ticket of yours with no subtasks at all ((head, []): it starts as itself);
    never one of held(). In rank order."""
    stopped = held(read)
    return [(head, left) for head, left in listed(read) if head["key"] not in stopped and not whose(read, head)]


def of(read: dict, key: str, among: Callable[[dict], list] = opened) -> tuple:
    """(head, your subtasks of it not done) of the unit `key` heads, from opened() (or `among`); (None, []) when it
    heads none."""
    return next(((head, left) for head, left in among(read) if head["key"] == key), (None, []))
