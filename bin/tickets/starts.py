"""PR Watch's own sessions on your tickets (Start on My tickets), one per story: <state_dir>/tickets/starts.json,
written whole under its lock, {STORY: {"key": the ticket it works on, "title", "repo", "why": why this repo, "state",
"at", ...}}. A ticket that is no subtask is its own story. The states: "starting" (Start was pressed, its process
makes the worktree and the window), "started" (its session runs: "session", "name", "tmux", "where", "kind", "model",
"effort"), "failed" (it could not start: "error"), "ended" (its window ended: "error" says how). "moved": what the
one Jira move did once its session ran, in words (before Jira moves: now moves.json, move.py). Build it adds "build" (when it was told), and
"builtFor" when it was for a subtask's plan of a story built as itself. "sprint": the active sprint the ticket was in at
its start (left.py: out of it, it stops before the push). "waiting": the story's other subtasks you pressed Start on (or
My tickets' Plan put there), while this one holds the story (holds()); "after": the subtask the session took this one
after (subtasks.py). "auto": "plan" when My tickets' Plan started it, not your Start (autoplan.py), and "byPlan" the
waiting ones Plan put there; "prSeen": when its PR was first seen, and
"reviewersAsked" whom Ask for reviewers asked at the check after ([] for nobody: reviewers.py, bin/reviewask/). "subtasks": a
story built as itself, the keys of its subtasks its guard took at the launch (bin/ticketstart.py): its session reports
their steps and questions under their own keys (holding()); "theirs": those that were not yours when it first began
on them (an infra owner's, say), kept across Resumes: before the push their assignee is not asked, the story's is
(left.py). "from": while a start moves the session to the repo your
user named, the old session's {repo, tmux, where, session}, which that start ends (repomove.py). The state machine
(states.py) sees the state of each story's session.
A part, PR Watch's session in another watched repo the story's plan names (parts.py), has a record of its own under
"<STORY>@<repo>" (unit()): "part" True, "change" (its part of the work), "first" ({repo, name} of the story's
session), "since" (when it was first claimed: its PR is one opened after). kept() leaves the parts out, so each loop
over the stories stays as it is; every() and parts() have them."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from tickets import fields, states  # noqa: E402

FILE = "starts.json"
RUNNING = ("starting", "started")                      # a start that holds its story: no second one
PART = "@"                                             # "<STORY>@<repo>": a part's record (parts.py)


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def unit(story: str, repo: str) -> str:
    """A part's key in the file: "ABC-1@web"."""
    return f"{story}{PART}{repo}"


def split(key: str) -> tuple:
    """(story, repo) of a part's key; (story, None) of a story's."""
    story, _, repo = key.partition(PART)
    return story, repo or None


def every(state_dir: str) -> dict:
    """{STORY or "<STORY>@<repo>": record} as kept, the parts too; {} before the first start."""
    return files.read_json(path(state_dir))


def kept(state_dir: str) -> dict:
    """{STORY: record} as kept, the stories only (no part), {} before the first start."""
    return {key: record for key, record in every(state_dir).items() if PART not in key}


def parts(state_dir: str, story: str) -> dict:
    """{repo: record} of the story's parts."""
    return {split(key)[1]: record for key, record in every(state_dir).items()
            if PART in key and split(key)[0] == story}


def working_in(state_dir: str, repo: str) -> list:
    """The stories whose session (or part) starts or runs in that repo now (RUNNING): in worktrees of PR Watch's clone
    of it."""
    return sorted(split(key)[0] for key, record in every(state_dir).items()
                  if isinstance(record, dict) and record.get("repo") == repo and record.get("state") in RUNNING)


def drafted(said: dict) -> bool:
    """True once the ticket's PR is open (said: work.record() of the ticket, at step "pr" and not stopped)."""
    return said.get("step") == "pr" and not said.get("stopped")


def holds(record: dict, said: dict) -> bool:
    """True while the story's record keeps its other subtasks waiting: its session starts or runs, or its ticket's
    draft PR is open (drafted())."""
    return record.get("state") in RUNNING or drafted(said)


def of(state_dir: str, key: str, story: str | None = None) -> tuple:
    """(story, record) of PR Watch's session on ticket `key` (story: its story, None for a ticket that is its own),
    or (story, None) when none works on it."""
    held = story or key
    record = kept(state_dir).get(held)
    return held, record if record and record.get("key") == key else None


def holding(state_dir: str, key: str, story: str | None = None) -> tuple:
    """(story, record) of PR Watch's session that ticket `key`'s steps and questions belong to (story: its story, None
    for a ticket that is its own): the session on `key` itself (of()), else its story's while built as itself, else the
    story built as itself that lists `key` in its "subtasks"; (story or key, None) with none. A session on another
    subtask is not it."""
    data = kept(state_dir)
    for held in (key, story):
        record = data.get(held) if held else None
        if isinstance(record, dict) and record.get("key") in (key, held):
            return held, record
    return next(((held, record) for held, record in data.items()
                 if isinstance(record, dict) and key in (record.get("subtasks") or [])), (story or key, None))


def owner(slot: str, record: dict | None) -> str:
    """The key the state machine keeps a record's SESSION under: a part's slot as it is, else the ticket the record
    works on (a subtask's own key, a story's own), the slot when the record has none."""
    return slot if PART in slot else (record or {}).get("key") or slot


def claim(state_dir: str, story: str, record: dict) -> dict | None:
    """The story's start, claimed once: `record` kept when none of the story runs (RUNNING), and returned; else None,
    the record that holds it stays. The state machine sees it under owner(): a click's own move is kept already by
    the door (door.click()), so this one is the same state, no move."""
    where = path(state_dir)
    with files.locked(where):
        data = files.read_json(where)
        if (data.get(story) or {}).get("state") in RUNNING:
            return None
        files.write_json(where, {**data, story: record})
    states.seen(state_dir, states.SESSION, owner(story, record), states.session_state(record), states.BY_APP)
    return record


def settle(state_dir: str, story: str, was: dict, value: dict | None) -> bool:
    """The story's record set to `value` (None: none) while it is still `was`; True when it was. A value on another
    ticket than `was` (the story's session goes to its next subtask) ends the session of `was`'s ticket."""
    where = path(state_dir)
    with files.locked(where):
        data = files.read_json(where)
        if data.get(story) != was:
            return False
        data.pop(story, None)
        files.write_json(where, {**data, **({story: value} if value else {})})
    before, now = owner(story, was), owner(story, value)
    if value is None:
        states.seen(state_dir, states.SESSION, before, None, states.BY_APP)
        return True
    if before != now and states.session_state(was) in ("starting", "running"):
        why = f"the story's session takes {now}"
        states.seen(state_dir, states.SESSION, before, "ended", states.BY_APP, why=why)
        if states.step_entry(state_dir, before).get("state") == "plan":   # its plan stays; it waits for that subtask
            states.seen(state_dir, states.STEP, before, "waits", states.BY_APP, why=why, extra={"waitsFor": now})
    states.seen(state_dir, states.SESSION, now, states.session_state(value), states.BY_APP)
    return True
