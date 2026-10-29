"""A finding of a private review as a table of the ticket state machine (core/statemachine.py), log-only: FINDING, key
"<repo>#<PR>/<finding id>". Your session asks the review about a finding (asked), the review answers with its verdict
(debating, agreed, not a problem, left as is, your call: record.py's states), and a finding gone to you is agreed by
your pick on the card. A finding the review closes leaves "asked" or "debating" at once: your session's mark, the push
that carries its fix and a pass that no longer finds it (closed()); a merged or closed PR ends the findings still open
("ended"). Asking again on a finding the review closed or sent to you has no row: logged "would refuse".
One line of state-machine.log per move, kept in <state_dir>/states/finding.json."""
from __future__ import annotations

import sys
from typing import Iterable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, statemachine  # noqa: E402
from core.statemachine import LONG, Row, Table  # noqa: E402
from thread.api import key_of  # noqa: E402

SESSION, YOU = "session", "you"
VERDICTS = ("debating", "agreed", "not a problem", "left as is", "your call")
APP = "app"
MARKS = {"done": "agreed", "fixed locally": "agreed", "not relevant": "not a problem", "left as is": "left as is"}
OPEN = ("asked", "debating", "agreed", "your call")    # the states a merged or closed PR ends

FINDING = Table(
    "finding",
    [Row((None, "debating", "agreed"), "asked", (SESSION,), "your session asks the review"),
     *[Row((None, "asked", "debating"), state, (SESSION, YOU), "the review's verdict") for state in VERDICTS],
     *[Row(("not a problem", "left as is"), state, (SESSION,), "your session answers it again")
       for state in ("debating", "agreed")],
     Row(("your call",), "agreed", (YOU,), "your pick on the card"),
     Row(OPEN, "ended", (APP,), "the PR merged or closed")],
    {"asked": ("review · answers", "session"), "debating": ("review and your session", "session"),
     "agreed": ("your session · builds the fix", "session"), "not a problem": ("nobody", "stopped"),
     "left as is": ("nobody", "stopped"), "your call": ("you · pick on the card", "you"),
     "ended": ("nobody", "stopped")},
    limits={"asked": 10, "debating": 30, "your call": LONG})


def log(state_dir: str, repo_name: str, number: int, finding: str, to: str, by: str, why: str = "") -> None:
    """Finding `finding` of `repo_name`#`number` is in state `to`: one line, kept log-only."""
    statemachine.seen(state_dir, FINDING, f"{key_of(repo_name, number)}/{finding}", to, by, why=why)


def asked(state_dir: str, repo_name: str, number: int, ids: Iterable) -> None:
    """Your session's message to the review is about these findings: each is asked. No ids: nothing."""
    for one in ids or ():
        log(state_dir, repo_name, number, str(one), "asked", SESSION)


def _kept(state_dir: str) -> dict:
    return files.read_json(statemachine.kept_path(state_dir, FINDING)).get(FINDING.name) or {}


def closed(state_dir: str, repo_name: str, number: int, ids: Iterable, mark: str, by_hand: bool = False) -> None:
    """These findings were marked `mark` (selfmark's words), pushed with their fix, or no longer found: each one still
    asked or debating takes its end state (MARKS), by your session, or by you for a mark on the card. A mark taken
    off (""), a finding never asked and one in any other state: nothing."""
    if mark not in MARKS:
        return
    for one in ids or ():
        kept = _kept(state_dir).get(f"{key_of(repo_name, number)}/{one}") or {}
        if kept.get("state") in ("asked", "debating"):
            log(state_dir, repo_name, number, str(one), MARKS[mark], YOU if by_hand else SESSION, f"marked {mark}")


def open_prs(state_dir: str) -> set:
    """The PRs ("<repo>#<PR>") with a finding still open."""
    return {key.rpartition("/")[0] for key, entry in _kept(state_dir).items() if entry.get("state") in OPEN}


def ended(state_dir: str, keys: Iterable) -> None:
    """These PRs merged or closed: each of their findings still open ends, one line each."""
    gone = set(keys)
    for key, entry in _kept(state_dir).items():
        if key.rpartition("/")[0] in gone and entry.get("state") in OPEN:
            statemachine.seen(state_dir, FINDING, key, "ended", APP, why="merged or closed")
