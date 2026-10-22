"""Step 2 of the ticket state machine at the door (states.py): the session's step words, asks and takes-back are
decided by the table (said()), and a click of My tickets carries the version of the ticket's states the page showed
(token(), stale()). The moves of Start, Build it, Stop, Resume and the answer, and every move a check reads from the
files, stay log-only (shadow.py)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import log, statemachine  # noqa: E402
from tickets import flowtables, keys, shadow, states  # noqa: E402

STALE = "This ticket changed: reload"
TABLES = (states.SESSION, states.STEP)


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
    """True when a click `which` (the address of the press) on `key` read another version than kept now: logged as
    refused. False with no version: no page sent it (a test, a script)."""
    if version is None:
        return False
    now = token(state_dir, key)
    if str(version) == now:
        return False
    log.log_action(state_dir, f"refused click {which.rsplit('/', 1)[-1]} on {key}: read v{version}, now v{now}",
                   name=statemachine.LOG)
    return True
