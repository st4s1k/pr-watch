"""A process that meets new code under it: a watcher check ends quietly, the review timer starts again on it.

An update swaps the code only between two checks (it waits for the check's lock, bin/core/runlocks.py). An older
release's update, or a pull by hand in a checkout, may still swap it while one runs: that check's next import may
find a module the release removed or renamed ("No module named …"), a failure of the swap, not of the check. So each
step's failure handler calls end_if_swapped() first: when the code on disk is not the code this process started on
(the updates feature's running(): the app's VERSION file, a checkout's HEAD) the check ends with no error record, and
the next one runs on the new code.

The review timer (`background.py timer`) runs for hours, a turn a minute: before each turn it starts again on new code,
in its own place (turns()), so its old modules never meet the new files (bin/updaterestart.py: the dashboard's part).
"""
import os
import sys
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from updates import api as updates  # noqa: E402

LINE = "watcher run ended early: the code was updated under it ({}); the next one runs on the new code"


class Swapped(BaseException):
    """The code on disk is not the code this process started on. A BaseException: no step's `except Exception` takes
    it for one more failure to report."""


def current():
    """What the code on disk is now; None when that cannot be told (neither the app nor a checkout)."""
    try:
        return updates.running()
    except Exception:
        return None


STARTED = current()


def change():
    """"<started on> -> <on disk>" when the code on disk is not the code this process started on, else None."""
    now = current()
    return f"{STARTED} -> {now}" if STARTED and now and now != STARTED else None


def end_if_swapped():
    swap = change()
    if swap:
        raise Swapped(swap)


def run(main, log):
    """main(), ended quietly when it met new code under it: one line to log(), nothing else. Also a failure outside
    a step's handler (a step's own import of a module the release removed)."""
    try:
        main()
    except Swapped as swap:
        log(LINE.format(swap))
    except Exception:
        swap = change()
        if not swap:
            raise
        log(LINE.format(swap))


def turns(beat, execv=os.execv):
    """A long-running process's turns, one every `beat` s, for ever. Before each, on new code it starts again on it
    in its place (the same pid, tmux pane, arguments and environment): its next turn runs the new code whole."""
    while True:
        time.sleep(beat)
        if change():
            execv(sys.executable, [sys.executable] + sys.argv)
        yield
