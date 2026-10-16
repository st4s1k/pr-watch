"""A ticket PR Watch's own session works on (Start on My tickets): its folder <state_dir>/tickets/<KEY>/. The session
reports there with two commands (bin/ticketctl.py: pr-watch-ctl.sh step and ask), kept in session.json: {"step",
"stepAt", "question", "askedAt"}; a new step clears the question, which it asked before it moved on, but not one asked
before its session's start (starts.py's "at"): a session started again never heard it, and it still waits for you.
Your answer on the ticket's card (answer.py) takes the question's place: "asked" (the question), "answer", "answeredAt",
and "answerHeld" while Claude Code holds it for your approval, until its next step or question. A ticket that left you
before the push (left.py) adds "stopped" (why) and "stoppedAt", until a next step. Its plan is plan.md
beside it (plan.py reads it for the row and the card). Its notes.md is the session's alone. A session that moves to
the repo your user named (repomove.py) starts over there: its plan, step and question go (moved()). A ticket you claimed
(claims.py), or a subtask of a story you claimed (its story from the kept Jira read), takes neither a step nor a
question: the session stops before its next step."""
from __future__ import annotations

import os
import sys
from datetime import datetime
from typing import Callable, Union

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from tickets import claims, fields, keys, plan, read, starts  # noqa: E402

RECORD = "session.json"
# where the session is, in order: "planned" says the plan is written and it waits for Build it
STEPS = ("read", "plan", "planned", "build", "test", "pr")
PUSH = "pr"                                            # the step before the push: the ticket must still be yours
Change = Union[dict, Callable[[dict], dict]]            # a record's change, or what gives it from the record kept
LONGEST = 500                                          # characters of a question: one question, not a report
# your answer to its question (answered()): none once the session takes a next step or asks again
ANSWERED = {"asked": None, "answer": None, "answeredAt": None, "answerHeld": None}


def folder(state_dir: str, key: str) -> str:
    """The ticket's folder; ValueError for a key that is no Jira key (it would name another folder)."""
    return os.path.join(state_dir, fields.FOLDER, keys.checked(key))


def worked(state_dir: str) -> set:
    """The keys of every ticket with a folder: PR Watch's session worked on it, or its start made one."""
    try:
        names = os.listdir(os.path.join(state_dir, fields.FOLDER))
    except OSError:
        return set()
    return {name for name in names if keys.KEY.fullmatch(name) and os.path.isdir(folder(state_dir, name))}


def step(state_dir: str, key: str, name: str, at: datetime) -> dict:
    """The session starts step `name`: kept with its time; a question this run of it asked goes (it moved on), so
    does a stop. A question asked before the run's start stays: it waits for your answer. Claimed when you claimed the
    ticket."""
    if name not in STEPS:
        raise ValueError(f"{name!r} is no step: one of {', '.join(STEPS)}")
    since = run_start(state_dir, key)

    def change(kept: dict) -> dict:
        before = bool(since and kept.get("askedAt") and kept["askedAt"] < since)
        asked = {} if before else {"question": None, "askedAt": None}
        return {"step": name, "stepAt": at.strftime(clock.STAMP), **asked, "stopped": None, "stoppedAt": None,
                **ANSWERED}
    return _change(state_dir, key, change)


def run_start(state_dir: str, key: str) -> str | None:
    """When the run of PR Watch's session that reports on ticket `key` started, or Start was pressed for it while it
    starts (starts.holding()); None with none."""
    _, record = starts.holding(state_dir, key, read.story_of(state_dir, key))
    return record.get("at") if record and record.get("state") in starts.RUNNING else None


def ask(state_dir: str, key: str, question: str, at: datetime) -> dict:
    """The session asks you one question and waits: kept with its time, until its next step or your answer. Claimed
    when you claimed the ticket."""
    question = " ".join((question or "").split())
    if not question or len(question) > LONGEST:
        raise ValueError(f"a question is one line of 1 to {LONGEST} characters")
    return _change(state_dir, key, {"question": question, "askedAt": at.strftime(clock.STAMP), **ANSWERED})


def answered(state_dir: str, key: str, question: str, text: str, at: datetime, held: str = "") -> bool:
    """You answered `question` on the ticket's card, `text` told to its session (held: Claude Code's notice while it
    holds the message for your approval): kept in the question's place. False, nothing kept, when the session moved
    on meanwhile (a next step or another question)."""
    return _write(state_dir, key, {"question": None, "askedAt": None, "asked": question, "answer": text,
                                   "answeredAt": at.strftime(clock.STAMP), "answerHeld": held or None},
                  when=lambda kept: kept.get("question") == question) is not None


def stop(state_dir: str, key: str, why: str, at: datetime) -> dict:
    """The session stopped before the push: the ticket left you (left.py), `why` in the row's words. Kept with its
    time until its next step."""
    return _write(state_dir, key, {"stopped": why, "stoppedAt": at.strftime(clock.STAMP)})


def moved(state_dir: str, key: str) -> None:
    """Its session moves to another repo: plan.md goes (it was for the old repo), and so do its step, question, answer
    and stop. Its notes and your instructions stay."""
    _write(state_dir, key, {name: None for name in ("step", "stepAt", "question", "askedAt", "stopped", "stoppedAt",
                                                    *ANSWERED)})
    try:
        os.remove(os.path.join(folder(state_dir, key), plan.FILE))
    except FileNotFoundError:
        pass


def record(state_dir: str, key: str) -> dict:
    """{"step", "stepAt", "question", "askedAt", your answer (ANSWERED), "stopped", "stoppedAt"} as kept ({} before
    the first), and "plan": plan.read() of plan.md."""
    where = folder(state_dir, key)
    try:
        with open(os.path.join(where, plan.FILE), encoding="utf-8") as source:
            text = source.read()
    except (OSError, UnicodeDecodeError):
        text = ""
    return {**files.read_json(os.path.join(where, RECORD)), "plan": plan.read(text)}


def _change(state_dir: str, key: str, change: Change) -> dict:
    claims.hold(state_dir, key, read.story_of(state_dir, key))   # yours: nothing more of its session is kept
    return _write(state_dir, key, change)


def _write(state_dir: str, key: str, change: Change, when=lambda kept: True) -> dict | None:
    """The record with `change` (a None value drops its name; a function of the record kept gives it), kept when
    `when(the record kept)` holds, else None."""
    path = os.path.join(folder(state_dir, key), RECORD)
    with files.locked(path):
        kept = files.read_json(path)
        if not when(kept):
            return None
        change = change(kept) if callable(change) else change
        kept = {name: value for name, value in {**kept, **change}.items() if value is not None}
        files.write_json(path, kept)
    return kept
