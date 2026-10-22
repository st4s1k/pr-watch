"""A running pass PR Watch stops by itself, for bin/background.py's turn: its time limit, and Claude's plan limit
(bin/planlimit.py). stop(): its window closed, its claim and lock off (background.end_pass()), its folder gone, its
worker free for the next. again(): back in line as it was (Review now, private, a short pass, the text alone, full),
at its place too for one the plan's limit stopped (kept(): a record keeps its entry's place from its start)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import tmux  # noqa: E402
from reviews.api import fullreview  # noqa: E402
from myprs import api as myprs  # noqa: E402
from pausepass import bg  # noqa: E402
import readsnow  # noqa: E402
from reviews.api import reviewqueues as _reviewqueues  # noqa: E402
queue_of = _reviewqueues.queue_of
from reviews import api as reviews  # noqa: E402
import shortpass  # noqa: E402
import startsoon  # noqa: E402

IN_LINE = "inLine"                                     # a pass's record: where it was in line (kept())


def stop(config, sessions, name, record, now, lock_why, why, detail):
    """Ends the pass `name` that runs: lock_why ends the lock's "Lock off: the review pass was …", why and detail go
    to sessions.log. Returns (end_pass()'s note, what the pass read, as readsnow.of_pass() said before its claim
    went)."""
    background = bg()
    tmux.kill(name)
    running = readsnow.of_pass(config, record)            # before its claim goes
    note = background.end_pass(config, record, lock_why)
    background.refused(config, record)
    background.drop_copy(config, record)
    del sessions[name]
    reviews.session_ended(config, record, why, now, detail)
    startsoon.freed(config, queue=queue_of(record))       # its worker takes the next (not a session that died)
    return note, running


def again(config, repo, record, retried, at_its_place=False):
    """The stopped pass of `record` back in line, as it was; retried: as its one more try (last in its queue);
    at_its_place: where it was in line before its start (kept()), else as one that comes in now."""
    bg().queue(config, repo, int(record["pr"]), record.get("lines"), "auto", retried=retried,
               asked=bool(record.get("asked")), private=bool(record.get("private")),
               short_pass=shortpass.slot(record), text_only=bool(record.get(myprs.TEXT_ONLY)),
               full=fullreview.pressed(record), kept=record.get(IN_LINE) if at_its_place else None)


def kept(entry):
    """What a pass's record keeps of its queue entry, for again(): {IN_LINE: its "at", its "since" (its first time in
    line) and your order's rank ("placed")}."""
    return {IN_LINE: {key: entry[key] for key in ("at", "since", "placed") if key in entry}}
