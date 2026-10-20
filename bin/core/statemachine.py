"""A state machine's parts for any feature: a Table of moves (from, to, who may send it), the door move() that keeps a
state with a version under its file's lock and logs one line per move, and moves(), the table's moves one by one.
Step 1 of the ticket state machine is log-only (LOG_ONLY): a move the table has no row for, or one made on a stale
version, is logged "would refuse" and kept anyway. Step 2 enforces the words of the session (move(enforce=True) and
flag()): a refused one is logged "refused" and kept nowhere. The kept file is {table name: {key: {"state", "version",
"at"}}} ("state" is missing after a forget, or a flag said with no state); the log is LOG in the state folder, one
line per move: "<table> <key>: <from|none> → <to> by <by> v<n>[ · why the move would be refused][ · why it was made]",
a flag's "<table> <key>: <word> in <state|none> by <by> v<n>". The diagram of a table is core/statedraw.py's."""
from __future__ import annotations

import sys
from dataclasses import dataclass, field
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log  # noqa: E402

LOG = "state-machine.log"                              # in the state folder: one line per move
LOG_ONLY = True                                        # step 1: a move with no row is logged, never refused
CHECK = "check"                                        # the sender of a fact read at a check: any row takes it


@dataclass(frozen=True)
class Row:
    """One move the table has: from any state of `frm` (None: no state yet) to `to`, sent by one of `by`
    ("session", "app", "you", "check"); `words` label its arrow in the diagram."""
    frm: tuple
    to: str
    by: tuple = ()
    words: str = ""


@dataclass(frozen=True)
class Table:
    """The moves of one part (`name` keys its file entry); `owners`: {state: (the owner in words, its kind: "session",
    "app", "you", "github" or "stopped", which colours its box in the diagram)}; `labels`: {state: the name its box shows}
    where the state's own name is no label; `flags`: {word: the states it may be said in (None: no state yet)}, words
    that change no state but count a version (flag())."""
    name: str
    rows: list
    owners: dict = field(default_factory=dict)
    labels: dict = field(default_factory=dict)
    flags: dict = field(default_factory=dict)


def allowed(table: Table, frm: Optional[str], to: str, by: str) -> Optional[Row]:
    """The row that lets `by` move from `frm` to `to`, or None. A fact read at a check (CHECK) may send any row."""
    return next((row for row in table.rows
                 if frm in row.frm and row.to == to and (by == CHECK or by in row.by)), None)


def move(state_dir: str, path: str, table: Table, key: str, to: str, by: str, version: Optional[int] = None,
         why: str = "", enforce: bool = False) -> dict:
    """`key` moved to state `to` by `by`, under the lock of `path`, and one line logged. `version`: the one the sender
    read; a different one than kept is stale. The same state again changes nothing and logs nothing. Log-only (LOG_ONLY,
    unless `enforce`): a move that would be refused is logged so and kept anyway; enforced, it is logged "refused" and
    not kept. {"from", "to", "version" (the kept one), "refused"}."""
    keep = LOG_ONLY and not enforce
    with files.locked(path):
        data = files.read_json(path)
        kept = (data.get(table.name) or {}).get(key) or {}
        frm, was = kept.get("state"), kept.get("version") or 0
        if frm == to:
            return {"from": frm, "to": to, "version": was, "refused": False}
        problems = []
        if not allowed(table, frm, to, by):
            problems.append(f"no row from {frm or 'none'} to {to}")
        if version is not None and version != was:
            problems.append(f"read v{version}, now v{was}")
        stored = keep or not problems
        now = was + 1 if stored else was
        if stored:
            entry = {"state": to, "version": now, "at": clock.now()}
            files.write_json(path, {**data, table.name: {**(data.get(table.name) or {}), key: entry}})
    line = f"{table.name} {key}: {frm or 'none'} → {to} by {by} v{now}"
    said = ("would refuse " if problems and stored else "refused " if problems else "") + line
    log.log_action(state_dir, " · ".join([said, *problems, *([why] if why else [])]), name=LOG)
    return {"from": frm, "to": to, "version": now, "refused": bool(problems)}


def flag(state_dir: str, path: str, table: Table, key: str, word: str, by: str, why: str = "") -> dict:
    """`word` of the table's flags said for `key`, under the lock of `path`: in a state it may be said in, the state
    stays and the version counts one; else nothing is written. One line logged either way. {"state", "version" (the
    kept one), "refused"}."""
    with files.locked(path):
        data = files.read_json(path)
        kept = (data.get(table.name) or {}).get(key) or {}
        state, was = kept.get("state"), kept.get("version") or 0
        refused = state not in table.flags.get(word, ())
        now = was if refused else was + 1
        if not refused:
            entry = {**kept, "version": now, "at": clock.now()}
            files.write_json(path, {**data, table.name: {**(data.get(table.name) or {}), key: entry}})
    line = f"{table.name} {key}: {word} in {state or 'none'} by {by} v{now}"
    log.log_action(state_dir, " · ".join([("refused " if refused else "") + line, *([why] if why else [])]), name=LOG)
    return {"state": state, "version": now, "refused": refused}


def versions(path: str, table: Table) -> dict:
    """{key: the version kept} of the table."""
    return {key: entry.get("version") or 0 for key, entry in (files.read_json(path).get(table.name) or {}).items()}


def version(path: str, table: Table, key: str) -> int:
    """The version kept for `key`, 0 for none."""
    return versions(path, table).get(key, 0)


def forget(path: str, table: Table, key: str) -> None:
    """`key` has no state now (its record was reset): its entry's state goes, its version stays, so a version never
    repeats after a reset. Under the lock."""
    with files.locked(path):
        data = files.read_json(path)
        kept = dict(data.get(table.name) or {})
        entry = dict(kept.get(key) or {})
        if entry.pop("state", None) is not None:
            kept[key] = entry
            files.write_json(path, {**data, table.name: kept})


def states(table: Table) -> list:
    """The states of the table: those its rows name, in the order they first do, then those that only have an owner."""
    found: list = []
    for state in [name for row in table.rows for name in (*row.frm, row.to)] + list(table.owners):
        if state is not None and state not in found:
            found.append(state)
    return found


def moves(table: Table) -> list:
    """[(from, to, words)] of the table, one per pair, in the order of its rows; from None: the state it starts in."""
    found: dict = {}
    for row in table.rows:
        for frm in row.frm:
            if frm != row.to:
                found.setdefault((frm, row.to), row.words)
    return [(frm, to, words) for (frm, to), words in found.items()]


def label(table: Table, state: str) -> str:
    """The name a state's box shows."""
    return table.labels.get(state) or state[:1].upper() + state[1:]


