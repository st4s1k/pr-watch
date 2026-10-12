"""A story and its subtasks, one unit of My tickets: view.py draws it as the story's row with the subtasks under it,
and Start and Plan act on the story (storystart.py, autoplan.py). A subtask of yours sits under its story. The story's
row is yours, the family read's (search.family(): someone else's, grey with whose it is), or one made from the
subtask's parent field (stub()), for a Done subtask whose story was not read. Under the story come your subtasks, then
its other subtasks, someone else's: PR Watch skips them. A ticket of yours with no subtask of yours is a unit of its
own."""
from __future__ import annotations

import sys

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


def opened(read: dict) -> list:
    """[(head, your subtasks of it not done)] of the units something may start on: a ticket of yours not done, a
    story with a subtask of yours not done. A story of yours whose subtasks of yours are all done is built as itself,
    as one with none. In rank order."""
    mine, shown = {row["key"] for row in read.get("rows") or []}, []
    for head, yours, _ in units(read):
        left = search.not_done(yours)
        if left or (head["key"] in mine and not search.done(head)):
            shown.append((head, left))
    return shown


def of(read: dict, key: str) -> tuple:
    """(head, your subtasks of it not done) of the unit `key` heads, from opened(); (None, []) when it heads none."""
    return next(((head, left) for head, left in opened(read) if head["key"] == key), (None, []))
