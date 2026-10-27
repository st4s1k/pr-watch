"""Steps 2 and 3 of the ticket state machine at the door (states.py): the session's step words, asks and takes-back are
decided by the table (said()); a click of My tickets carries the version of the ticket's states the page showed
(token()). Start, Resume, Stop and Build it are one move by "you" through the table (click()): refused with one line
when it has no row, taken back (undo()) when the act that follows is refused; the answer is a message, checked for its
version only (stale()). Every move a check reads from the files stays log-only (shadow.py)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import log, statemachine  # noqa: E402
from tickets import flowtables, keys, shadow, states  # noqa: E402

STALE = "This ticket changed: reload"
TABLES = (states.SESSION, states.STEP)
RUNS = "{key}'s session runs: Stop it first"
NOT_ON = "PR Watch's session is not on {key}"
NOTHING = "{key}'s session has {state}: there is nothing to stop"
NO_PLAN = "{key} has no plan yet: Build it is not a step from there"
LINES = {("session", "starting"): {"starting": RUNS, "running": RUNS},   # (table, to): {state it is in: its line}
         ("session", "ended"): {None: NOT_ON, "stopped": NOTHING, "ended": NOTHING},
         ("step", "build"): {None: NO_PLAN}}              # any other: states.REFUSED, "<key> is in <state>: <name> ..."


def said(state_dir: str, key: str, word: str) -> dict:
    """The session says `word` for ticket `key`: its states brought to what the files say first (a ticket from before
    step 1, a merge the check wrote; log-only), then the table decides. ValueError for a key that is none; Refused
    with one line when the table has no row."""
    keys.checked(key)
    shadow.ticket(state_dir, key, statemachine.CHECK)
    decided = states.decide(state_dir, key, word)
    flowtables.asked(state_dir, key, word, decided.get("state"))
    return decided


def token(state_dir: str, key: str) -> str:
    """The version of ticket `key` as a click carries it: "<session version>.<step version>"."""
    return ".".join(str(statemachine.version(states.path(state_dir), table, key)) for table in TABLES)


def versions(state_dir: str) -> dict:
    """{key: token} of every key either table keeps: what the page shows and its next click sends back."""
    kept = [statemachine.versions(states.path(state_dir), table) for table in TABLES]
    return {key: ".".join(str(one.get(key, 0)) for one in kept) for key in sorted({key for one in kept for key in one})}


def stale(state_dir: str, key: str, version: object, which: str) -> bool:
    """True when a click `which` (the press's address, or its name) on `key` read another version than kept now: logged as
    refused. False with no version: no page sent it (a test, a script)."""
    if version is None:
        return False
    now = token(state_dir, key)
    if str(version) == now:
        return False
    log.log_action(state_dir, f"refused click {which.rsplit('/', 1)[-1]} on {key}: read v{version}, now v{now}",
                   name=statemachine.LOG)
    return True


def click(state_dir: str, key: str, table: states.Table, to: str, version: object, name: str,
          clicked: str | None = None) -> dict:
    """The click `name` (Start, Resume, Stop, Build it) moves ticket `key` to `to` in `table`, by you, in one call and
    one log line: the table's states brought to what the files say first (log-only), then the version the page read
    (`clicked`: the ticket the page showed when it is not `key`, a story's row that starts a subtask) checked, then
    statemachine.move(enforce=True). {"from", "to", "version", "refused", and "line" when refused: the one line for the
    row}. A refused click writes nothing; the same state again is refused too (a double press)."""
    keys.checked(key)
    shown = clicked or key
    if stale(state_dir, shown, version, name):
        return {"from": None, "to": to, "version": 0, "refused": True, "line": STALE}
    if table is states.SESSION:
        shadow.session(state_dir, key)
    else:
        shadow.ticket(state_dir, key, statemachine.CHECK)
    where = states.path(state_dir)
    pinned = statemachine.version(where, table, key) if version is not None and shown == key else None
    said = statemachine.move(state_dir, where, table, key, to, states.BY_YOU, version=pinned, why=f"{name} on My tickets",
                             enforce=True)
    if said["from"] == to:                                 # kept already: nothing moved, so move() logged nothing
        log.log_action(state_dir, f"refused {table.name} {key}: {to} → {to} by {states.BY_YOU} · it is there already",
                       name=statemachine.LOG)
        said["refused"] = True
    if not said["refused"]:
        return said
    if not statemachine.allowed(table, said["from"], to, states.BY_YOU):
        text = LINES.get((table.name, to), {}).get(said["from"]) or (states.REFUSED if said["from"] else states.FIRST)
    else:
        text = STALE                                       # the kept version moved between the check and the move
    return dict(said, line=text.format(key=key, state=said["from"], word=name))


def undo(state_dir: str, key: str, table: states.Table, said: dict, why: str) -> None:
    """The act after an allowed click() was refused: the move goes back (by the app, `why`); a first move from no state
    goes back to none (forgotten, one line)."""
    if said["from"] is not None:
        statemachine.move(state_dir, states.path(state_dir), table, key, said["from"], states.BY_APP, why=why,
                          enforce=True)
        return
    states.seen(state_dir, table, key, None, states.BY_APP)
    log.log_action(state_dir, f"{table.name} {key}: {said['to']} → none by {states.BY_APP} · {why}", name=statemachine.LOG)
