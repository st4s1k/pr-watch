"""A ticket PR Watch's own session works on (Start on My tickets): its folder <state_dir>/tickets/<KEY>/. The session
reports there with three commands (bin/ticketctl.py: pr-watch-ctl.sh step, ask and unask), kept in session.json:
{"step", "stepAt", "question", "askedAt"}; a step leaves an open question as it is: it waits for your answer, or for
the session to take it back (unask(), with why, one line in actions.log) once it was answered elsewhere.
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
from core import clock, files, log  # noqa: E402
from tickets import claims, fields, keys, plan, read  # noqa: E402

RECORD = "session.json"
# where the session is, in order: "planned" says the plan is written and it waits for Build it
STEPS = ("read", "plan", "planned", "build", "test", "pr", "done")
DONE = "done"                                          # after the merge: the delivery is finished (finish.py)
PUSH = "pr"                                            # the step before the push: the ticket must still be yours
Change = Union[dict, Callable[[dict], dict]]            # a record's change, or what gives it from the record kept
LONGEST = 500                                          # characters of a question: one question, not a report
# your answer to its question (answered()): none once the session takes a next step or asks again
ANSWERED = {"asked": None, "answer": None, "answeredAt": None, "answerHeld": None, "unsent": None, "round": None}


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


def checked(name: str) -> str:
    """The step's name; ValueError for one that is no step."""
    if name not in STEPS:
        raise ValueError(f"{name!r} is no step: one of {', '.join(STEPS)}")
    return name


def asked(question: str) -> str:
    """The question as one line; ValueError for one that is no line of 1 to LONGEST characters."""
    question = " ".join((question or "").split())
    if not question or len(question) > LONGEST:
        raise ValueError(f"a question is one line of 1 to {LONGEST} characters")
    return question


def round_of(questions: list) -> tuple:
    """(the round as one line, its questions) for a list of {"question", "recommended", "why"}: each question a line
    (asked()), its recommended answer and why optional lines; ValueError for an empty list or a part that breaks it."""
    if not questions:
        raise ValueError("a round has at least one question")
    kept = [{"question": asked(one.get("question")), "recommended": " ".join((one.get("recommended") or "").split()),
             "why": " ".join((one.get("why") or "").split())} for one in questions]
    text = kept[0]["question"] if len(kept) == 1 else " ".join(f"{n}. {one['question']}" for n, one in enumerate(kept, 1))
    return text, kept


def step(state_dir: str, key: str, name: str, at: datetime) -> dict:
    """The session starts step `name`: kept with its time; a stop and your answer go (it moved on), an open question
    stays: it waits for your answer or unask(). Claimed when you claimed the ticket."""
    checked(name)
    return _change(state_dir, key, {"step": name, "stepAt": at.strftime(clock.STAMP), "stopped": None,
                                    "stoppedAt": None, **ANSWERED})


def ask(state_dir: str, key: str, question: Union[str, list], at: datetime) -> dict:
    """The session asks you its question and waits: kept with its time, until your answer or its unask(). A list is
    one round of questions (round_of()): "question" holds them as one line, "questions" each with its recommended
    answer. Claimed when you claimed the ticket."""
    text, parts = round_of(question) if isinstance(question, list) else (asked(question), None)
    return _change(state_dir, key, {"question": text, "questions": parts, "marks": None,
                                    "askedAt": at.strftime(clock.STAMP), **ANSWERED})


def unask(state_dir: str, key: str, why: str, at: datetime) -> dict:
    """The session takes back its open question, answered elsewhere: it goes from the card, and actions.log says
    "<KEY> took back its question: <why>". ValueError with no open question or no why. Claimed when you claimed the
    ticket."""
    why = " ".join((why or "").split())
    if not why or len(why) > LONGEST:
        raise ValueError(f"why is one line of 1 to {LONGEST} characters")
    hold(state_dir, key)
    kept = _write(state_dir, key, {"question": None, "questions": None, "marks": None, "askedAt": None},
                  when=lambda kept: bool(kept.get("question")))
    if kept is None:
        raise ValueError(f"{key} has no open question to take back")
    log.log_action(state_dir, f"{key} took back its question: {why}")
    return kept


def answered(state_dir: str, key: str, question: str, text: str, at: datetime, held: str = "",
             round: list | None = None) -> bool:
    """You answered `question` on the ticket's card, `text` told to its session (held: Claude Code's notice while it
    holds the message for your approval; round: [{"question", "answer", "accepted"}] of an answered round of
    questions): kept in the question's place. False, nothing kept, when the session moved on meanwhile (another
    question, or it took it back)."""
    return _write(state_dir, key, {"question": None, "questions": None, "marks": None, "askedAt": None,
                                   "asked": question, "answer": text, "answeredAt": at.strftime(clock.STAMP),
                                   "answerHeld": held or None, "unsent": None, "round": round},
                  when=lambda kept: kept.get("question") == question) is not None


def keep_marks(state_dir: str, key: str, question: str, marks: list) -> bool:
    """The answers set so far on the round `question` asks (answerround.py): one entry per question, None or
    {"text", "accepted"}. False, nothing kept, when it asks another question meanwhile."""
    return _write(state_dir, key, {"marks": marks}, when=lambda kept: kept.get("question") == question) is not None


def unsent(state_dir: str, key: str, question: str, text: str) -> bool:
    """Your answer to `question` that did not reach the session: kept, so the card's box holds it till it arrives
    (answered() drops it, and so does a new question). False when it asks another question meanwhile."""
    return _write(state_dir, key, {"unsent": {"question": question, "text": text}},
                  when=lambda kept: kept.get("question") == question) is not None


def stop(state_dir: str, key: str, why: str, at: datetime) -> dict:
    """The session stopped before the push: the ticket left you (left.py), `why` in the row's words. Kept with its
    time until its next step."""
    return _write(state_dir, key, {"stopped": why, "stoppedAt": at.strftime(clock.STAMP)}) or {}


def mark(state_dir: str, key: str, **marks) -> dict:
    """Marks of the ticket's own, kept beside its step: "prSeen" and "reviewersAsked" (reviewers.py), until its session
    moves to another repo (moved())."""
    return _write(state_dir, key, marks) or {}


def moved(state_dir: str, key: str) -> None:
    """Its session moves to another repo: plan.md goes (it was for the old repo), and so do its step, question, answer
    and stop. Its notes and your instructions stay."""
    _write(state_dir, key, {name: None for name in ("step", "stepAt", "question", "questions", "marks", "askedAt", "stopped", "stoppedAt",
                                                    "prSeen", "reviewersAsked", *ANSWERED)})
    try:
        os.remove(os.path.join(folder(state_dir, key), plan.FILE))
    except FileNotFoundError:
        pass


def record(state_dir: str, key: str) -> dict:
    """{"step", "stepAt", "question", "questions" (a round: each with its recommended answer), "marks" (the answers
    set so far on it), "askedAt", your answer (ANSWERED, "round": the answers of a round), "stopped", "stoppedAt",
    "prSeen", "reviewersAsked"} as kept ({} before the first), and "plan": plan.read() of plan.md."""
    where = folder(state_dir, key)
    try:
        with open(os.path.join(where, plan.FILE), encoding="utf-8") as source:
            text = source.read()
    except (OSError, UnicodeDecodeError):
        text = ""
    return {**files.read_json(os.path.join(where, RECORD)), "plan": plan.read(text)}


def _change(state_dir: str, key: str, change: Change) -> dict:
    hold(state_dir, key)
    return _write(state_dir, key, change) or {}


def hold(state_dir: str, key: str) -> None:
    """Claimed for a ticket you claimed (claims.hold()): nothing more of its session is kept."""
    claims.hold(state_dir, key, read.story_of(state_dir, key))   # yours: nothing more of its session is kept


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
