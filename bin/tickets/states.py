"""A ticket's states, the tables of step 1 of the ticket state machine (core/statemachine.py): SESSION, a ticket's
session, kept under its own key, a story's or a subtask's (starting, running, stopped, ended), and STEP, each ticket's step (read to done, with the ones PR Watch's code
sets: finishing, left, over). The kept state of both is <state_dir>/tickets/states.json, with a version per key and
the last moves of each (statemachine.MOVES). Step 2: decide() takes the session's step words and asks through the table (a word with no row is refused with one line,
Refused, and logged "refused"). Step 3: the clicks Start, Resume, Stop and Build it are moves by you (door.click()); every other move is log-only: seen() keeps a state and logs the move to
state-machine.log; a move the table has no row for is logged "would refuse" and kept. shadow.py reads the states from
today's files (starts.json, session.json, finish.json, claims.json)."""
from __future__ import annotations

import os
import sys
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, log, statemachine  # noqa: E402
from core.statemachine import CHECK, LONG, Row, Table  # noqa: E402
from tickets import fields  # noqa: E402

FILE = "states.json"
BY_APP, BY_SESSION, BY_YOU = "app", "session", "you"   # who sends a move (CHECK: a fact read at a check)
WORKING = ("read", "plan", "planned", "build", "test", "pr")   # the steps a ticket leaves for "left" and returns to
FINISHED = ("finishing", "done")                       # the steps after the last PR step
SHOWN = (*WORKING, "waits", *FINISHED)                # the steps a story's card says (storywork.kept_step())
ASKS = (*WORKING, "finishing")                         # the steps the session may ask its question in
UNASKS = (None, *ASKS, "done", "left", "over")         # and take it back in: any state, never refused
REFUSED = "{key} is in {state}: {word} is not a step from there"
FIRST = "{key} has no step yet: {word} is not a first step"
NO_ASK = "{key} is in {state}: ask is not a word from there"
NO_ASK_YET = "{key} has no step yet: ask is not a word from there"
FROM_START = {"starting": "starting", "started": "running", "failed": "stopped", "ended": "ended"}   # starts.json

SESSION = Table(
    "session",
    [Row((None,), "starting", (BY_APP, BY_YOU), "Start, or Plan"),
     Row(("starting",), "running", (BY_APP, CHECK), "its session runs"),
     Row(("starting",), "stopped", (BY_APP, CHECK), "could not start"),
     Row(("starting",), "ended", (BY_APP, BY_YOU, CHECK), "Stop"),
     Row(("running",), "ended", (BY_APP, BY_YOU, CHECK), "it ended, Stop, or its PR merged"),
     Row(("running",), "starting", (BY_APP,), "repo"),
     Row(("stopped",), "starting", (BY_YOU, BY_APP), "Resume, Start again, or Plan"),
     Row(("ended",), "starting", (BY_YOU, BY_APP), "Resume")],
    {"starting": ("app", "app"), "running": ("the story's session", "session"), "stopped": ("you · Resume", "stopped"),
     "ended": ("you · Resume", "stopped")},
    limits={"starting": 10, "running": LONG, "stopped": LONG})

STEP = Table(
    "step",
    [Row((None,), "read", (BY_SESSION,)),
     Row((None,), "plan", (BY_SESSION,)),
     Row(("read",), "plan", (BY_SESSION,)),
     Row(("plan",), "planned", (BY_SESSION,), "written"),
     Row(("planned",), "plan", (BY_SESSION,), "changes"),
     Row(("plan",), "waits", (BY_APP,), "it took a subtask"),
     Row(("waits",), "plan", (BY_SESSION, CHECK), "its PR opens"),
     Row(("planned",), "build", (BY_SESSION, BY_YOU), "Build it"),
     Row(("build",), "planned", (BY_APP,), "its session did not get Build it", drawn=False),
     Row(("build",), "test", (BY_SESSION,)),
     Row(("test",), "build", (BY_SESSION,)),
     Row(("test",), "pr", (BY_SESSION,), "push, if still yours (the PR opens)"),
     Row(("pr",), "build", (BY_SESSION,), "the PR needs a change"),
     Row(("pr",), "finishing", (CHECK, BY_SESSION), "its PR merged, or the session said done"),
     Row(("finishing",), "done", (BY_SESSION,), "QA note, Jira move"),
     Row(("pr",), "over", (CHECK,), "PR closed"),
     Row(("finishing",), "over", (CHECK,), "not done in 2 h"),
     Row(("over",), "done", (BY_SESSION,), "finished late"),
     Row(("pr", "finishing", "over"), "done", (CHECK,), "every PR merged or closed, every subtask Done in Jira"),
     Row(WORKING, "left", (CHECK, BY_YOU), "reassigned, Done, out of sprint, or you claimed it"),
     Row(("waits",), "left", (CHECK, BY_YOU), "reassigned, Done, out of sprint, or you claimed it", drawn=False),
     *[Row(("left",), step, (CHECK, BY_YOU, BY_SESSION), "back on it") for step in WORKING]],
    {"read": ("plan session", "session"), "plan": ("plan session", "session"), "planned": ("you", "you"),
     "build": ("build session", "session"), "test": ("build session", "session"), "pr": ("its PR's sessions", "app"),
     "finishing": ("build session · delivery", "session"), "done": ("session ends after 30 min", "session"),
     "waits": ("the subtask it waits for", "session"), "left": ("you", "you"), "over": ("app · next subtask", "stopped")},
    {"read": "Reading", "plan": "Planning", "planned": "Plan ready", "waits": "Waits for a subtask", "build": "Building",
     "test": "Testing", "pr": "PR open", "finishing": "Finishing", "done": "Done", "left": "Not yours", "over": "Over"},
    {"ask": ASKS, "unask": UNASKS},
    limits={"read": 60, "plan": 60, "planned": LONG, "waits": LONG, "build": 75, "test": 60, "pr": LONG, "finishing": 120},
    truth={**{step: ("new", "indeterminate") for step in (*WORKING, "waits")},   # Jira's category while a step is kept
           "finishing": ("indeterminate", "done"), "done": ("indeterminate", "done")})


class Refused(ValueError):
    """The session's word has no row in STEP from where the ticket is: its text is the one line for the session."""


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def steps(state_dir: str) -> dict:
    """{KEY: the STEP entry kept in states.json} ({"state", "version", "at", "moves", and what a move was given}), {} before any."""
    return files.read_json(path(state_dir)).get(STEP.name) or {}


def step_entry(state_dir: str, key: str) -> dict:
    """The STEP entry kept for `key`, {} for none."""
    return steps(state_dir).get(key) or {}


def session_state(kept: dict) -> Optional[str]:
    """The SESSION state of a story's record in starts.json, or None for one with no known state."""
    return FROM_START.get(str((kept or {}).get("state")))


def derive_step(record: dict, entry: dict, claimed: bool, done: bool = False, waiting: bool = False) -> Optional[str]:
    """The STEP state today's files imply for one ticket: `record` is work.record() (its "step", "stopped"), `entry` its
    finish.json entry ({} with none; "delivered" once a story's subtasks are all Done in Jira and merged or over),
    `claimed` whether you claimed it or its story, `done` whether the kept read has it Done in Jira (a working step
    leaves; at "pr" it is done), `waiting` whether it waits for a subtask (its plan stays "plan"). None before any step or entry."""
    if not record.get("step") and not entry:
        return None
    step = record.get("step")
    owed = entry.get("merged") and not entry.get("over")   # the session still finishes the delivery after the merge
    if step == "done" or (entry.get("delivered") and not owed):
        return "done"
    if step in (None, "pr"):                           # at work again, the entry is of the PR before: not read then
        if entry.get("over"):
            return "over"
        if entry.get("merged"):
            return "finishing"
    if waiting and step == "plan" and not claimed:
        return "waits"
    if done and step == "pr":                          # Jira closed it: PR Watch's check moves it on, whoever said it
        return "done"
    return "left" if (claimed or record.get("stopped") or (done and step != "pr")) and step in WORKING else step


def seen(state_dir: str, table: Table, key: str, state: Optional[str], by: str, why: str = "",
         extra: Optional[dict] = None) -> None:
    """`key` is in `state` of `table`, as `by` says: the move logged and kept (statemachine.move(), with `extra`
    in the entry). A state of None
    means its record was reset (its session moved to another repo): the kept state goes. Never raises: a failure is
    one line in the log."""
    if state is not None:
        statemachine.seen(state_dir, table, key, state, by, why=why, extra=extra, path=path(state_dir))
        return
    try:
        statemachine.forget(path(state_dir), table, key)
    except Exception as failure:                       # a full disk, a broken file: the session goes on
        log.log_action(state_dir, f"{table.name} {key}: could not forget its state: {log.one_line(failure)}",
                       name=statemachine.LOG)


def decide(state_dir: str, key: str, word: str) -> dict:
    """The session says `word` (a step, or "ask" or "unask") for `key`: asked of STEP, kept when the table has a row,
    else Refused with one line and nothing kept."""
    if word == "done" and step_entry(state_dir, key).get("state") == "pr":   # no row pr → done: through finishing
        statemachine.move(state_dir, path(state_dir), STEP, key, "finishing", BY_SESSION, why="the session said done",
                          enforce=True)
    if word in STEP.flags:
        said = statemachine.flag(state_dir, path(state_dir), STEP, key, word, BY_SESSION)
        state = said["state"]
    else:
        said = statemachine.move(state_dir, path(state_dir), STEP, key, word, BY_SESSION, enforce=True)
        state = said["from"]
    if said["refused"]:
        line = ((NO_ASK if state else NO_ASK_YET) if word == "ask" else REFUSED if state else FIRST)
        raise Refused(line.format(key=key, state=state, word=word))
    return said
