"""Two more tables of the ticket state machine, kept log-only through core/statemachine.py's seen(): QUESTION, the
question a session asked of you on a ticket (asked in the step it was in, answered), and JIRA, the Jira moves of
Settings › Tickets (jiramoves.POINTS): a point reached by the ticket, or a move asked of you. Both are keyed by the
ticket and kept in <state_dir>/tickets/states.json beside the others (move.py logs JIRA, door.said() QUESTION)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, statemachine  # noqa: E402
from core.statemachine import CHECK, LONG, Row, Table  # noqa: E402
from tickets import jiramoves, states  # noqa: E402

ASKED, ANSWERED = "asked in {state}", "answered"
BY_YOU, BY_APP, BY_SESSION = states.BY_YOU, states.BY_APP, states.BY_SESSION
IN = [ASKED.format(state=state) for state in states.ASKS]

QUESTION = Table(
    "question",
    [Row((None, ANSWERED, *IN), state, (BY_SESSION,), "ask") for state in IN]
    + [Row((None, *IN), ANSWERED, (BY_SESSION, BY_YOU), "answered")],
    {**{state: ("you · answer", "you") for state in IN}, ANSWERED: ("nobody", "stopped")},
    limits={state: LONG for state in IN})

JIRA = Table(
    "jira",
    [Row((None, *jiramoves.POINTS, "asked"), point, (CHECK, BY_YOU), "moved") for point in jiramoves.POINTS]
    + [Row((None, *jiramoves.POINTS), "asked", (CHECK, BY_APP), "asks you")],
    {**{point: ("app", "app") for point in jiramoves.POINTS}, "asked": ("you · Move or Not now", "you")},
    {"asked": "Asked of you"}, limits={"start": 290, "pr": LONG, "asked": LONG})


def asked(state_dir: str, key: str, word: str, state: str | None) -> None:
    """The session said `word` ("ask" or "unask") for `key`, whose step is `state`: an ask is logged as asked in that
    step, an unask as answered when a question was open."""
    if word == "ask" and state:
        statemachine.seen(state_dir, QUESTION, key, ASKED.format(state=state), BY_SESSION, path=states.path(state_dir))
    elif word == "unask":
        answered(state_dir, key, BY_SESSION)


def answered(state_dir: str, key: str, by: str) -> None:
    """`by` answered the question of `key` (the session took it back, or you answered on the card): logged when one
    was open."""
    open_in = (files.read_json(states.path(state_dir)).get(QUESTION.name) or {}).get(key, {}).get("state")
    if open_in in IN:
        statemachine.seen(state_dir, QUESTION, key, ANSWERED, by, path=states.path(state_dir))
