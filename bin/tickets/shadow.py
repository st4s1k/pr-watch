"""The state machine's step 1 at work (states.py): each ticket's step and each ticket's session are read from today's
files and seen() logs the move. ticket() is the door's answer to one ticket, right after a write of work.py, claims.py
or left.py (after()); follow() is the check's look at all of them, so a file changed by hand or by another process is
logged too. Nothing here changes a file but states.json and state-machine.log, and its own part never raises."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import log, statemachine  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import claims, finish, read, starts, states, work  # noqa: E402


def _waiting(state_dir: str, key: str) -> bool:
    """Whether `key` waits for the subtask the story's session took (waitsFor) and that one has no PR yet."""
    kept = states.step_entry(state_dir, key)
    return kept.get("state") == "waits" and not finish.number(finish.kept(state_dir).get(kept.get("waitsFor")) or {})


def ticket(state_dir: str, key: str, by: str, done_keys: set | None = None) -> None:
    """Ticket `key`'s step, as its files say it now, seen by `by` ("session", "check" or "you"). `done_keys`: the
    tickets the kept read has Done in Jira (read.done_keys()), read here when not given. A move keeps the number of the
    PR the entry has ("pr") and a story's "delivered" PRs."""
    try:
        entry = finish.kept(state_dir).get(key) or {}
        done = key in (read.done_keys(state_dir) if done_keys is None else done_keys)
        said = states.derive_step(work.record(state_dir, key), entry,
                                  claims.claimed(state_dir, key, read.story_of(state_dir, key)), done,
                                  _waiting(state_dir, key))
        extra = {**({"pr": number} if (number := finish.number(entry)) else {}),
                 **({"delivered": entry["delivered"]} if entry.get("delivered") else {})}
        if said == "planned" and states.step_entry(state_dir, key).get("state") == "build":
            return                                     # Build it moved it (door.click()); the session's own "build" follows
        states.seen(state_dir, states.STEP, key, said, by, extra=extra)
    except Exception as failure:                       # a broken file: the session's own write already worked
        log.log_action(state_dir, f"step {key}: could not read its state: {log.one_line(failure)}",
                       name=statemachine.LOG)


def session(state_dir: str, key: str) -> None:
    """Ticket `key`'s session, as starts.json says it now (a record on `key` itself), seen as "check"; none known: as
    kept. The door's look before a click on a session (door.click())."""
    try:
        record = starts.of(state_dir, key, read.story_of(state_dir, key))[1]
        if state := states.session_state(record):
            states.seen(state_dir, states.SESSION, key, state, statemachine.CHECK)
    except Exception as failure:                       # a broken file: the click goes on from what is kept
        log.log_action(state_dir, f"session {key}: could not read its state: {log.one_line(failure)}",
                       name=statemachine.LOG)


def after(by: str, state_dir: str, key: str, call: Callable, *args):
    """call(*args), then ticket `key` seen by `by`, whether `call` returned or raised (left.check() keeps why a ticket
    stopped before it raises Left): the result is `call`'s."""
    try:
        return call(*args)
    finally:
        ticket(state_dir, key, by)


def follow(host: Host, state_dir: str) -> None:
    """After each check: every ticket with a folder or a finish entry, and every ticket's session (kept under its own
    key: owner()), seen as "check"; a story's entry from before step 3, kept under the story, is forgotten."""
    done = read.done_keys(state_dir)
    for key in sorted(work.worked(state_dir) | set(finish.kept(state_dir))):
        ticket(state_dir, key, statemachine.CHECK, done)
    for story, record in starts.kept(state_dir).items():
        if isinstance(record, dict):
            held = starts.owner(story, record)
            if held != story:
                states.seen(state_dir, states.SESSION, story, None, statemachine.CHECK)
            states.seen(state_dir, states.SESSION, held, states.session_state(record), statemachine.CHECK)
