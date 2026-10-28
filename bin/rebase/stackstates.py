"""A PR of yours built on another, after the PR below moved, as a table of the ticket state machine (core/statemachine.py):
STACK, key "<repo>#<number>" of the stacked PR. The PR below merged (below merged: PR Watch moves it onto main within
3 minutes), then rebased, retargeted (only its base set: it had main already), skipped (a conflict: yours to solve) or
handed (to its session); kept when the merged PR's branch lives on, so its base stays. A PR built on one that was
pushed has no "below merged": it starts at rebased or skipped. Each move is a line of state-machine.log with the PR
below named in full and the owner of the next step ("owner app", "owner you", "owner session"); kept in
<state_dir>/states/stack.json, log-only. outcome.py, basemerged.py and bin/stackhand.py log them."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import statemachine  # noqa: E402
from core.statemachine import LONG, Row, Table  # noqa: E402

APP = "app"
CHECK = statemachine.CHECK
MOVED = ("rebased", "retargeted", "skipped", "handed")

STACK = Table(
    "stack",
    [Row((None, *MOVED, "kept"), "below merged", (CHECK,), "the PR below merged"),
     *[Row((None, "below merged", *MOVED), state, (APP,), words)
       for state, words in (("rebased", "moved onto main"), ("retargeted", "base set"), ("skipped", "a conflict"))],
     Row(("below merged",), "kept", (APP,), "its base lives on"),
     Row(("skipped",), "handed", (APP,), "handed to its session")],
    {"below merged": ("app · moves it onto main", "app"), "rebased": ("app", "app"), "retargeted": ("app", "app"),
     "skipped": ("you", "you"), "handed": ("its session · rebases it", "session"),
     "kept": ("nobody · its base lives on", "stopped")},
    limits={"below merged": 3, "skipped": LONG, "handed": 60})


def log(state_dir: str, repo_name: str, number: int, to: str, by: str, why: str) -> None:
    """The stacked PR `repo_name`#`number` is in state `to`, as `by` says: one line, kept log-only."""
    statemachine.seen(state_dir, STACK, f"{repo_name}#{number}", to, by, why=why)
