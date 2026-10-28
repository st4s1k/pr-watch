"""The review passes as tables of the ticket state machine (core/statemachine.py), log-only, one line of
state-machine.log per move, kept in <state_dir>/states/<table>.json.
REVIEW, key "<repo>#<number>@<head, 7 characters>": a review or recheck of one head runs, then ends (its session said
so) or is stopped (the app's turn: a stop, its time limit, a session that died). A second pass on a head that ended
(a comment, an edited text, a changed ticket or reference repo) runs again: ended → running.
PASS, key "<repo>#<number>:<short pass kind>": a short pass (a failing check, a conflict) is queued, waits for the
review's window to close (waits, 5 minutes at most), runs, then ends or is stopped; dropped when its work is gone or
a switch is off. review() and short() are the moves; queue.py, startpick.py, startstep.py and passend.py log them, and
`watch-prs.py claim` (a pass claims its head)."""
from __future__ import annotations

import sys
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, statemachine  # noqa: E402
from core.statemachine import Row, Table  # noqa: E402

APP, SESSION = "app", "session"
SHORT = 7                                              # characters of a head in a key
OPEN = ("queued", "waits")                             # a short pass in line: the only states it is dropped from

REVIEW = Table(
    "review",
    [Row((None, "stopped"), "running", (SESSION, APP), "claimed, or begun"),
     Row(("ended",), "running", (SESSION, APP), "a pass at the same head, for what came since"),
     Row(("running",), "ended", (SESSION,), "its session said so"),
     Row(("running",), "stopped", (APP,), "stopped, time limit, or its session died")],
    {"running": ("review session", "session"), "ended": ("nobody", "stopped"), "stopped": ("app · next try", "app")},
    limits={"running": 10, "stopped": 15})

PASS = Table(
    "pass",
    [Row((None, "ended", "stopped", "dropped", "waits"), "queued", (APP,), "in line"),
     Row(("queued",), "waits", (APP,), "the review's window is up"),
     Row(("queued", "waits", "stopped"), "running", (APP,), "started"),
     Row(("queued", "waits"), "dropped", (APP,), "its work is gone, or a switch is off"),
     Row(("running",), "ended", (SESSION,), "its session said so"),
     Row(("running",), "stopped", (APP,), "stopped, or its session died")],
    {"queued": ("app · starts it", "app"), "waits": ("app · after the review's window", "app"),
     "running": ("short pass session", "session"), "ended": ("nobody", "stopped"), "stopped": ("app", "app"),
     "dropped": ("nobody", "stopped")},
    {"waits": "Waits for the review's window"}, limits={"queued": 10, "waits": 5, "running": 10, "stopped": 30})


def review(state_dir: str, repo: str, number: int, head: Optional[str], to: str, by: str, why: str = "") -> None:
    """The review of `repo`#`number` at `head` is in state `to`: one line. No head: nothing."""
    if head:
        statemachine.seen(state_dir, REVIEW, f"{repo}#{number}@{str(head)[:SHORT]}", to, by, why=why)


def short(state_dir: str, repo: str, number: int, kind: str, to: str, by: str, why: str = "") -> None:
    """The short pass `kind` on `repo`#`number` is in state `to`: one line. "dropped" counts only for a pass still in
    line (queue.queue() hears of a pass that started, too, and takes it off the line)."""
    table, key = PASS, f"{repo}#{number}:{kind}"
    if to == "dropped" and (files.read_json(statemachine.kept_path(state_dir, table)).get(table.name) or {}) \
            .get(key, {}).get("state") not in OPEN:
        return
    statemachine.seen(state_dir, table, key, to, by, why=why)
