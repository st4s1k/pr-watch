"""A state machine's parts for any feature: a Table of moves (from, to, who may send it), the door move() that keeps a
state with a version under its file's lock and logs one line per move, and moves(), the table's moves one by one.
Step 1 of the ticket state machine is log-only (LOG_ONLY): a move the table has no row for, or one made on a stale
version, is logged "would refuse" and kept anyway. Step 2 enforces the words of the session and step 3 the clicks (tickets/door.py click()) (move(enforce=True) and
flag()): a refused one is logged "refused" and kept nowhere. The kept file is {table name: {key: {"state", "version",
"at", "moves", and the fields a move was given as `extra`}}} ("state" is missing after a forget, or a flag said with no
state); "moves" is the entry's last MOVES moves, [{"from" (None: the first, or the first after a forget), "to", "by",
"at", "why"}]; the log is LOG in the state folder, one
line per move: "<table> <key>: <from|none> → <to> by <by> v<n>[ · why the move would be refused][ · why it was made]",
a flag's "<table> <key>: <word> in <state|none> by <by> v<n>". log.log_action puts the time before each line:
"<time> [would refuse |refused ]<table> <key>: ...". A table's three columns, for a watch that reads the log: `limits`
({state: minutes it may stay}), `expects` ({state: ((table, state, minutes), ...)}, the next step another table
must make within those minutes) and `truth` ({state: the facts of GitHub or Jira the state allows}); as_json() gives all.
Every state but an end has a limit, at most LONG. The diagram of a table is core/statedraw.py's."""
from __future__ import annotations

import os
import sys
from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log  # noqa: E402

LOG = "state-machine.log"                              # in the state folder: one line per move
FOLDER = "states"                                      # in the state folder: a table kept by seen() has a file in it
LOG_ONLY = True                                        # step 1: a move with no row is logged, never refused
MOVES = 20                                             # the moves kept in each entry
LONG = 12 * 60                                         # minutes: the limit of a state that may wait on a person;
                                                       # under the flow watch's day
CHECK = "check"                                        # the sender of a fact read at a check: any row takes it


@dataclass(frozen=True)
class Row:
    """One move the table has: from any state of `frm` (None: no state yet) to `to`, sent by one of `by`
    ("session", "app", "you", "check"); `words` label its arrow in the diagram; `drawn` False: no arrow and no way
    (moves()), only allowed()."""
    frm: tuple
    to: str
    by: tuple = ()
    words: str = ""
    drawn: bool = True


@dataclass(frozen=True)
class Table:
    """The moves of one part (`name` keys its file entry); `owners`: {state: (the owner in words, its kind: "session",
    "app", "you", "github" or "stopped", which colours its box in the diagram)}; `labels`: {state: the name its box shows}
    where the state's own name is no label; `flags`: {word: the states it may be said in (None: no state yet)}, words
    that change no state but count a version (flag()); `limits`: {state: the minutes it may stay}; `expects`:
    {state: ((table, state, minutes), ...)}, the moves that must follow in those minutes; `truth`: {state: (the
    outside facts it allows)}, what GitHub or Jira may say while the state is kept (a state not in it is not checked)."""
    name: str
    rows: list
    owners: dict = field(default_factory=dict)
    labels: dict = field(default_factory=dict)
    flags: dict = field(default_factory=dict)
    limits: dict = field(default_factory=dict)
    expects: dict = field(default_factory=dict)
    truth: dict = field(default_factory=dict)


def allowed(table: Table, frm: Optional[str], to: str, by: str) -> Optional[Row]:
    """The row that lets `by` move from `frm` to `to`, or None. A fact read at a check (CHECK) may send any row."""
    return next((row for row in table.rows
                 if frm in row.frm and row.to == to and (by == CHECK or by in row.by)), None)


def move(state_dir: str, path: str, table: Table, key: str, to: str, by: str, version: Optional[int] = None,
         why: str = "", enforce: bool = False, at: Optional[str] = None, extra: Optional[dict] = None) -> dict:
    """`key` moved to state `to` by `by`, under the lock of `path`, and one line logged. `version`: the one the sender
    read; a different one than kept is stale. The same state again logs nothing and changes nothing but `extra`, which it keeps. Log-only (LOG_ONLY,
    unless `enforce`; a check's first sight of a key, from no state, is never a problem): a move that would be refused is logged so and kept anyway; enforced, it is logged "refused" and
    not kept. `at`: the stamp of the fact when it has its own (else now); `extra`: fields kept in the entry. The entry
    keeps its other fields and its last MOVES moves. {"from", "to", "version" (the kept one), "refused"}."""
    keep = LOG_ONLY and not enforce
    with files.locked(path):
        data = files.read_json(path)
        kept = (data.get(table.name) or {}).get(key) or {}
        frm, was = kept.get("state"), kept.get("version") or 0
        if frm == to:
            if extra and any(kept.get(name) != value for name, value in extra.items()):
                files.write_json(path, {**data, table.name: {**(data.get(table.name) or {}), key: {**kept, **extra}}})
            return {"from": frm, "to": to, "version": was, "refused": False}
        problems = []
        if not (by == CHECK and frm is None) and not allowed(table, frm, to, by):
            problems.append(f"no row from {frm or 'none'} to {to}")
        if version is not None and version != was:
            problems.append(f"read v{version}, now v{was}")
        stored = keep or not problems
        now = was + 1 if stored else was
        if stored:
            stamp = at or clock.now()
            step = {"from": frm, "to": to, "by": by, "at": stamp, "why": why}
            entry = {**kept, **(extra or {}), "state": to, "version": now, "at": stamp,
                     "moves": [*(kept.get("moves") or []), step][-MOVES:]}
            files.write_json(path, {**data, table.name: {**(data.get(table.name) or {}), key: entry}})
    line = f"{table.name} {key}: {frm or 'none'} → {to} by {by} v{now}"
    said = ("would refuse " if problems and stored else "refused " if problems else "") + line
    log.log_action(state_dir, " · ".join([said, *problems, *([why] if why else [])]), name=LOG)
    return {"from": frm, "to": to, "version": now, "refused": bool(problems)}


def kept_path(state_dir: str, table: Table) -> str:
    """The file seen() keeps a table in: <state folder>/states/<table name>.json."""
    return os.path.join(state_dir, FOLDER, f"{table.name}.json")


def seen(state_dir: str, table: Table, key: str, to: str, by: str, why: str = "", at: Optional[str] = None,
         extra: Optional[dict] = None, path: Optional[str] = None) -> None:
    """`key` moved to `to` as `by` says: move() on `path`, else on the table's own file (kept_path()). Never raises:
    a failure is one line in the log."""
    try:
        move(state_dir, path or kept_path(state_dir, table), table, key, to, by, why=why, at=at, extra=extra)
    except Exception as failure:                       # a full disk, a broken file: the work goes on
        log.log_action(state_dir, f"{table.name} {key}: could not log the move to {to}: {log.one_line(failure)}",
                       name=LOG)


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
        for frm in row.frm if row.drawn else ():
            if frm != row.to:
                found.setdefault((frm, row.to), row.words)
    return [(frm, to, words) for (frm, to), words in found.items()]


def way(table: Table, frm: Optional[str], to: str, avoid: tuple = ()) -> list:
    """The states after `frm` up to and including `to` on the shortest way through the table's moves (a tie goes to
    the first row), none of `avoid` on it; [] when `frm` is `to` or None, or no way leads there."""
    if frm is None or frm == to:
        return []
    after = moves(table)
    reached: dict = {frm: []}
    queue = [frm]
    for state in queue:
        for start, end, _ in after:
            if start == state and end not in reached and (end == to or end not in avoid):
                reached[end] = [*reached[state], end]
                queue.append(end)
    return reached.get(to, [])


def label(table: Table, state: str) -> str:
    """The name a state's box shows."""
    return table.labels.get(state) or state[:1].upper() + state[1:]


def kind(table: Table, state: str) -> str:
    """The owner kind of a state ("session", "app", "you", ...), "" for none."""
    return (table.owners.get(state) or ("", ""))[1]


def rows(entries: List[Tuple[Table, Dict[str, Any]]], now: Optional[Tuple[str, str]]) -> List[Dict[str, Any]]:
    """The state map's done list from kept entries ([(table, {"moves": [...]})]): one row per state the moves reached,
    in the order first reached, by time, {"table", "state", "label", "kind", "first", "last", "count", "by", "why"};
    the one `now` ((table name, state)) is not done."""
    found = sorted(((one["at"], table, one) for table, entry in entries for one in entry.get("moves") or []),
                   key=lambda item: item[0])
    done: Dict[Tuple[str, str], Dict[str, Any]] = {}
    for at, table, one in found:
        row = done.setdefault((table.name, one["to"]), {"table": table.name, "state": one["to"],
                                                         "label": label(table, one["to"]),
                                                         "kind": kind(table, one["to"]), "first": at, "count": 0})
        row.update(last=at, count=row["count"] + 1, by=one["by"], why=one["why"])
    return [row for key, row in done.items() if key != now]


def taken(entries: List[Tuple[Table, Dict[str, Any]]]) -> List[str]:
    """The moves the entries made, "<table>:<from>><to>", as an arrow of the picture names them."""
    return sorted({f"{table.name}:{one['from'] or ''}>{one['to']}" for table, entry in entries
                   for one in entry.get("moves") or []})


def as_json(table: Table) -> dict:
    """The table as a script reads it: its rows, owners, the label of each state, its limits, expects and truth."""
    return {"name": table.name,
            "rows": [{"from": list(row.frm), "to": row.to, "by": list(row.by)} for row in table.rows],
            "owners": {state: list(owner) for state, owner in table.owners.items()},
            "labels": {state: label(table, state) for state in states(table)},
            "limits": dict(table.limits),
            "expects": {state: [list(step) for step in steps] for state, steps in table.expects.items()},
            "truth": {state: list(facts) for state, facts in table.truth.items()}}


