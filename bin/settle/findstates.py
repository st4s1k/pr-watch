"""A finding of a private review as a table of the ticket state machine (core/statemachine.py), log-only: FINDING, key
"<repo>#<PR>/<finding id>". Your session asks the review about a finding (asked), the review answers with its verdict
(debating, agreed, not a problem, left as is, your call: record.py's states), and a finding gone to you is agreed by
your pick on the card. Asking again on a finding the review closed or sent to you has no row: logged "would refuse".
One line of state-machine.log per move, kept in <state_dir>/states/finding.json."""
from __future__ import annotations

import sys
from typing import Iterable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import statemachine  # noqa: E402
from core.statemachine import LONG, Row, Table  # noqa: E402
from thread.api import key_of  # noqa: E402

SESSION, YOU = "session", "you"
VERDICTS = ("debating", "agreed", "not a problem", "left as is", "your call")

FINDING = Table(
    "finding",
    [Row((None, "debating", "agreed"), "asked", (SESSION,), "your session asks the review"),
     *[Row((None, "asked", "debating"), state, (SESSION,), "the review's verdict") for state in VERDICTS],
     *[Row(("not a problem", "left as is"), state, (SESSION,), "your session answers it again")
       for state in ("debating", "agreed")],
     Row(("your call",), "agreed", (YOU,), "your pick on the card")],
    {"asked": ("review · answers", "session"), "debating": ("review and your session", "session"),
     "agreed": ("your session · builds the fix", "session"), "not a problem": ("nobody", "stopped"),
     "left as is": ("nobody", "stopped"), "your call": ("you · pick on the card", "you")},
    limits={"asked": 10, "debating": 30, "your call": LONG})


def log(state_dir: str, repo_name: str, number: int, finding: str, to: str, by: str, why: str = "") -> None:
    """Finding `finding` of `repo_name`#`number` is in state `to`: one line, kept log-only."""
    statemachine.seen(state_dir, FINDING, f"{key_of(repo_name, number)}/{finding}", to, by, why=why)


def asked(state_dir: str, repo_name: str, number: int, ids: Iterable) -> None:
    """Your session's message to the review is about these findings: each is asked. No ids: nothing."""
    for one in ids or ():
        log(state_dir, repo_name, number, str(one), "asked", SESSION)
