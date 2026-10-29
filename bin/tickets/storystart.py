"""Start and Resume on a story: its one PR Watch session takes its subtasks of yours one at a time. A subtask's row has
no Start of its own; the story's row has it (buttons()). Start on a story (start()) asks start.start() for each of its
To Do subtasks of yours (and each one left at its plan with no session, once what it needs is done: stalled.py), what each needs first (triage.py), then blockers, then Jira's rank (order.py): the first that nobody is on starts the story's
session, the others wait for its PR, as before (start.py, subtasks.py). Resume goes first: a session of the story's
that ended, or could not start, on a subtask still open starts again; refused, nothing else starts. A ticket of yours
with no subtasks at all starts as itself; a story with subtasks, none of them yours and open, or a story someone else
has, starts nothing: its row has no Start (family.held()). My tickets' Plan starts a story the same way, on the
subtasks it may take (autoplan.py), and resumes only once a session that ended by itself (autoplan.py); any other is
yours to Resume."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import (door, family, order, own, read, search, stalled, start as single, starts, triage, who,  # noqa: E402
                     work)

AGAIN = {"ended": "Resume", "failed": "Start"}         # the story's session on a subtask still open: its button


def again(held: dict, left: list, story: str = "") -> str:
    """The subtask whose session of the story's ended while it is still open, or could not start while it is still To
    Do or while it moved to the repo your user named (single.moving()); "" for none. A session kept under the story's
    own key (`story`) that ended resumes as the story, whatever its subtasks are doing."""
    if story and held.get("key") == story and held.get("state") == "ended":
        return story
    row = next((one for one in left if one["key"] == held.get("key")), None)
    if not row or held.get("state") not in AGAIN:
        return ""
    resumes = held["state"] == "ended" or single.moving(held)
    return row["key"] if resumes or row.get("category") == search.TODO else ""


def todo(held: dict, left: list, worked: set) -> list:
    """The keys of the To Do subtasks in `left` that no session of PR Watch's had, holds or waits for."""
    waiting = set(held.get("waiting") or [])
    return [row["key"] for row in left if row.get("category") == search.TODO and row["key"] != held.get("key")
            and row["key"] not in waiting and row["key"] not in worked]


def restartable(state_dir: str, kept: dict, found: dict, story: str, record: dict) -> bool:
    """Whether a subtask left at its plan with no session has nothing to wait for and nobody on it, and the story's
    session does not hold its ticket (stalled.ready())."""
    if record.get("key") and starts.holds(record, work.record(state_dir, record["key"])):
        return False
    return any(not who.first(found, key, story) for key in stalled.ready(state_dir, kept, story, record))


def buttons(state_dir: str, kept: dict, found: dict) -> dict:
    """{story: its row's button or None} of each story with a subtask of yours open: Resume (Start for one that could
    not start) on the session that ended on one of them (again()); else Start while one of todo() has nobody on it,
    nor on the story by its claim, session or WORK.md (who.FROM_STORY), or while a subtask left at its plan with no
    session has nothing left to wait for (stalled.ready()). A unit that starts nothing (family.held()) has
    none here, and the view gives it none. kept: the Jira read (read.kept()); found: who.facts()."""
    held, worked, shown = starts.kept(state_dir), work.worked(state_dir), {}
    for head, left in family.opened(kept):
        if not left:
            continue
        story, record = head["key"], held.get(head["key"]) or {}
        if again(record, left, story):
            shown[story] = own.button(AGAIN[record["state"]], own.START)
        elif any(not who.first(found, key, story) for key in todo(record, left, worked)):
            shown[story] = own.button("Start", own.START)
        elif restartable(state_dir, kept, found, story, record):
            shown[story] = own.button("Start", own.START)
        else:
            shown[story] = None
    return shown


def start(host: Host, state_dir: str, on: Callable[[dict], dict], acts: single.Acts, key: str, auto: str = "",
          only: list | None = None, full: bool | None = None, version: object = None) -> tuple:
    """Start (or Resume) on story `key`: (200, {"ok": True}) once one of its subtasks started or waits, else the first
    refusal, (4xx, {"ok": False, "message"}). A subtask's key stands for its story. auto: as start.start()'s (Plan's
    start resumes nothing); only: the subtasks Plan may take (None: every one of todo()); full: the dialog's
    choice (start.start()'s), given to each start. version: the one the page read for the row `key`: checked once, for
    the press (door.stale()), before any start."""
    if door.stale(state_dir, key, version, "Start"):
        return 409, single.no(door.STALE)
    kept = read.kept(state_dir)
    rows = kept.get("rows") or []
    mine = next((row for row in rows if row.get("key") == key), None)
    story = (search.story(mine) if mine else None) or key
    _, left = family.of(kept, story)
    why = family.held(kept).get(story)
    if why:
        return 409, single.no(why)                        # someone else's story, or none of its subtasks yours
    if not left:
        return single.start(host, state_dir, on, acts, key, auto, full)   # a ticket with no subtasks: as itself
    held = starts.kept(state_dir).get(story) or {}
    first = "" if auto else again(held, left, story)
    if first:
        status, said = single.start(host, state_dir, on, acts, first, auto, full)
        if status != 200:
            return status, said
    fresh = [key for key in [*stalled.ready(state_dir, kept, story, held), *todo(held, left, work.worked(state_dir))]
             if only is None or key in only]
    answers = [single.start(host, state_dir, on, acts, one, auto, full) for one in order.ordered(fresh, rows, triage.after(state_dir))]
    if first:
        return 200, {"ok": True}
    if not answers and held.get("state") in starts.RUNNING:
        return 409, single.no(f"PR Watch's session is on {story} already")
    if not answers:
        return 409, single.no(f"{story} has no subtask of yours to start")
    return next((answer for answer in answers if answer[0] == 200), answers[0])
