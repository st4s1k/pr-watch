"""A ticket PR Watch's own session works on (Start on My tickets): its folder <state_dir>/tickets/<KEY>/. The session
reports there with two commands (bin/ticketctl.py: pr-watch-ctl.sh step and ask), kept in session.json: {"step",
"stepAt", "question", "askedAt"}; a new step clears the question, which it asked before it moved on. A ticket that
left you before the push (left.py) adds "stopped" (why) and "stoppedAt", until a next step. Its plan is plan.md
beside it (plan.py reads it for the row and the card). Its notes.md is the session's alone. A ticket you claimed
(claims.py), or a subtask of a story you claimed (its story from the kept Jira read), takes neither a step nor a
question: the session stops before its next step."""
from __future__ import annotations

import os
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from tickets import claims, fields, keys, plan, read  # noqa: E402

RECORD = "session.json"
# where the session is, in order: "planned" says the plan is written and it waits for Build it
STEPS = ("read", "plan", "planned", "build", "test", "pr")
PUSH = "pr"                                            # the step before the push: the ticket must still be yours
LONGEST = 500                                          # characters of a question: one question, not a report


def folder(state_dir: str, key: str) -> str:
    """The ticket's folder; ValueError for a key that is no Jira key (it would name another folder)."""
    return os.path.join(state_dir, fields.FOLDER, keys.checked(key))


def step(state_dir: str, key: str, name: str, at: datetime) -> dict:
    """The session starts step `name`: kept with its time; a question it asked before goes (it moved on), so does a
    stop. Claimed when you claimed the ticket."""
    if name not in STEPS:
        raise ValueError(f"{name!r} is no step: one of {', '.join(STEPS)}")
    return _change(state_dir, key, {"step": name, "stepAt": at.strftime(clock.STAMP), "question": None,
                                    "askedAt": None, "stopped": None, "stoppedAt": None})


def ask(state_dir: str, key: str, question: str, at: datetime) -> dict:
    """The session asks you one question and waits: kept with its time, until its next step or your answer. Claimed
    when you claimed the ticket."""
    question = " ".join((question or "").split())
    if not question or len(question) > LONGEST:
        raise ValueError(f"a question is one line of 1 to {LONGEST} characters")
    return _change(state_dir, key, {"question": question, "askedAt": at.strftime(clock.STAMP)})


def stop(state_dir: str, key: str, why: str, at: datetime) -> dict:
    """The session stopped before the push: the ticket left you (left.py), `why` in the row's words. Kept with its
    time until its next step."""
    return _write(state_dir, key, {"stopped": why, "stoppedAt": at.strftime(clock.STAMP)})


def record(state_dir: str, key: str) -> dict:
    """{"step", "stepAt", "question", "askedAt", "stopped", "stoppedAt"} as kept ({} before the first), and "plan": plan.read() of plan.md."""
    where = folder(state_dir, key)
    try:
        with open(os.path.join(where, plan.FILE), encoding="utf-8") as source:
            text = source.read()
    except (OSError, UnicodeDecodeError):
        text = ""
    return {**files.read_json(os.path.join(where, RECORD)), "plan": plan.read(text)}


def _change(state_dir: str, key: str, change: dict) -> dict:
    claims.hold(state_dir, key, read.story_of(state_dir, key))   # yours: nothing more of its session is kept
    return _write(state_dir, key, change)


def _write(state_dir: str, key: str, change: dict) -> dict:
    path = os.path.join(folder(state_dir, key), RECORD)
    with files.locked(path):
        kept = {**files.read_json(path), **change}
        kept = {name: value for name, value in kept.items() if value is not None}
        files.write_json(path, kept)
    return kept
